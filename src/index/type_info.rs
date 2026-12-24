//! View › Type Info (Ctrl+Shift+P), as IntelliJ's
//! `ShowExpressionTypeHandler` with `KotlinExpressionTypeProvider` /
//! `JavaTypeProvider`: the expressions at the caret whose type it can
//! show, innermost first (the selected one when there's a selection),
//! and the type of one of them.

use std::ops::Range;

use tree_sitter::Node;

use super::catches::Classes;
use super::lang::Lang;
use super::symbols;

/// An expression Type Info can show: what it selects, and the range
/// whose type is shown (a declaration's initializer, a loop or lambda
/// parameter's name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub range: Range<usize>,
    pub typed: Range<usize>,
    /// A loop or lambda parameter: typed as a receiver would be.
    pub parameter: bool,
}

/// The targets at `selection`, innermost first.
pub fn targets(lang: Lang, text: &str, selection: Range<usize>) -> Vec<Target> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return Vec::new();
    }
    let Some(tree) = symbols::parse(lang, text) else { return Vec::new() };
    let root = tree.root_node();
    let expressions = super::introduce::expressions_at(lang, text, selection.clone()).unwrap_or_default();
    let mut out: Vec<Target> = expressions
        .into_iter()
        .filter(|r| super::introduce::expression_node(lang, root, text, r.clone()).is_some_and(|n| shows_type(lang, n)))
        .map(|r| Target { range: r.clone(), typed: r, parameter: false })
        .collect();
    // A Kotlin declaration that leaves its type to inference, the caret on
    // its name (`shouldShowType`): a property's initializer, a loop or
    // lambda parameter.
    if lang == Lang::Kotlin && selection.is_empty() && out.is_empty() {
        for at in [selection.start, selection.start.saturating_sub(1)] {
            if let Some(found) = root.descendant_for_byte_range(at, at).and_then(declaration) {
                out.push(found);
                break;
            }
        }
    }
    out
}

/// Whether IntelliJ lists the expression: not a constant (`1`, `true`,
/// `null`), `this` or a lambda's function literal.
fn shows_type(lang: Lang, node: Node) -> bool {
    match lang {
        Lang::Kotlin => !matches!(
            node.kind(),
            "integer_literal" | "long_literal" | "hex_literal" | "bin_literal" | "unsigned_literal" | "real_literal" | "boolean_literal" | "character_literal" | "null" | "this_expression" | "lambda_literal"
        ),
        _ => !matches!(node.kind(), "this" | "null_literal" | "lambda_expression"),
    }
}

/// The name `node` is, or is the soft keyword of (`value`, `data`): the
/// grammar has it as a token within the identifier.
fn identifier(node: Node) -> Option<Node> {
    if node.kind() == "simple_identifier" { Some(node) } else { node.parent().filter(|p| p.kind() == "simple_identifier" && p.byte_range() == node.byte_range()) }
}

/// The untyped declaration whose name `node` is.
fn declaration(node: Node) -> Option<Target> {
    let node = identifier(node)?;
    let variable = node.parent().filter(|p| p.kind() == "variable_declaration")?;
    let mut c = variable.walk();
    if variable.named_children(&mut c).any(|n| n.kind().ends_with("type")) {
        return None;
    }
    let owner = variable.parent()?;
    // `for ((key, value) in map)`: one of a destructuring's names.
    let destructured = owner.kind() == "multi_variable_declaration";
    let owner = if destructured { owner.parent()? } else { owner };
    // `val state by …`: what its delegate holds, not the delegate's type.
    let mut c = owner.walk();
    let delegated = owner.named_children(&mut c).any(|n| n.kind() == "property_delegate");
    match owner.kind() {
        // Typed where the next statement starts (not on the end of this one).
        "property_declaration" if destructured || delegated => {
            let next = std::iter::successors(Some(owner), |n| n.parent()).find_map(|n| n.next_sibling());
            let after = next.map_or(owner.end_byte(), |n| n.start_byte());
            Some(Target { range: node.byte_range(), typed: after..after, parameter: true })
        }
        "property_declaration" => {
            let mut c = owner.walk();
            let children: Vec<Node> = owner.children(&mut c).collect();
            let eq = children.iter().position(|c| c.kind() == "=")?;
            let value = children[eq + 1..].iter().find(|c| c.is_named())?;
            Some(Target { range: owner.byte_range(), typed: value.byte_range(), parameter: false })
        }
        // Typed where the loop's body or the lambda's statements start.
        "for_statement" => {
            let mut c = owner.walk();
            let body = owner.named_children(&mut c).find(|n| n.kind() == "control_structure_body")?;
            Some(Target { range: node.byte_range(), typed: body.start_byte()..body.start_byte(), parameter: true })
        }
        "lambda_parameters" => {
            let after = owner.end_byte();
            let arrow = owner.next_sibling().filter(|n| n.kind() == "->").map_or(after, |n| n.end_byte());
            Some(Target { range: node.byte_range(), typed: arrow..arrow, parameter: true })
        }
        _ => None,
    }
}

/// The type of `target` as its declarations show it: a literal's or a
/// declared local's, a call's return type, a property's, through the
/// receivers. `receiver(at, name)` types `name` written at `at` (empty:
/// the expression ending there) as the receiver of a member after it
/// would be (a loop variable, a lambda's `it`); `function` tells a
/// function's name from a class's (`NiaTopicTag(…)` isn't a
/// constructor) and gives its return type, the call's when nothing else
/// tells it.
pub fn type_of(lang: Lang, text: &str, target: &Target, classes: Classes, receiver: &dyn Fn(usize, &str) -> Option<String>, function: Function) -> Option<String> {
    if target.parameter {
        return receiver(target.typed.start, &format!(" {}", &text[target.range.clone()]));
    }
    let tree = symbols::parse(lang, text)?;
    let node = super::introduce::expression_node(lang, tree.root_node(), text, target.typed.clone());
    // The end of an `if` is its last branch's.
    if node.is_some_and(|n| matches!(n.kind(), "if_expression" | "when_expression" | "try_expression")) {
        return None;
    }
    let callee = node.filter(|n| matches!(n.kind(), "call_expression" | "method_invocation")).and_then(|n| match lang {
        Lang::Kotlin => n.named_child(0).filter(|c| c.kind() == "simple_identifier"),
        _ => n.child_by_field_name("name").filter(|_| n.child_by_field_name("object").is_none()),
    });
    // With what a generic one's type parameters stand for.
    if lang == Lang::Java
        && node.is_some_and(|n| matches!(n.kind(), "method_invocation" | "field_access" | "identifier" | "array_access"))
        && let Some(ty) = receiver(target.typed.end, "")
    {
        return Some(ty);
    }
    let returns = callee.and_then(|c| function(&text[c.byte_range()]));
    let function_call = returns.is_some();
    node.filter(|_| !function_call)
        .and_then(|n| super::surround::expression_type(lang, n, text))
        .filter(|t| !t.is_empty())
        .or_else(|| {
            // Not the function's name read as a constructor's class.
            let callee = callee.map(|c| &text[c.byte_range()]);
            super::types::type_of(lang, text, target.typed.clone(), classes).map(|t| t.ty).filter(|t| !function_call || Some(t.split('<').next().unwrap_or(t)) != callee)
        })
        .or_else(|| if function_call { None } else { receiver(target.typed.end, "") })
        // A project function's call: its declared return type.
        .or_else(|| returns.flatten())
}

/// Tells a function's name from a class's, with its return type when
/// known ([`function`]).
pub type Function<'a> = &'a dyn Fn(&str) -> Option<Option<String>>;

/// `name` written at `at` (empty: the expression ending there), typed as
/// the receiver of a member after it would be (`nav::member_receivers`).
pub fn receiver_type(index: &super::store::ProjectIndex, lang: Lang, text: &str, at: usize, name: &str) -> Option<String> {
    let probe = format!("{}{name}.x{}", &text[..at], &text[at..]);
    let start = at + name.len() + 1;
    // With its type arguments when they are all known.
    let full = match lang {
        Lang::Kotlin => super::kotlin_types::receiver_type(index, &probe, start),
        _ => super::java_types::written_receiver_type(index, &probe, start),
    };
    let full = full.map(|t| if super::kotlin_types::is_complete(&t) { t } else { super::kotlin_types::class_name(&t) });
    full.or_else(|| super::nav::member_receivers(index, lang, &probe, start)?.into_iter().next())
}

/// Some when `name` is a function's in the index, not a class's: the
/// return type its declarations agree on (`Unit` for a block body
/// without one, as Kotlin has it), or None when it can't be told.
pub fn function(index: &super::store::ProjectIndex, name: &str) -> Option<Option<String>> {
    let (mut function, mut class) = (false, false);
    let mut returns: Vec<Option<String>> = Vec::new();
    for (path, _, s) in index.symbols_named(name) {
        class |= s.kind.is_type();
        if s.kind.is_callable() {
            function = true;
            if returns.len() < 8 {
                returns.push(index.read_text(path).and_then(|t| super::quick_doc::declaration(&t, s.line)).and_then(|d| kotlin_return_type(&d, name)));
            }
        }
    }
    if !function || class {
        return None;
    }
    let first = returns.first().cloned().flatten();
    Some(first.filter(|f| returns.iter().all(|r| r.as_deref() == Some(f.as_str()))))
}

/// The return type a Kotlin function's declaration (up to its body)
/// gives: the one written, `Unit` for a block body or none (an abstract
/// one); None for an expression body (`= …`) or anything not a `fun`.
fn kotlin_return_type(declaration: &str, name: &str) -> Option<String> {
    let fun = declaration.find("fun ")?;
    let open = [format!("{name}("), format!("`{name}`(")].iter().find_map(|call| Some(declaration[fun..].find(call.as_str())? + fun + call.len() - 1))?;
    let mut depth = 0;
    let mut close = None;
    for (i, c) in declaration[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let rest = declaration[close? + 1..].trim_start();
    if let Some(ty) = rest.strip_prefix(':') {
        let end = ty.find(['{', '=']).unwrap_or(ty.len());
        let ty = ty[..end].split(" where ").next().unwrap_or_default();
        return Some(ty.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    }
    (!rest.starts_with('=')).then(|| "Unit".to_owned())
}

/// How Kotlin's Quick Documentation (K2) shows the local declared at byte
/// `decl`: `local val name: Type` for a local property (its type
/// inferred when not written), `name: Type` for a loop or lambda
/// parameter; the type left out when it can't be told.
pub fn kotlin_local_definition(text: &str, decl: usize, classes: Classes, receiver: &dyn Fn(usize, &str) -> Option<String>, function: Function) -> Option<String> {
    let tree = symbols::parse(Lang::Kotlin, text)?;
    let name = tree.root_node().descendant_for_byte_range(decl, decl).and_then(identifier)?;
    let variable = name.parent().filter(|p| p.kind() == "variable_declaration")?;
    let owner = variable.parent()?;
    let named = &text[name.byte_range()];
    let mut c = variable.walk();
    let written = variable.named_children(&mut c).find(|n| n.kind().ends_with("type")).map(|t| text[t.byte_range()].split_whitespace().collect::<Vec<_>>().join(" "));
    let ty = written.or_else(|| declaration(name).and_then(|target| type_of(Lang::Kotlin, text, &target, classes, receiver, function)));
    let typed = |head: String| match &ty {
        Some(ty) => format!("{head}: {ty}"),
        None => head,
    };
    match owner.kind() {
        "property_declaration" => {
            let mut c = owner.walk();
            let keyword = owner.children(&mut c).find(|n| n.kind() == "binding_pattern_kind").map(|k| text[k.byte_range()].trim().to_owned())?;
            Some(typed(format!("local {keyword} {named}")))
        }
        "for_statement" | "lambda_parameters" => Some(typed(named.to_owned())),
        // One of a destructuring's names: a `val` of its own.
        "multi_variable_declaration" => {
            let property = owner.parent().filter(|p| p.kind() == "property_declaration");
            let var = property.is_some_and(|p| symbols::binding_keyword(p, text) == Some("var"));
            Some(typed(format!("local {} {named}", if var { "var" } else { "val" })))
        }
        _ => None,
    }
}

/// How Kotlin's Quick Documentation (K2) shows the implicit `it` at byte
/// `offset`: `it: Type`, or `it` when its type can't be told; None when
/// the word there isn't a lambda's implicit parameter.
pub fn kotlin_implicit_it(text: &str, offset: usize, receiver: &dyn Fn(usize, &str) -> Option<String>) -> Option<String> {
    let (word, range) = super::nav::word_at(text, offset)?;
    if word != "it" || !matches!(super::special::classify(Lang::Kotlin, text, offset)?, super::special::Special::Lambda(_)) {
        return None;
    }
    Some(match receiver(range.end, "") {
        Some(ty) => format!("it: {ty}"),
        None => "it".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(lang: Lang, text: &str) -> Vec<String> {
        let at = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        targets(lang, &text, at..at).into_iter().map(|t| text[t.range].to_owned()).collect()
    }

    #[test]
    fn lists_the_expressions_around_the_caret() {
        let text = "fun f(user: User) {\n    println(us|er.name.length + 1)\n}\n";
        assert_eq!(shown(Lang::Kotlin, text), ["user", "user.name", "user.name.length", "user.name.length + 1", "println(user.name.length + 1)"]);
        // A constant isn't listed; the expression around it is.
        assert_eq!(shown(Lang::Kotlin, "fun f(a: Int) {\n    val b = a + |1\n}\n"), ["a + 1"]);
        // A declaration leaving its type to inference, the caret on its name.
        assert_eq!(shown(Lang::Kotlin, "fun f() {\n    val sett|ings = load()\n}\n"), ["val settings = load()"]);
        assert!(shown(Lang::Kotlin, "fun f() {\n    val sett|ings: Settings = load()\n}\n").is_empty());
        assert_eq!(shown(Lang::Kotlin, "fun f(xs: List<Topic>) {\n    for (top|ic in xs) {}\n}\n"), ["topic"]);
        assert_eq!(shown(Lang::Kotlin, "fun f(m: Map<String, Topic>) {\n    for ((key, val|ue) in m) {}\n}\n"), ["value"]);
        assert_eq!(shown(Lang::Kotlin, "fun f(p: Pair<Int, Int>) {\n    val (a|a, bb) = p\n}\n"), ["aa"]);
    }

    #[test]
    fn renders_kotlin_locals_as_k2_quick_doc() {
        let none = |_: &str| Vec::new();
        let no_receiver = |_: usize, _: &str| None;
        let no_function = |_: &str| None;
        let shown = |text: &str, receiver: &dyn Fn(usize, &str) -> Option<String>| {
            let decl = text.find('|').unwrap();
            let text = text.replacen('|', "", 1);
            kotlin_local_definition(&text, decl, &none, receiver, &no_function)
        };
        assert_eq!(shown("fun f() {\n    val |v1: String = \"\"\n}\n", &no_receiver).as_deref(), Some("local val v1: String"));
        assert_eq!(shown("fun f() {\n    var |v6 = 1\n}\n", &no_receiver).as_deref(), Some("local var v6: Int"));
        assert_eq!(shown("fun f() {\n    val |v = load()\n}\n", &no_receiver).as_deref(), Some("local val v"));
        let topic = |_: usize, name: &str| (name == " topic").then(|| "Topic".to_owned());
        assert_eq!(shown("fun f(xs: List<Topic>) {\n    for (|topic in xs) {}\n}\n", &topic).as_deref(), Some("topic: Topic"));
        assert_eq!(shown("fun f(xs: List<Topic>) {\n    xs.forEach { |topic -> }\n}\n", &topic).as_deref(), Some("topic: Topic"));
        let entry = |_: usize, name: &str| match name {
            " key" => Some("String".to_owned()),
            " value" => Some("Topic".to_owned()),
            " rest" => Some("List<Topic>".to_owned()),
            _ => None,
        };
        assert_eq!(shown("fun f(m: Map<String, Topic>) {\n    for ((|key, value) in m) {}\n}\n", &entry).as_deref(), Some("local val key: String"));
        assert_eq!(shown("fun f(m: Map<String, Topic>) {\n    for ((key, |value) in m) {}\n}\n", &entry).as_deref(), Some("local val value: Topic"), "a soft keyword");
        assert_eq!(shown("fun f(m: Map<String, Topic>) {\n    m.forEach { (|key, value) -> }\n}\n", &entry).as_deref(), Some("local val key: String"));
        assert_eq!(shown("fun f(xs: List<Topic>) {\n    var (first, |rest) = xs.partition { true }\n}\n", &entry).as_deref(), Some("local var rest: List<Topic>"));
        // A function's parameter isn't a local.
        assert_eq!(shown("fun f(|x: Int) {}\n", &no_receiver), None);
    }

    #[test]
    fn renders_the_implicit_it_as_k2_quick_doc() {
        let text = "fun f(xs: List<Int>) {\n    xs.forEach { println(it) }\n    xs.forEach { x -> println(x + it) }\n}\n";
        let first = text.find("it)").unwrap();
        let int = |at: usize, name: &str| (at == first + 2 && name.is_empty()).then(|| "Int".to_owned());
        assert_eq!(kotlin_implicit_it(text, first + 1, &int).as_deref(), Some("it: Int"));
        assert_eq!(kotlin_implicit_it(text, first, &|_, _| None).as_deref(), Some("it"));
        // A lambda with a parameter has no `it`; nor is `x` one.
        assert_eq!(kotlin_implicit_it(text, text.rfind("it").unwrap(), &int), None);
        assert_eq!(kotlin_implicit_it(text, text.rfind("x +").unwrap(), &int), None);
    }

    #[test]
    fn types_what_the_declarations_show() {
        let none = |_: &str| Vec::new();
        let typed = |text: &str, receiver: &dyn Fn(usize, &str) -> Option<String>| {
            let at = text.find('|').unwrap();
            let text = text.replacen('|', "", 1);
            let target = targets(Lang::Kotlin, &text, at..at).into_iter().next().unwrap();
            type_of(Lang::Kotlin, &text, &target, &none, receiver, &|name| match name {
                "Tag" => Some(Some("Unit".to_owned())),
                "load" => Some(None),
                _ => None,
            })
        };
        let no_receiver = |_: usize, _: &str| None;
        assert_eq!(typed("fun f(topics: List<Topic>) {\n    println(top|ics)\n}\n", &no_receiver).as_deref(), Some("List<Topic>"));
        assert_eq!(typed("fun f() {\n    val na|me = \"x\"\n}\n", &no_receiver).as_deref(), Some("String"));
        assert_eq!(typed("fun f(a: Int) {\n    val b = a |> 1\n}\n", &no_receiver).as_deref(), Some("Boolean"));
        // A loop variable: as a receiver.
        let topic = |at: usize, name: &str| (at > 0 && name == " topic").then(|| "Topic".to_owned());
        assert_eq!(typed("fun f(xs: List<Topic>) {\n    for (top|ic in xs) {}\n}\n", &topic).as_deref(), Some("Topic"));
        // A function named like a class: not its constructor.
        let named = |_: usize, _: &str| Some("Tag".to_owned());
        assert_eq!(typed("fun f() {\n    T|ag(1)\n}\n", &named).as_deref(), Some("Unit"), "its return type");
        assert_eq!(typed("fun f() {\n    lo|ad(1)\n}\n", &named), None, "unknown");
    }

    #[test]
    fn reads_a_kotlin_function_return_type() {
        assert_eq!(kotlin_return_type("@Composable\nfun NiaTopicTag(\n    followed: Boolean,\n    onClick: () -> Unit,\n) {", "NiaTopicTag").as_deref(), Some("Unit"));
        assert_eq!(kotlin_return_type("suspend fun load(id: String): List<Topic> {", "load").as_deref(), Some("List<Topic>"));
        assert_eq!(kotlin_return_type("fun <T> Flow<T>.asResult(): Flow<Result<T>> =", "asResult").as_deref(), Some("Flow<Result<T>>"));
        assert_eq!(kotlin_return_type("fun twice(x: Int) = x * 2", "twice"), None);
        assert_eq!(kotlin_return_type("abstract fun clear()", "clear").as_deref(), Some("Unit"));
    }

    #[test]
    fn a_java_generic_call_is_what_its_parameters_stand_for() {
        let text = "class Main {\n    void run(Shelf<Book> shelf) {\n        shelf.load(\"a\");\n    }\n}\n";
        let shelf = "class Shelf<T> {\n    T load(String id) { return null; }\n}\n".to_owned();
        let (dir, index) = super::super::nav::tests::project(&[("Shelf.java", &shelf), ("Book.java", "class Book {}\n")]);
        let at = text.find("load").unwrap();
        let target = targets(Lang::Java, text, at..at).into_iter().next().unwrap();
        let receiver = |at: usize, name: &str| receiver_type(&index, Lang::Java, text, at, name);
        assert_eq!(type_of(Lang::Java, text, &target, &|_| vec![shelf.clone()], &receiver, &|_| None).as_deref(), Some("Book"));
        std::fs::remove_dir_all(dir).ok();
    }
}
