//! Names a rename would collide with, which IntelliJ lists in "Problems
//! Detected" before it renames: another local or parameter in the same
//! scope, another property, field or same-signature function of the class,
//! another type of the package or outer class.

use std::path::Path;

use tree_sitter::Node;

use super::lang::Lang;
use super::store::ProjectIndex;
use super::symbols::{self, NodeAt as _, Symbol, SymbolKind, EXTENDS};
use crate::domain::debugger::package_of;
use crate::domain::rename::{offset_of, Occurrence};

/// The conflicts of renaming `old`, declared in the file `declaration`
/// (whose text is `text`) with the uses `occurrences`, to `new`; empty when
/// there are none.
pub fn conflicts(index: &ProjectIndex, root: &Path, declaration: &str, text: &str, occurrences: &[Occurrence], old: &str, new: &str) -> Vec<String> {
    let lang = match declaration.rsplit('.').next() {
        Some("kt" | "kts") => Lang::Kotlin,
        Some("java") => Lang::Java,
        _ => return Vec::new(),
    };
    if old == new {
        return Vec::new();
    }
    let own = || occurrences.iter().filter(|o| o.path == declaration && o.code && o.other.is_none());
    // A declaration the index knows: a type or a member.
    let symbols = symbols::extract_shared(lang, text);
    if let Some(symbol) = symbols.iter().find(|s| s.name == old && own().any(|o| (o.line, o.col) == (s.line, s.col))) {
        return member_conflicts(index, root, declaration, lang, text, &symbols, symbol, new);
    }
    own().find_map(|o| offset_of(text, o.line, o.col)).map(|at| local_conflicts(lang, text, at, new)).unwrap_or_default()
}

fn is_value(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Field | SymbolKind::Property | SymbolKind::Constant | SymbolKind::Variable | SymbolKind::EnumMember)
}

fn is_function(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Function | SymbolKind::Method)
}

#[allow(clippy::too_many_arguments)]
fn member_conflicts(index: &ProjectIndex, root: &Path, declaration: &str, lang: Lang, text: &str, symbols: &[Symbol], symbol: &Symbol, new: &str) -> Vec<String> {
    let comparable = |other: &Symbol| {
        if symbol.kind.is_type() {
            other.kind.is_type()
        } else if is_value(symbol.kind) {
            is_value(other.kind)
        } else {
            is_function(symbol.kind) && is_function(other.kind)
        }
    };
    let types = |lang: Lang, text: &str, s: &Symbol| super::overloads::parameters(lang, text, s).map(|p| p.into_iter().map(|p| (p.ty, p.vararg)).collect::<Vec<_>>());
    let receiver = |s: &Symbol| s.supers.iter().find(|x| x.starts_with(EXTENDS)).cloned();
    // Overloads that differ in what they take aren't a conflict.
    let clashes = |other_lang: Lang, other_text: &str, other: &Symbol| {
        !is_function(symbol.kind) || receiver(symbol) == receiver(other) && types(lang, text, symbol).zip(types(other_lang, other_text, other)).is_some_and(|(a, b)| a == b)
    };
    let package = package_of(text);
    let place = match &symbol.container {
        Some(class) => {
            let kind = symbols.iter().find(|s| s.kind.is_type() && class.rsplit('.').next() == Some(s.name.as_str())).map_or("class", |s| s.kind.label());
            format!("{kind} '{class}'")
        }
        None if package.is_empty() => "the default package".to_owned(),
        None => format!("package '{package}'"),
    };
    let message = |other: &Symbol| {
        // Kotlin calls a method a function.
        let kind = if lang == Lang::Kotlin && other.kind == SymbolKind::Method { SymbolKind::Function } else { other.kind };
        let mut what = kind.label().to_owned();
        what[..1].make_ascii_uppercase();
        let call = if is_function(other.kind) { "()" } else { "" };
        format!("{what} '{new}{call}' is already declared in {place}")
    };
    if let Some(other) = symbols.iter().find(|s| s.name == new && s.container == symbol.container && comparable(s) && clashes(lang, text, s)) {
        return vec![message(other)];
    }
    // A top-level declaration's package is in other files too.
    if symbol.container.is_some() {
        return Vec::new();
    }
    for (path, entry, other) in index.symbols_named(new) {
        if path == declaration || ProjectIndex::is_external(path) || !matches!(entry.lang, Lang::Kotlin | Lang::Java) || other.container.is_some() || !comparable(other) {
            continue;
        }
        let Ok(other_text) = std::fs::read_to_string(root.join(path)) else { continue };
        if package_of(&other_text) == package && clashes(entry.lang, &other_text, other) {
            return vec![message(other)];
        }
    }
    Vec::new()
}

fn declares_function(n: Node) -> bool {
    matches!(n.kind(), "function_declaration" | "method_declaration" | "constructor_declaration" | "secondary_constructor")
}

/// The function `n` is in.
fn function_of(n: Node) -> Option<Node> {
    std::iter::successors(Some(n), |n| n.parent()).find(|n| declares_function(*n))
}

/// The block the declaration `n` is in; a function's body is the function.
fn block_of(n: Node) -> Option<Node> {
    let found = std::iter::successors(n.parent(), |n| n.parent()).find(|n| matches!(n.kind(), "statements" | "block" | "constructor_body" | "lambda_literal" | "lambda_expression" | "for_statement" | "enhanced_for_statement" | "catch_clause" | "catch_block") || declares_function(*n))?;
    let body = matches!(found.kind(), "statements" | "block" | "constructor_body") && found.parent().is_some_and(|p| declares_function(p) || p.kind() == "function_body" && p.parent().is_some_and(declares_function));
    if body { found.parent().and_then(function_of) } else { Some(found) }
}

/// Another local declared where the one at `at` is: in the same block, or
/// among the parameters and the body of the same function (in Java also in
/// a block inside, which Java forbids).
fn local_conflicts(lang: Lang, text: &str, at: usize, new: &str) -> Vec<String> {
    let Some(local) = super::locals::resolve(lang, text, at).filter(|l| !l.member && !l.type_parameter) else { return Vec::new() };
    let Some(tree) = symbols::parse(lang, text) else { return Vec::new() };
    let root = tree.root_node();
    let node = |at: usize| root.node_at(at, at);
    let Some(old) = node(local.decl) else { return Vec::new() };
    let function = |n: Node| function_of(n).map(|f| f.id());
    let Some(own) = block_of(old) else { return Vec::new() };
    let contains = |a: Node, b: Node| a.start_byte() <= b.start_byte() && b.end_byte() <= a.end_byte();
    let within = function_of(old).map_or(0..text.len(), |f| f.byte_range());
    let clash = text[within.clone()].match_indices(new).map(|(i, _)| within.start + i).any(|i| {
        // Only the whole identifiers are worth resolving.
        let Some(other) = node(i).filter(|n| n.start_byte() == i && text.get(n.byte_range()) == Some(new)) else { return false };
        if super::locals::resolve(lang, text, i).is_none_or(|l| !l.on_decl || l.decl != i || l.type_parameter) {
            return false;
        }
        block_of(other).is_some_and(|theirs| theirs.id() == own.id() || lang == Lang::Java && function(other) == function(old) && (contains(own, theirs) || contains(theirs, own)))
    });
    if !clash {
        return Vec::new();
    }
    let name = function_of(own).and_then(|f| {
        symbols::extract_shared(lang, text).iter().find(|s| s.line as usize >= f.start_position().row && s.line as usize <= f.end_position().row && matches!(s.kind, SymbolKind::Function | SymbolKind::Method | SymbolKind::Constructor)).map(|s| s.name.clone())
    });
    let place = name.map_or_else(|| "this scope".to_owned(), |n| format!("function '{n}()'"));
    vec![format!("Variable '{new}' is already declared in {place}")]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The conflicts of renaming the declaration marked `|` in `name` to
    /// `new`, beside the `others` files.
    fn found(name: &str, marked: &str, others: &[(&str, &str)], new: &str) -> Vec<String> {
        let at = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        let files: Vec<(&str, &str)> = std::iter::once((name, text.as_str())).chain(others.iter().copied()).collect();
        let (dir, index) = crate::index::nav::tests::project(&files);
        let old: String = text[at..].chars().take_while(|c| c.is_alphanumeric()).collect();
        let (line, col) = crate::index::nav::position(&text, at);
        let occurrences = [Occurrence { path: name.to_owned(), line, col, text: String::new(), code: true, other: None }];
        conflicts(&index, &dir, name, &text, &occurrences, &old, new)
    }

    #[test]
    fn a_local_in_the_same_scope_conflicts() {
        let text = "fun f(size: Int) {\n    val |a = 1\n    val b = 2\n    listOf(1).forEach { c -> val d = c }\n    if (a > b) {\n        val e = a\n    }\n}\nfun g() { val z = 1 }\n";
        assert_eq!(found("a.kt", text, &[], "b"), ["Variable 'b' is already declared in function 'f()'"]);
        assert_eq!(found("a.kt", text, &[], "size").len(), 1);
        // Shadowing below, and another function's names, are allowed.
        for free in ["c", "d", "e", "z", "other"] {
            assert!(found("a.kt", text, &[], free).is_empty(), "{free}");
        }
        let java = "class A {\n    void f() {\n        int |a = 1;\n        if (a > 0) {\n            int b = 2;\n        }\n    }\n}\n";
        assert_eq!(found("A.java", java, &[], "b").len(), 1);
    }

    #[test]
    fn a_member_of_the_class_or_package_conflicts() {
        let text = "package p\n\nclass Foo {\n    val |a = 1\n    val b = 2\n    fun run(x: Int) {}\n    fun go(x: String) {}\n}\n";
        assert_eq!(found("a.kt", text, &[], "b"), ["Property 'b' is already declared in class 'Foo'"]);
        assert!(found("a.kt", text, &[], "run").is_empty());
        let functions = "package p\n\nclass Foo {\n    fun |run(x: Int) {}\n    fun go(x: String) {}\n    fun stop(y: Int) {}\n}\n";
        assert!(found("a.kt", functions, &[], "go").is_empty());
        assert_eq!(found("a.kt", functions, &[], "stop"), ["Function 'stop()' is already declared in class 'Foo'"]);
        let class = "package p\n\nclass |Foo\n";
        assert_eq!(found("a.kt", class, &[("b.kt", "package p\n\nclass Bar\n")], "Bar"), ["Class 'Bar' is already declared in package 'p'"]);
        assert!(found("a.kt", class, &[("b.kt", "package q\n\nclass Bar\n")], "Bar").is_empty());
    }
}
