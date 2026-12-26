//! The lambdas that implement a functional interface (a Kotlin `fun
//! interface`, a Java interface with one abstract method), which Go to
//! Implementation lists beside the classes, as IntelliJ does: `Name { … }`,
//! a declaration typed with it, a lambda passed to a function of the
//! project that takes it, or assigned to a property typed with it; method
//! references (`::handle`) too. Read from the syntax tree; a callee or
//! property whose name other declarations give a different type is left out.

use std::collections::{HashMap, HashSet};

use tree_sitter::Node;

use crate::domain::overrides::parameter_type;

use super::functional;
use super::lang::Lang;
use super::nav::{Target, position};
use super::store::ProjectIndex;
use super::symbols::{self, Symbol, SymbolKind};

const LIMIT: usize = 500;

/// Where a function takes the interface.
struct Taking {
    at: usize,
    name: String,
    last: bool,
}

/// The lambdas of the project converted to the interface `name`, declared
/// in the file at `path`; none when it is no functional interface, or
/// another class has its name.
pub fn lambdas(index: &ProjectIndex, path: &str, name: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<Target> {
    let unique = index.symbols_named(name).filter(|(_, _, s)| s.kind.is_type()).count() == 1;
    if !unique || functional::method(index, functional::Place::File(path), name).is_none() {
        return Vec::new();
    }
    let jvm = |lang: Lang| matches!(lang, Lang::Kotlin | Lang::Java);
    let texts: Vec<(&str, Lang, String)> = index
        .files
        .iter()
        .filter(|(p, e)| jvm(e.lang) && !ProjectIndex::is_external(p))
        .filter_map(|(p, e)| Some((p.as_str(), e.lang, read(p)?)))
        .collect();
    let taking = taking(index, name, &texts);
    let holding = holding(index, name, &texts);
    let mut out = Vec::new();
    for (path, lang, text) in &texts {
        if !mentions(text, name) && !taking.keys().chain(&holding).any(|f| mentions(text, f)) {
            continue;
        }
        let Some(tree) = symbols::parse(*lang, text) else { continue };
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            // `this::handle` parses as a member of `this`.
            let bound = node.kind() == "navigation_expression"
                && named_children(node).last().is_some_and(|c| text_of(*c, text).starts_with("::") && text_of(*c, text) != "::class");
            let kind = if bound { "callable_reference" } else { node.kind() };
            let assigned = || node.parent().and_then(|p| assignee(p, node)).is_some_and(|to| holds(to, text, *lang, name, &holding));
            let matched = match kind {
                "lambda_literal" | "callable_reference" => kotlin_converts(node, text, name, &taking) || assigned(),
                "lambda_expression" | "method_reference" => java_converts(node, text, name, &taking) || assigned(),
                _ => false,
            };
            if matched {
                let written = if matches!(kind, "callable_reference" | "method_reference") { "Method reference" } else { "Lambda" };
                out.push(target(index, path, *lang, text, node.start_byte(), written));
                if out.len() >= LIMIT {
                    return out;
                }
            }
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
    }
    out.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
    out
}

fn mentions(text: &str, word: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(i, _)| !text[..i].ends_with(is_word) && !text[i + word.len()..].starts_with(is_word))
}

/// The parameter types of a function or constructor, with their names.
fn parameters(text: &str, lang: Lang, symbol: &Symbol) -> Option<Vec<(String, String)>> {
    let at = crate::domain::rename::offset_of(text, symbol.line, symbol.col)?;
    let kotlin = lang == Lang::Kotlin;
    Some(
        crate::domain::parameter_info::parameters(text, at)?
            .iter()
            .map(|p| {
                let before = if kotlin { p.split(':').next().unwrap_or(p) } else { p.split(" = ").next().unwrap_or(p) };
                let name = before.split_whitespace().last().unwrap_or_default().to_owned();
                (name, parameter_type(p, kotlin).trim_end_matches('?').to_owned())
            })
            .collect(),
    )
}

fn takes_arguments(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Method | SymbolKind::Function | SymbolKind::Constructor | SymbolKind::Class)
}

/// The project's functions with a parameter of type `name`, by their own
/// names. A position another declaration of that name types differently
/// can't be told apart by the name alone, and is left out.
fn taking(index: &ProjectIndex, name: &str, texts: &[(&str, Lang, String)]) -> HashMap<String, Vec<Taking>> {
    let by_path: HashMap<&str, (Lang, &str)> = texts.iter().map(|(p, l, t)| (*p, (*l, t.as_str()))).collect();
    let mut out: HashMap<String, Vec<Taking>> = HashMap::new();
    for (path, lang, text) in texts.iter().filter(|(_, _, t)| mentions(t, name)) {
        let Some(entry) = index.file(path) else { continue };
        for symbol in entry.symbols.iter().filter(|s| takes_arguments(s.kind)) {
            let Some(params) = parameters(text, *lang, symbol) else { continue };
            for (at, (parameter, _)) in params.iter().enumerate().filter(|(_, (_, ty))| ty == name) {
                let others = index.project_symbols_named(&symbol.name).filter(|(_, _, s)| takes_arguments(s.kind));
                let agreed = others.into_iter().all(|(p, _, s)| {
                    let Some(&(lang, text)) = by_path.get(p) else { return true };
                    parameters(text, lang, s).is_none_or(|ps| ps.get(at).is_none_or(|(_, t)| t == name))
                });
                if agreed {
                    out.entry(symbol.name.clone()).or_default().push(Taking { at, name: parameter.clone(), last: at + 1 == params.len() });
                }
            }
        }
    }
    out
}

fn text_of<'a>(node: Node, text: &'a str) -> &'a str {
    text.get(node.byte_range()).unwrap_or_default()
}

fn named_children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).filter(|c| !c.kind().ends_with("comment")).collect()
}

/// The last name of a type or callee: `a.b.Clicker<T>?` → `Clicker`.
fn last_name(written: &str) -> &str {
    let written = written.split(['<', '(']).next().unwrap_or(written).trim().trim_end_matches('?');
    written.rsplit('.').next().unwrap_or(written).trim()
}

fn kotlin_converts(lambda: Node, text: &str, name: &str, taking: &HashMap<String, Vec<Taking>>) -> bool {
    let Some(parent) = lambda.parent() else { return false };
    let callee = |suffix: Node| -> Option<&str> {
        let call = suffix.parent().filter(|c| c.kind() == "call_expression")?;
        let function = call.named_child(0)?;
        Some(match function.kind() {
            "navigation_expression" => text_of(named_children(function).into_iter().last()?, text).trim_start_matches(['.', '?']),
            _ => last_name(text_of(function, text)),
        })
    };
    match parent.kind() {
        "annotated_lambda" => parent.parent().and_then(callee).is_some_and(|f| f == name || taking.get(f).is_some_and(|t| t.iter().any(|t| t.last))),
        "value_argument" => {
            let Some(arguments) = parent.parent() else { return false };
            let Some(function) = arguments.parent().and_then(callee) else { return false };
            if function == name {
                return true;
            }
            let at = named_children(arguments).iter().position(|a| a.id() == parent.id());
            let first = parent.named_child(0).filter(|c| c.id() != lambda.id() && c.kind() == "simple_identifier");
            let label = first.filter(|_| text_of(parent, text).contains('=')).map(|c| text_of(c, text));
            taking.get(function).is_some_and(|t| t.iter().any(|t| match label {
                Some(label) => label == t.name,
                None => at == Some(t.at),
            }))
        }
        "property_declaration" => named_children(parent)
            .into_iter()
            .find(|c| c.kind() == "variable_declaration")
            .and_then(|v| named_children(v).into_iter().nth(1))
            .is_some_and(|ty| last_name(text_of(ty, text)) == name),
        _ => false,
    }
}

fn java_converts(lambda: Node, text: &str, name: &str, taking: &HashMap<String, Vec<Taking>>) -> bool {
    let Some(parent) = lambda.parent() else { return false };
    let typed = |node: Option<Node>| node.and_then(|n| n.child_by_field_name("type")).is_some_and(|ty| last_name(text_of(ty, text)) == name);
    match parent.kind() {
        "variable_declarator" => typed(parent.parent()),
        "cast_expression" => typed(Some(parent)),
        "return_statement" => {
            let mut at = parent.parent();
            while let Some(node) = at.filter(|n| !matches!(n.kind(), "method_declaration" | "lambda_expression")) {
                at = node.parent();
            }
            typed(at)
        }
        "argument_list" => {
            let Some(call) = parent.parent() else { return false };
            let function = match call.kind() {
                "method_invocation" => call.child_by_field_name("name"),
                "object_creation_expression" => call.child_by_field_name("type"),
                _ => None,
            };
            let at = named_children(parent).iter().position(|a| a.id() == lambda.id());
            function.and_then(|f| taking.get(last_name(text_of(f, text)))).is_some_and(|t| t.iter().any(|t| at == Some(t.at)))
        }
        _ => false,
    }
}

/// The left side of the assignment `parent`, when `value` is its right.
fn assignee<'t>(parent: Node<'t>, value: Node) -> Option<Node<'t>> {
    let children = named_children(parent);
    let right = matches!(parent.kind(), "assignment" | "assignment_expression") && children.last().is_some_and(|c| c.id() == value.id());
    children.first().copied().filter(|_| right)
}

/// Whether what `to` assigns is typed `name`: a local declared so, or one
/// of the properties and fields that are.
fn holds(to: Node, text: &str, lang: Lang, name: &str, holding: &HashSet<String>) -> bool {
    let written = text_of(to, text);
    let last = written.rsplit('.').next().unwrap_or(written).trim();
    let at = to.end_byte() - last.len();
    if last.len() == written.len()
        && let Some(local) = super::locals::resolve(lang, text, at).filter(|l| !l.member)
    {
        return declares(text, lang, local.decl, last, name);
    }
    holding.contains(last)
}

/// Whether the declaration of `variable` at `at` writes the type `name`.
fn declares(text: &str, lang: Lang, at: usize, variable: &str, name: &str) -> bool {
    let Some(after) = text.get(at + variable.len()..) else { return false };
    let written = if lang == Lang::Kotlin {
        let Some(ty) = after.trim_start().strip_prefix(':') else { return false };
        ty.trim_start().split(['=', ',', ')', '{', '\n', '<']).next().unwrap_or("")
    } else {
        text[..at].trim_end().rsplit(char::is_whitespace).next().unwrap_or("")
    };
    last_name(written) == name
}

/// The project's properties and fields typed `name`. A name that others
/// type differently can't be told apart, and is left out.
fn holding(index: &ProjectIndex, name: &str, texts: &[(&str, Lang, String)]) -> HashSet<String> {
    let by_path: HashMap<&str, (Lang, &str)> = texts.iter().map(|(p, l, t)| (*p, (*l, t.as_str()))).collect();
    let typed = |path: &str, symbol: &Symbol| {
        let &(lang, text) = by_path.get(path)?;
        let at = crate::domain::rename::offset_of(text, symbol.line, symbol.col)?;
        Some(declares(text, lang, at, &symbol.name, name))
    };
    let holds = |s: &Symbol| matches!(s.kind, SymbolKind::Property | SymbolKind::Field);
    let mut out = HashSet::new();
    for (path, _, _) in texts.iter().filter(|(_, _, t)| mentions(t, name)) {
        let Some(entry) = index.file(path) else { continue };
        for symbol in entry.symbols.iter().filter(|s| holds(s)) {
            if typed(path, symbol) == Some(true) && index.project_symbols_named(&symbol.name).filter(|(_, _, s)| holds(s)).all(|(p, _, s)| typed(p, s) != Some(false)) {
                out.insert(symbol.name.clone());
            }
        }
    }
    out
}

/// The lambda or reference as a row of the chooser: "Lambda in onCreate()".
fn target(index: &ProjectIndex, path: &str, lang: Lang, text: &str, at: usize, written: &str) -> Target {
    let (line, col) = position(text, at);
    let around = index.file(path).and_then(|e| {
        e.symbols
            .iter()
            .filter(|s| s.line <= line && line <= s.end_line && !matches!(s.kind, SymbolKind::Field | SymbolKind::Property))
            .min_by_key(|s| s.end_line - s.line)
    });
    let shown = match around {
        Some(s) if takes_arguments(s.kind) && s.kind != SymbolKind::Class => format!("{written} in {}()", s.name),
        Some(s) => format!("{written} in {}", s.name),
        None => format!("{written} in {}", path.rsplit('/').next().unwrap_or(path)),
    };
    Target { path: path.to_owned(), line, col, name: shown, label: format!("{} · {}", written.to_lowercase(), lang.name()), container: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::store::FileEntry;
    use crate::index::symbols::Declared;

    fn index_of(files: &[(&str, Lang, &str)]) -> ProjectIndex {
        let mut index = ProjectIndex::default();
        for (path, lang, text) in files {
            let Declared { symbols, anonymous } = symbols::declared(*lang, text);
            index.insert_for_test(path, FileEntry { lang: *lang, mtime: 0, size: 0, symbols, bridges: Vec::new(), anonymous });
        }
        index
    }

    fn found(files: &[(&str, Lang, &str)], name: &str) -> Vec<String> {
        let index = index_of(files);
        let read = |p: &str| files.iter().find(|f| f.0 == p).map(|f| f.2.to_owned());
        lambdas(&index, files[0].0, name, &read).into_iter().map(|t| format!("{}:{} {}", t.path, t.line, t.name)).collect()
    }

    #[test]
    fn lambdas_of_a_fun_interface() {
        let a = "fun interface Clicker { fun click(x: Int) }\nfun register(id: Int, c: Clicker) {}\nfun listen(c: Clicker? = null) {}\nfun other(run: () -> Unit) {}\n";
        let b = "fun use() {\n    val c = Clicker { it }\n    val d: Clicker = { x -> x }\n    register(1) { it }\n    register(1, { it })\n    listen(c = { it })\n    other { }\n}\n";
        let j = "class J {\n    Clicker e = x -> {};\n    void f() {\n        AKt.register(1, x -> {});\n    }\n    Clicker g() {\n        return x -> {};\n    }\n}\n";
        assert_eq!(
            found(&[("A.kt", Lang::Kotlin, a), ("B.kt", Lang::Kotlin, b), ("J.java", Lang::Java, j)], "Clicker"),
            [
                "B.kt:1 Lambda in use()",
                "B.kt:2 Lambda in use()",
                "B.kt:3 Lambda in use()",
                "B.kt:4 Lambda in use()",
                "B.kt:5 Lambda in use()",
                "J.java:1 Lambda in J",
                "J.java:3 Lambda in f()",
                "J.java:6 Lambda in g()",
            ]
        );
    }

    #[test]
    fn assigned_lambdas_and_method_references() {
        let a = "fun interface Clicker { fun click(x: Int) }\nclass Button {\n    var onClick: Clicker? = null\n}\nfun register(c: Clicker) {}\n";
        let b = "class Screen(val button: Button) {\n    fun handle(x: Int) {}\n    fun use() {\n        button.onClick = { it }\n        button.onClick = Clicker(::handle)\n        register(this::handle)\n        val c: Clicker = ::handle\n        var other = 0\n        other = 1\n    }\n}\n";
        let j = "class J {\n    Clicker saved;\n    void f() {\n        saved = x -> {};\n        this.saved = this::g;\n        AKt.register(this::g);\n    }\n    void g(int x) {}\n}\n";
        assert_eq!(
            found(&[("A.kt", Lang::Kotlin, a), ("B.kt", Lang::Kotlin, b), ("J.java", Lang::Java, j)], "Clicker"),
            [
                "B.kt:3 Lambda in use()",
                "B.kt:4 Method reference in use()",
                "B.kt:5 Method reference in use()",
                "B.kt:6 Method reference in use()",
                "J.java:3 Lambda in f()",
                "J.java:4 Method reference in f()",
                "J.java:5 Method reference in f()",
            ]
        );
    }

    #[test]
    fn not_for_a_plain_interface_or_an_ambiguous_callee() {
        let plain = "interface Two { fun a(); fun b() }\nfun t(x: Two) {}\n";
        assert!(found(&[("A.kt", Lang::Kotlin, plain)], "Two").is_empty());
        let a = "fun interface Clicker { fun click() }\nfun on(c: Clicker) {}\nfun on(r: Runnable) {}\nfun use() {\n    on { }\n}\n";
        assert!(found(&[("A.kt", Lang::Kotlin, a)], "Clicker").is_empty());
    }
}
