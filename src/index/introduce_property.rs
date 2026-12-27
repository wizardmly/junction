//! Kotlin's Introduce Property (`KotlinIntroducePropertyHandler`): the
//! expression at the caret declared as a property of the class around it
//! (or of the file), before the member that reads it. The expression can
//! only read what is seen there: nothing of the function's own.

use std::ops::Range;

use tree_sitter::Node;

use super::introduce::{expression_node, is_expression, kotlin_type, name_source, normalized};
use super::lang::Lang;
use super::symbols;
use crate::domain::introduce_variable::{PropertyKind, PropertyPlan};

const NOT_AN_EXPRESSION: &str = "Selected block should represent an expression";
const CANNOT: &str = "Can't introduce property for this expression";

fn named<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

fn first_of<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    named(node).into_iter().find(|c| c.kind() == kind)
}

/// Every node in `node`, itself included.
fn all<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut out = vec![node];
    let mut at = 0;
    while at < out.len() {
        let children = named(out[at]);
        out.extend(children);
        at += 1;
    }
    out
}

/// The names `node` declares: variables and parameters.
fn declared<'a>(node: Node, text: &'a str) -> Vec<&'a str> {
    all(node)
        .into_iter()
        .filter(|n| n.kind() == "simple_identifier" && n.parent().is_some_and(|p| matches!(p.kind(), "variable_declaration" | "parameter" | "lambda_parameter")))
        .map(|n| &text[n.byte_range()])
        .collect()
}

/// The names `node` reads that it doesn't declare itself: not a member
/// after a `.`, nor a named argument's name.
fn read<'a>(node: Node, text: &'a str) -> Vec<&'a str> {
    let own = declared(node, text);
    all(node)
        .into_iter()
        .filter(|n| matches!(n.kind(), "simple_identifier" | "interpolated_identifier"))
        .filter(|n| {
            !n.parent().is_some_and(|p| {
                p.kind() == "navigation_suffix" || p.kind() == "value_argument" && n.next_sibling().is_some_and(|s| s.kind() == "=")
            })
        })
        .map(|n| &text[n.byte_range()])
        .filter(|name| !own.contains(name))
        .collect()
}

/// The plan for the expression at `range`, and the names already used.
pub fn property(text: &str, range: Range<usize>) -> Result<(PropertyPlan, Vec<String>), String> {
    let tree = symbols::parse(Lang::Kotlin, text).ok_or(NOT_AN_EXPRESSION)?;
    let root = tree.root_node();
    let node = expression_node(Lang::Kotlin, root, text, range).ok_or(NOT_AN_EXPRESSION)?;
    // The member of a class, or the file's declaration, it is in: what the
    // property goes before.
    let mut member = node;
    // What is declared between them, which the property wouldn't see.
    let mut locals: Vec<&str> = Vec::new();
    let container = loop {
        let parent = member.parent().ok_or(CANNOT)?;
        if matches!(parent.kind(), "class_body" | "source_file") {
            break parent;
        }
        match parent.kind() {
            "function_declaration" | "anonymous_function" | "secondary_constructor" => {
                if let Some(params) = first_of(parent, "function_value_parameters") {
                    locals.extend(declared(params, text));
                }
            }
            "lambda_literal" => match first_of(parent, "lambda_parameters") {
                Some(params) => locals.extend(declared(params, text)),
                None => locals.push("it"),
            },
            "for_statement" => {
                for child in named(parent).into_iter().filter(|c| matches!(c.kind(), "variable_declaration" | "multi_variable_declaration")) {
                    locals.extend(declared(child, text));
                }
            }
            "when_expression" => {
                if let Some(subject) = first_of(parent, "when_subject") {
                    locals.extend(declared(subject, text));
                }
            }
            "catch_block" => locals.extend(first_of(parent, "simple_identifier").map(|n| &text[n.byte_range()])),
            "statements" => {
                for before in named(parent).into_iter().filter(|s| s.end_byte() <= node.start_byte() && s.kind() == "property_declaration") {
                    for child in named(before).into_iter().filter(|c| matches!(c.kind(), "variable_declaration" | "multi_variable_declaration")) {
                        locals.extend(declared(child, text));
                    }
                }
            }
            _ => {}
        }
        member = parent;
    };
    let reads = read(node, text);
    // `this` of an extension is its receiver.
    let extension = member.kind() == "function_declaration" && {
        let head = &text[member.start_byte()..first_of(member, "function_value_parameters").map_or(member.start_byte(), |p| p.start_byte())];
        head.split_once("fun").is_some_and(|(_, name)| {
            // Not the dot of a bound: `fun <T : a.B> f()`.
            let mut depth = 0;
            name.chars().any(|c| {
                depth += (c == '<') as i32 - (c == '>') as i32;
                c == '.' && depth == 0
            })
        })
    };
    if reads.iter().any(|r| locals.contains(r)) || extension && all(node).iter().any(|n| n.kind() == "this_expression") {
        return Err(CANNOT.into());
    }
    let class = container.parent();
    let interface = class.is_some_and(|c| c.kind() == "class_declaration" && all_tokens(c).iter().any(|t| t.kind() == "interface"));
    // The constructor's plain parameters: an initializer sees them, a
    // getter doesn't.
    let parameters: Vec<&str> = class
        .and_then(|c| first_of(c, "primary_constructor"))
        .into_iter()
        .flat_map(|c| all(c))
        .filter(|n| n.kind() == "class_parameter" && !all_tokens(*n).iter().any(|t| matches!(t.kind(), "val" | "var" | "binding_pattern_kind")))
        .filter_map(|n| first_of(n, "simple_identifier").map(|i| &text[i.byte_range()]))
        .collect();
    let constructed = reads.iter().any(|r| parameters.contains(r));
    let lambda = node.kind() == "lambda_literal";
    let kinds = match (interface, constructed) {
        (true, true) => return Err(CANNOT.into()),
        (true, false) => vec![PropertyKind::Getter],
        (false, true) => vec![PropertyKind::Initializer, PropertyKind::Lazy],
        (false, false) => vec![PropertyKind::Initializer, PropertyKind::Getter, PropertyKind::Lazy],
    };
    // Its doc comment stays with the member.
    let mut start = member;
    while let Some(prev) = start.prev_sibling().filter(|p| p.kind().contains("comment") && text[p.end_byte()..start.start_byte()].matches('\n').count() <= 1) {
        start = prev;
    }
    let insert_at = text[..start.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let indent = &text[insert_at..start.start_byte()];
    if !indent.trim().is_empty() {
        return Err("Cannot refactor in this place".into());
    }
    let wanted = (node.kind(), normalized(&text[node.byte_range()]));
    let mut found: Vec<Node> = Vec::new();
    let mut stack = vec![container];
    while let Some(n) = stack.pop() {
        if n.kind() == wanted.0 && is_expression(Lang::Kotlin, n, text) && normalized(&text[n.byte_range()]) == wanted.1 {
            found.push(n);
            continue;
        }
        stack.extend(named(n));
    }
    found.sort_by_key(|n| n.start_byte());
    let plan = PropertyPlan {
        selected: found.iter().position(|n| n.id() == node.id()).unwrap_or(0),
        occurrences: found.iter().map(|n| n.byte_range()).collect(),
        insert_at,
        indent: indent.to_owned(),
        source: name_source(Lang::Kotlin, node, text),
        kotlin_type: kotlin_type(node, text),
        kinds,
        lambda,
    };
    let taken = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    Ok((plan, taken))
}

/// The keywords of a declaration's header, which have no names.
fn all_tokens<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// Once its type is known: a property can't be `Unit`, and a lambda's
/// type has to be written.
pub fn check(plan: &PropertyPlan) -> Result<(), String> {
    match plan.kotlin_type.as_deref() {
        Some("Unit") => Err(CANNOT.into()),
        None if plan.lambda => Err(CANNOT.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::introduce_variable::introduce_property;

    /// The file with the property `name` introduced for `expression`'s
    /// first occurrence, the way IntelliJ writes it.
    fn introduced(text: &str, expression: &str, name: &str, kind: PropertyKind) -> Result<String, String> {
        let at = text.find(expression).unwrap();
        let (mut plan, _) = property(text, at..at + expression.len())?;
        if plan.kotlin_type.is_none() {
            plan.kotlin_type = Some("Int".into());
        }
        check(&plan)?;
        let done = introduce_property(text, &plan, true, name, false, false, kind)?;
        let mut out = text.to_owned();
        out.replace_range(done.range, &done.text);
        Ok(out)
    }

    /// IntelliJ's `introduceProperty` cases.
    #[test]
    fn writes_the_property_before_the_member() {
        let text = "class A(val n: Int = 1) {\n    val m: Int = 2\n\n    fun foo(): Int {\n        return m + n + 1\n    }\n}\n";
        let expected = |declaration: &str| format!("class A(val n: Int = 1) {{\n    val m: Int = 2\n\n{declaration}\n\n    fun foo(): Int {{\n        return i\n    }}\n}}\n");
        assert_eq!(introduced(text, "m + n + 1", "i", PropertyKind::Initializer), Ok(expected("    private val i = m + n + 1")));
        assert_eq!(introduced(text, "m + n + 1", "i", PropertyKind::Getter), Ok(expected("    private val i: Int\n        get() = m + n + 1")));
        assert_eq!(introduced(text, "m + n + 1", "i", PropertyKind::Lazy), Ok(expected("    private val i: Int by lazy {\n        m + n + 1\n    }")));
        let top = "val n: Int = 1\n\n/** Doc. */\nfun foo(): Int {\n    return n + 1\n}\n";
        assert_eq!(introduced(top, "n + 1", "i", PropertyKind::Initializer).unwrap(), "val n: Int = 1\n\nprivate val i = n + 1\n\n/** Doc. */\nfun foo(): Int {\n    return i\n}\n");
        // Every occurrence in the class, also inside a longer expression.
        let text = "class A(val n: Int) {\n    fun foo(k: Int) {\n        val a = n + 1\n        val b = n + 1 - 2\n        val c = foo(n + 1)\n    }\n}\n";
        assert_eq!(introduced(text, "n + 1", "i", PropertyKind::Initializer).unwrap(), "class A(val n: Int) {\n    private val i = n + 1\n\n    fun foo(k: Int) {\n        val a = i\n        val b = i - 2\n        val c = foo(i)\n    }\n}\n");
    }

    #[test]
    fn reads_only_what_the_property_would_see() {
        let kinds = |text: &str, expression: &str| {
            let at = text.find(expression).unwrap();
            property(text, at..at + expression.len()).map(|(plan, _)| plan.kinds)
        };
        for text in [
            "class A {\n    fun foo(k: Int) = k + 1\n}\n",
            "class A {\n    fun foo() {\n        val k = 2\n        bar(k + 1)\n    }\n}\n",
            "class A {\n    fun foo(xs: List<Int>) {\n        for (k in xs) bar(k + 1)\n    }\n}\n",
            "class A {\n    val f = { k: Int -> k + 1 }\n}\n",
        ] {
            assert_eq!(kinds(text, "k + 1"), Err(CANNOT.into()), "{text}");
        }
        assert_eq!(kinds("class A {\n    fun f() = xs.map { it + 1 }\n}\n", "it + 1"), Err(CANNOT.into()));
        // A lambda's own parameter is its own.
        let own = "class A(private val xs: List<Int>) {\n    fun f() = xs.map { k -> k + 1 }\n}\n";
        assert_eq!(kinds(own, "xs.map { k -> k + 1 }").map(|k| k.len()), Ok(3));
        // A plain constructor parameter is seen by an initializer only.
        let parameter = "class Foo(s: String) {\n    val l = (s + \"1\").length\n}\n";
        assert_eq!(kinds(parameter, "s + \"1\""), Ok(vec![PropertyKind::Initializer, PropertyKind::Lazy]));
        let interface = "interface A {\n    fun foo(): Int {\n        return 1 + 2\n    }\n}\n";
        assert_eq!(kinds(interface, "1 + 2"), Ok(vec![PropertyKind::Getter]));
    }
}
