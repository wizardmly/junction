//! The postfix templates that apply before a cursor, by what the index
//! knows of the expression's type (`domain::postfix_templates`): the
//! completion popup and the editor's Tab ask alike.

use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::{java_types, kotlin_types};
use super::lang::Lang;
use super::store::ProjectIndex;
use super::symbols;
use super::types;
use crate::domain::postfix_templates::{self as postfix, Code, Found, Match, Operand};

/// Those typed before `cursor` in a Kotlin or Java file.
pub fn templates(index: &ProjectIndex, lang: Lang, text: &str, cursor: usize, matching: Match) -> Option<Found> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return None;
    }
    // The files declaring a class of this name.
    let classes = |name: &str| -> Vec<String> {
        let mut paths: Vec<&str> = index.symbols_named(name).filter(|(p, _, s)| s.kind.is_type() && (p.ends_with(".java") || p.ends_with(".kt"))).map(|(p, _, _)| p).collect();
        paths.dedup();
        paths.into_iter().filter_map(|p| index.read_text(p)).collect()
    };
    // The code without the `.key`, which isn't part of it; what is before
    // the dot stays where it is.
    let word = text[..cursor].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len();
    let dot = text[..word].strip_suffix('.')?.len();
    let code = if lang == Lang::Java { postfix::java_text(text, dot, cursor) } else { format!("{}{}", &text[..dot], &text[cursor..]) };
    let tree = std::cell::OnceCell::new();
    let tree = || tree.get_or_init(|| symbols::parse(lang, &code)).as_ref();
    let type_of = |range: Range<usize>| -> Option<String> {
        let inferred = match lang {
            Lang::Kotlin => kotlin_types::expression_type(index, &code, range.clone()),
            _ => java_types::expression_type(index, &code, range.clone()),
        };
        inferred.or_else(|| types::type_of(lang, &code, range, &classes).map(|t| t.ty))
    };
    let asked = Code {
        type_of: &type_of,
        data_class: &|name| classes(name).iter().find_map(|t| types::data_class_components(t, name)),
        iterates: &|ty| kotlin_types::iterates(index, ty),
        closes: &|ty| closes(index, ty),
        operands: &|range| tree().map(|t| operands(lang, t, &code, range)).unwrap_or_default(),
    };
    let mut found = if lang == Lang::Java { postfix::at_java(text, cursor, matching, &asked) } else { postfix::at_kotlin(text, cursor, matching, &asked) }?;
    if matching == Match::Key {
        for i in found.templates.iter().filter(|t| t.postfix.negates()).flat_map(|t| t.expressions.clone()) {
            let range = found.expressions[i].range.clone();
            found.expressions[i].negated = tree().and_then(|t| node_at(t, &range)).map(|n| Negation { lang, text: &code, type_of: &type_of }.of(n, LOWEST));
        }
    }
    Some(found)
}

/// Whether a Java value of `ty` can be a resource; None for a class the
/// index hasn't.
fn closes(index: &ProjectIndex, ty: &str) -> Option<bool> {
    let base = ty.split('<').next().unwrap_or(ty).trim();
    let class = base.rsplit('.').next().unwrap_or(base);
    let named = |t: &String| matches!(kotlin_types::class_name(t).rsplit('.').next(), Some("AutoCloseable" | "Closeable"));
    let supers = super::nav::with_supers(index, class.to_owned());
    if supers.iter().any(named) {
        return Some(true);
    }
    index.symbols_named(class).any(|(_, _, s)| s.kind.is_type()).then_some(false)
}

/// The node spanning exactly `range`.
fn node_at<'t>(tree: &'t Tree, range: &Range<usize>) -> Option<Node<'t>> {
    tree.root_node().named_descendant_for_byte_range(range.start, range.end).filter(|n| n.byte_range() == *range)
}

/// What goes around another expression and ends with it (and so isn't
/// found by its text alone).
fn is_operand(kind: &str) -> bool {
    matches!(
        kind,
        // Kotlin's.
        "additive_expression" | "multiplicative_expression" | "comparison_expression" | "equality_expression" | "conjunction_expression" | "disjunction_expression"
            | "elvis_expression" | "infix_expression" | "range_expression" | "check_expression" | "as_expression" | "prefix_expression"
            // Java's.
            | "binary_expression" | "unary_expression" | "update_expression" | "ternary_expression" | "cast_expression" | "instanceof_expression" | "lambda_expression"
    )
}

/// The expressions ending where the one at `innermost` does, that one
/// first (IntelliJ's `collectExpressions`).
fn operands(lang: Lang, tree: &Tree, text: &str, innermost: Range<usize>) -> Vec<Operand> {
    let mut out = Vec::new();
    let Some(mut node) = tree.root_node().named_descendant_for_byte_range(innermost.start, innermost.end) else { return out };
    if node.end_byte() != innermost.end {
        return out;
    }
    if node.byte_range() == innermost {
        if !matches!(node.kind(), "user_type" | "type_identifier" | "nullable_type" | "scoped_type_identifier" | "generic_type") {
            out.push(operand(node, text));
        }
    }
    loop {
        // An `if` with no `else` is no value, the others go around one.
        if node.start_byte() < innermost.start && (is_operand(node.kind()) || lang == Lang::Kotlin && node.kind() == "if_expression" && node.child_by_field_name("alternative").is_some()) {
            out.push(operand(node, text));
        }
        let Some(parent) = node.parent() else { break };
        if parent.end_byte() != innermost.end
            || matches!(parent.kind(), "statements" | "expression_statement" | "assignment" | "assignment_expression" | "property_declaration" | "function_body" | "for_statement" | "while_statement")
        {
            break;
        }
        node = parent;
    }
    out
}

fn operand(node: Node, text: &str) -> Operand {
    let parent = node.parent();
    let kind = parent.map_or("", |p| p.kind());
    let statement = match kind {
        "statements" | "control_structure_body" | "source_file" | "expression_statement" => Some(true),
        // `a.sout.b()`: what is before a dot is taken for the whole.
        "ERROR" | "navigation_expression" | "field_access" | "method_invocation" | "program" | "" => None,
        _ => Some(false),
    };
    // `String line = reader.readLine().try`: the only variable of its
    // declaration, which ends right after it.
    let declaration = parent
        .filter(|p| p.kind() == "variable_declarator" && p.child_by_field_name("value") == Some(node) && p.end_byte() == node.end_byte())
        .and_then(|p| Some((p, p.parent()?)))
        .filter(|(p, d)| d.kind() == "local_variable_declaration" && d.named_child(d.named_child_count().saturating_sub(1) as u32) == Some(*p) && text[p.end_byte()..d.end_byte()].trim() == ";")
        .map(|(_, d)| d.start_byte());
    Operand { range: node.byte_range(), statement, negated: parent.is_some_and(|p| is_not(p, text)), declaration }
}

/// `!x`.
fn is_not(node: Node, text: &str) -> bool {
    matches!(node.kind(), "prefix_expression" | "unary_expression") && text[node.byte_range()].starts_with('!')
}

/// How loosely Java's operators bind, for the parentheses a negated
/// expression needs in another.
const AND: u8 = 1;
const OR: u8 = 2;
const LOWEST: u8 = 4;

/// Writes a condition's opposite, as `.not` and `.else` do.
struct Negation<'a> {
    lang: Lang,
    text: &'a str,
    type_of: &'a dyn Fn(Range<usize>) -> Option<String>,
}

impl Negation<'_> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }

    /// `node` with the text of some of its children replaced.
    fn with(&self, node: Node, children: &[(Range<usize>, String)]) -> String {
        let mut out = String::new();
        let mut from = node.start_byte();
        for (range, new) in children {
            out.push_str(&self.text[from..range.start]);
            out.push_str(new);
            from = range.end;
        }
        out + &self.text[from..node.end_byte()]
    }

    /// The opposite of `node`, to go where nothing looser than
    /// `precedence` can without parentheses.
    fn of(&self, node: Node, precedence: u8) -> String {
        if self.lang == Lang::Java { self.java(node, precedence) } else { self.kotlin(node) }
    }

    /// IntelliJ's `KotlinPostfixTemplatePsiInfo.negateExpression`.
    fn kotlin(&self, node: Node) -> String {
        let source = self.source(node);
        if is_not(node, self.text)
            && let Some(inner) = node.named_child(0)
        {
            return self.source(inner).to_owned();
        }
        if matches!(node.kind(), "check_expression" | "equality_expression" | "comparison_expression")
            && let Some((operator, opposite)) = self.opposite_operator(node)
        {
            return self.with(node, &[(operator, opposite.to_owned())]);
        }
        if node.kind() == "if_expression"
            && let (Some(yes), Some(no)) = (node.child_by_field_name("consequence"), node.child_by_field_name("alternative"))
        {
            return self.with(node, &[(yes.byte_range(), self.source(no).to_owned()), (no.byte_range(), self.source(yes).to_owned())]);
        }
        match source {
            "true" => return "false".to_owned(),
            "false" => return "true".to_owned(),
            _ => {}
        }
        // `topics.isEmpty()`. (IntelliJ also swaps `all` and `none`, which
        // aren't opposites.)
        if node.kind() == "call_expression"
            && let Some(callee) = node.named_child(0).filter(|c| c.kind() == "navigation_expression")
            && let (Some(receiver), Some(name)) = (callee.named_child(0), callee.named_child(1).and_then(|s| s.named_child(0)))
            && let Some(opposite) = match self.source(name) {
                "isEmpty" => Some("isNotEmpty"),
                "isNotEmpty" => Some("isEmpty"),
                _ => None,
            }
            && (self.type_of)(receiver.byte_range()).is_some_and(|t| {
                let class = kotlin_types::class_name(&t);
                !t.ends_with('?') && ["List", "Set", "Collection", "Array"].iter().any(|k| class.ends_with(k))
            })
        {
            return self.with(node, &[(name.byte_range(), opposite.to_owned())]);
        }
        let plain = matches!(node.kind(), "simple_identifier" | "parenthesized_expression" | "object_literal" | "lambda_literal" | "call_expression" | "navigation_expression" | "string_literal");
        if plain && !source.contains("?.") { format!("!{source}") } else { format!("!({source})") }
    }

    /// Where a comparison's operator is, and the one meaning the
    /// opposite.
    fn opposite_operator(&self, node: Node) -> Option<(Range<usize>, &'static str)> {
        let mut cursor = node.walk();
        let operator = node.children(&mut cursor).find(|c| !c.is_named())?;
        // `!is` may come as two tokens.
        let next = node.named_child(1)?;
        let written = self.text[operator.start_byte()..next.start_byte()].trim_end();
        let range = operator.start_byte()..operator.start_byte() + written.len();
        let opposite = match written {
            "==" => "!=",
            "!=" => "==",
            "===" => "!==",
            "!==" => "===",
            "<" => ">=",
            ">=" => "<",
            ">" => "<=",
            "<=" => ">",
            "in" => "!in",
            "!in" => "in",
            "is" => "!is",
            "!is" => "is",
            _ => return None,
        };
        Some((range, opposite))
    }

    /// IntelliJ's `BoolUtils.getNegatedExpressionText`.
    fn java(&self, node: Node, precedence: u8) -> String {
        let source = self.source(node);
        match node.kind() {
            "true" => return "false".to_owned(),
            "false" => return "true".to_owned(),
            "parenthesized_expression" => {
                if let Some(inner) = node.named_child(0) {
                    return self.with(node, &[(inner.byte_range(), self.java(inner, LOWEST))]);
                }
            }
            "ternary_expression" => {
                if let (Some(yes), Some(no)) = (node.child_by_field_name("consequence"), node.child_by_field_name("alternative")) {
                    let text = self.with(node, &[(yes.byte_range(), self.java(yes, LOWEST)), (no.byte_range(), self.java(no, LOWEST))]);
                    return if precedence < LOWEST { format!("({text})") } else { text };
                }
            }
            "unary_expression" if is_not(node, self.text) => {
                if let Some(mut inner) = node.named_child(0) {
                    while let Some(within) = inner.named_child(0).filter(|_| inner.kind() == "parenthesized_expression") {
                        inner = within;
                    }
                    let text = self.source(inner);
                    return if self.precedence(inner) > precedence { format!("({text})") } else { text.to_owned() };
                }
            }
            "binary_expression" => {
                if let (Some(left), Some(operator), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("operator"), node.child_by_field_name("right")) {
                    let to = match self.source(operator) {
                        "&&" => Some(("||", OR)),
                        "||" => Some(("&&", AND)),
                        _ => None,
                    };
                    if let Some((to, within)) = to {
                        let text = self.with(node, &[(left.byte_range(), self.java(left, within)), (operator.byte_range(), to.to_owned()), (right.byte_range(), self.java(right, within))]);
                        return if within > precedence { format!("({text})") } else { text };
                    }
                    // `!(a < b)` holds for a NaN, `a >= b` doesn't.
                    let floating = |n: Node| (self.type_of)(n.byte_range()).is_some_and(|t| matches!(t.as_str(), "float" | "double" | "Float" | "Double"));
                    if let Some((range, opposite)) = self.opposite_operator(node)
                        && (matches!(opposite, "==" | "!=") || !floating(left) && !floating(right))
                    {
                        return self.with(node, &[(range, opposite.to_owned())]);
                    }
                }
            }
            "method_invocation" => {
                if let Some(opposite) = self.opposite_method(node)
                    && let Some(name) = node.child_by_field_name("name")
                {
                    return self.with(node, &[(name.byte_range(), opposite.to_owned())]);
                }
            }
            _ => {}
        }
        if is_operand(node.kind()) || node.kind() == "assignment_expression" { format!("!({source})") } else { format!("!{source}") }
    }

    fn precedence(&self, node: Node) -> u8 {
        match node.kind() {
            "binary_expression" => match node.child_by_field_name("operator").map(|o| self.source(o)) {
                Some("&&") => AND,
                Some("||") => OR,
                _ => 0,
            },
            "ternary_expression" | "lambda_expression" | "assignment_expression" => OR + 1,
            _ => 0,
        }
    }

    /// The method that tells the opposite (`Objects.isNull`).
    fn opposite_method(&self, call: Node) -> Option<&'static str> {
        let object = call.child_by_field_name("object")?;
        let on = |class: &str| (self.type_of)(object.byte_range()).is_some_and(|t| t.split('<').next().unwrap_or(&t).rsplit('.').next().is_some_and(|c| c.starts_with(class)));
        match self.source(call.child_by_field_name("name")?) {
            "isNull" if self.source(object) == "Objects" => Some("nonNull"),
            "nonNull" if self.source(object) == "Objects" => Some("isNull"),
            "isEmpty" if on("Optional") => Some("isPresent"),
            "anyMatch" if on("Stream") => Some("noneMatch"),
            "noneMatch" if on("Stream") => Some("anyMatch"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_the_index_for_types() {
        let model = "package data\ndata class Topic(val id: String, val name: String?)\nclass Feed(val all: List<Topic>) : Iterable<Topic>\nclass Repo {\n    fun topics(): List<Topic> = emptyList()\n    fun find(id: String): Topic? = null\n}\n";
        let (dir, index) = crate::index::nav::tests::project(&[("data/Model.kt", model)]);
        let listed = |body: &str| {
            let text = format!("class Model(val repo: Repo, val feed: Feed) {{\n    fun f(vararg ids: Int) {{\n        {body}\n    }}\n}}\n");
            let cursor = text.find('|').unwrap();
            let found = templates(&index, Lang::Kotlin, &text.replacen('|', "", 1), cursor, Match::Prefix);
            found.map(|f| f.templates.iter().map(|t| t.postfix.key).collect::<Vec<_>>().join(" ")).unwrap_or_default()
        };
        assert_eq!(listed("repo.find(\"\").n|"), "notnull nn null");
        assert_eq!(listed("repo.find(\"\")!!.n|"), "");
        assert_eq!(listed("repo.find(\"\")?.id.n|"), "notnull nn null");
        assert_eq!(listed("repo.topics().forEach { it.name.n| }"), "notnull nn null");
        assert_eq!(listed("repo.topics().forEach { it.id.n| }"), "");
        assert_eq!(listed("repo.topics().isEmpty().i|"), "if");
        assert_eq!(listed("repo.topics().fo|"), "for for forr fori");
        assert_eq!(listed("feed.i|"), "iter itor");
        assert_eq!(listed("repo.i|"), "");
        assert_eq!(listed("ids.i|"), "iter itor");
        assert_eq!(listed("ids.size.fo|"), "fori forr");
        std::fs::remove_dir_all(&dir).ok();
    }
    /// The expressions `|`'s template goes around, and what goes in it.
    fn around(index: &ProjectIndex, lang: Lang, text: &str) -> Vec<String> {
        let cursor = text.rfind('|').unwrap();
        let text = format!("{}{}", &text[..cursor], &text[cursor + 1..]);
        let Some(found) = templates(index, lang, &text, cursor, Match::Key) else { return Vec::new() };
        let applied = &found.templates[0];
        applied.expressions.iter().map(|&i| postfix::wrapped(applied.postfix, &found.expressions[i], &text)).collect()
    }

    #[test]
    fn goes_around_the_expressions_ending_there() {
        let index = ProjectIndex::default();
        let around = |body: &str| around(&index, Lang::Kotlin, &format!("fun f(a: Int, b: Int, ok: Boolean, on: Boolean, any: Any, set: Set<Any>, name: String?) {{\n    {body}\n    next()\n}}\n"));
        assert_eq!(around("a == b.if|"), ["a == b"]);
        assert_eq!(around("a + b.par|"), ["b", "a + b"]);
        assert_eq!(around("a + b.sout|"), ["a + b"], "only the whole is a statement");
        assert_eq!(around("ok && on.if|"), ["ok && on"]);
        assert_eq!(around("ok && a < b.while|"), ["ok && a < b"]);
        assert_eq!(around("a in set.if|"), ["a in set"]);
        assert_eq!(around("any is String.if|"), ["any is String"]);
        assert_eq!(around("val x = a + b.val|"), ["b", "a + b"]);
        assert_eq!(around("val x = a == b.if|"), Vec::<String>::new());
        assert_eq!(around("var y = any\n    y = any.par|"), ["any"], "not the assignment");
        assert_eq!(around("if (ok) a.sout|"), ["a"]);
        assert_eq!(around("if (ok) name.nn|"), ["name"]);
        assert_eq!(around("when (any) {\n        is Int -> a + b.sout|\n    }"), ["a + b"]);
        assert_eq!(around("set.forEach { it == a.if| }"), ["it == a"]);
        assert_eq!(around("show(a, a + b.par|)"), ["b", "a + b"]);
        assert_eq!(around("name ?: \"\".sout|"), ["name ?: \"\""]);
        assert_eq!(around("return a + b.par|"), ["b", "a + b"]);
        assert_eq!(around("if (ok) a else b.par|"), ["b", "if (ok) a else b"]);
        assert_eq!(around("a.sout|"), ["a"]);
        assert_eq!(around("a * b + 1L.fori|"), Vec::<String>::new(), "a Long isn't counted to");
        assert_eq!(around("a * b + 1.fori|"), ["a * b + 1"]);
        assert_eq!(around("a + b < 3.if|"), ["a + b < 3"]);
    }

    #[test]
    fn writes_the_opposite_in_kotlin() {
        let index = ProjectIndex::default();
        let around = |body: &str| around(&index, Lang::Kotlin, &format!("fun f(a: Int, b: Int, ok: Boolean, on: Boolean, any: Any, set: Set<Any>, name: String) {{\n    {body}\n}}\n"));
        assert_eq!(around("a == b.not|"), ["a != b"]);
        assert_eq!(around("a !== b.not|"), ["a === b"]);
        assert_eq!(around("a < b.else|"), ["a >= b"]);
        assert_eq!(around("a in set.not|"), ["a !in set"]);
        assert_eq!(around("a !in set.unless|"), ["a in set"]);
        assert_eq!(around("any is String.not|"), ["any !is String"]);
        assert_eq!(around("any !is String.not|"), ["any is String"]);
        assert_eq!(around("!ok.not|"), ["ok"]);
        assert_eq!(around("ok.not|"), ["!ok"]);
        assert_eq!(around("ok && on.else|"), ["!(ok && on)"]);
        assert_eq!(around("(ok && on).not|"), ["!(ok && on)"]);
        assert_eq!(around("true.not|"), ["false"]);
        assert_eq!(around("set.isEmpty().not|"), ["set.isNotEmpty()"]);
        assert_eq!(around("name.isEmpty().not|"), ["!name.isEmpty()"], "only a collection's");
        assert_eq!(around("val c = ok || !on.not|"), ["on", "!(ok || !on)"]);
    }

    #[test]
    fn goes_around_java_expressions() {
        let index = ProjectIndex::default();
        let around = |body: &str| around(&index, Lang::Java, &format!("class M {{\n    void f(int a, int b, boolean ok, boolean on, Object any, double d, java.util.Map<String, List<Topic>> map) {{\n        {body}\n    }}\n}}\n"));
        assert_eq!(around("a == b.if|"), ["a == b"]);
        assert_eq!(around("ok && on.sout|"), ["ok && on"]);
        assert_eq!(around("if (ok) a == b.sout|"), ["a == b"]);
        assert_eq!(around("int c = a + b.var|"), ["b", "a + b"]);
        assert_eq!(around("(String) any.var|"), ["any", "(String) any"]);
        assert_eq!(around("any instanceof String.if|"), ["any instanceof String"]);
        assert_eq!(around("return a == b.not|;"), ["a != b"]);
        assert_eq!(around("a < b.else|"), ["a >= b"]);
        assert_eq!(around("a < d.else|"), ["!(a < d)"], "a NaN is neither");
        assert_eq!(around("ok && !on.else|"), ["!ok || on"]);
        assert_eq!(around("(ok || a == b) && on.else|"), ["(!ok && a != b) || !on"]);
        assert_eq!(around("ok || a == b && on.else|"), ["!ok && (a != b || !on)"]);
        assert_eq!(around("!(ok && on).else|"), ["ok && on"]);
        assert_eq!(around("any instanceof String.else|"), ["!(any instanceof String)"]);
        assert_eq!(around("java.util.Objects.isNull(any).else|").len(), 1);
        assert_eq!(around("Objects.isNull(any).else|"), ["Objects.nonNull(any)"]);
        assert_eq!(around("ok ? on : false.else|"), ["ok ? !on : true"]);
        assert_eq!(around("a + b.lambda|"), ["a + b"]);
        assert_eq!(around("a * 2 + b.fori|"), ["a * 2 + b"]);
        assert_eq!(around("a * d.fori|"), Vec::<String>::new());
        assert_eq!(around("map.get(\"a\").size() + a.fori|"), ["map.get(\"a\").size() + a"], "without the JDK's sources");
        assert_eq!(around("map.get(\"a\").for|"), ["map.get(\"a\")"]);
        assert_eq!(around("map.isEmpty().if|"), ["map.isEmpty()"]);
        assert_eq!(around("String s = map.toString().try|"), ["map.toString()"], "a declaration's value");
        assert_eq!(around("String s = a + map.toString().try|"), ["a + map.toString()"], "the whole value");
        assert_eq!(around("use(map.toString().try|)"), Vec::<String>::new());
        assert_eq!(around("return a + \"px\".format|;"), ["\"px\"", "a + \"px\""]);
    }
}
