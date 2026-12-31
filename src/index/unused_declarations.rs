//! The declarations of a Kotlin or Java file nothing in it uses: local
//! variables, private functions, properties, fields and methods, as
//! IntelliJ's unused highlighting grays their names. Nothing outside the
//! file can see them, so a name its text writes only once is unused. What
//! an annotation may hand to a framework is left alone.

use std::collections::HashMap;
use std::ops::Range;

use tree_sitter::Node;

use super::lang::Lang;

/// An unused declaration: its name's bytes and IntelliJ's message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unused {
    pub name: Range<usize>,
    pub message: String,
}

/// The unused declarations of `text`, in order.
pub fn unused_declarations(lang: Lang, text: &str) -> Vec<Unused> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return Vec::new();
    }
    let Some(tree) = super::symbols::parse(lang, text) else { return Vec::new() };
    let mut declared = Vec::new();
    let mut comments = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "line_comment" | "multiline_comment" | "block_comment" => {
                comments.push(node.byte_range());
                continue;
            }
            // `@file:Suppress("unused")`.
            "file_annotation" if suppresses(&text[node.byte_range()]) => return Vec::new(),
            _ => {}
        }
        if lang == Lang::Kotlin {
            kotlin(node, text, &mut declared);
        } else {
            java(node, text, &mut declared);
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    if declared.is_empty() {
        return Vec::new();
    }
    comments.sort_by_key(|c| c.start);
    let mut written: HashMap<&str, Vec<usize>> = declared.iter().map(|d| (&text[d.unused.name.clone()], Vec::new())).collect();
    let mut from = 0;
    for comment in comments.into_iter().chain([text.len()..text.len()]) {
        let code = &text[from.min(comment.start)..comment.start];
        let mut at = from.min(comment.start);
        for piece in code.split_inclusive(|c: char| !(c.is_alphanumeric() || c == '_')) {
            let word = piece.trim_end_matches(|c: char| !(c.is_alphanumeric() || c == '_'));
            if let Some(places) = written.get_mut(word) {
                places.push(at);
            }
            at += piece.len();
        }
        from = comment.end;
    }
    let mut out: Vec<Unused> = declared
        .into_iter()
        // The declaration is the only place its scope writes the name.
        .filter(|d| written[&text[d.unused.name.clone()]].iter().filter(|at| d.scope.contains(*at)).count() == 1)
        .map(|d| d.unused)
        .collect();
    out.sort_by_key(|u| u.name.start);
    out
}

struct Declared {
    unused: Unused,
    /// Where its name can be used.
    scope: Range<usize>,
}

fn suppresses(annotation: &str) -> bool {
    annotation.contains("Suppress") && ["\"unused\"", "\"UNUSED_VARIABLE\"", "\"UnusedSymbol\"", "\"all\""].iter().any(|what| annotation.contains(what))
}

fn child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).find(|c| c.kind() == kind)
}

fn modifiers_text<'a>(node: Node, text: &'a str) -> &'a str {
    child(node, "modifiers").map_or("", |m| &text[m.byte_range()])
}

fn has_modifier(node: Node, text: &str, words: &[&str]) -> bool {
    modifiers_text(node, text).split_whitespace().any(|w| words.contains(&w))
}

fn annotated(node: Node) -> bool {
    let Some(modifiers) = child(node, "modifiers") else { return false };
    let mut cursor = modifiers.walk();
    let found = modifiers.children(&mut cursor).any(|c| matches!(c.kind(), "annotation" | "marker_annotation"));
    found
}

/// Whether `node` or what it is in suppresses the warning: an annotation,
/// or `//noinspection unused` above it.
fn suppressed(node: Node, text: &str) -> bool {
    std::iter::successors(Some(node), |n| n.parent()).any(|n| {
        suppresses(modifiers_text(n, text))
            || n.prev_named_sibling().is_some_and(|s| s.kind().ends_with("comment") && text[s.byte_range()].contains("noinspection") && text[s.byte_range()].to_lowercase().contains("unused"))
    })
}

fn declare(out: &mut Vec<Declared>, text: &str, at: Node, name: Node, scope: Node, message: impl FnOnce(&str) -> String) {
    let word = &text[name.byte_range()];
    if word.is_empty() || word == "_" || word.starts_with('`') || suppressed(at, text) {
        return;
    }
    out.push(Declared { unused: Unused { name: name.byte_range(), message: message(word) }, scope: scope.byte_range() });
}

fn kotlin(node: Node, text: &str, out: &mut Vec<Declared>) {
    let Some(file) = std::iter::successors(Some(node), |n| n.parent()).last() else { return };
    // What the language or a tool calls without writing its name.
    let called = ["operator", "override", "actual", "expect", "external"];
    match node.kind() {
        "function_declaration" if has_modifier(node, text, &["private"]) && !annotated(node) && !has_modifier(node, text, &called) => {
            let Some(name) = child(node, "simple_identifier") else { return };
            // An entry point, and what serialization calls.
            if !["main", "readResolve", "writeReplace", "readObject", "writeObject"].contains(&&text[name.byte_range()]) {
                declare(out, text, node, name, file, |n| format!("Function \"{n}\" is never used"));
            }
        }
        "property_declaration" => {
            if annotated(node) || has_modifier(node, text, &called) {
                return;
            }
            let local = node.parent().filter(|p| p.kind() == "statements" && p.parent().is_some_and(|g| g.kind() != "source_file"));
            if let Some(block) = local {
                // Its delegate is called to read and write it.
                if child(node, "property_delegate").is_some() {
                    return;
                }
                let entries: Vec<Node> = match child(node, "multi_variable_declaration") {
                    Some(multi) => {
                        let mut cursor = multi.walk();
                        multi.named_children(&mut cursor).filter(|c| c.kind() == "variable_declaration").collect()
                    }
                    None => child(node, "variable_declaration").into_iter().collect(),
                };
                // A `do`'s variable is seen by its `while`.
                let scope = std::iter::successors(block.parent(), |p| p.parent()).take(2).find(|p| p.kind() == "do_while_statement").unwrap_or(block);
                for name in entries.into_iter().filter_map(|e| child(e, "simple_identifier")) {
                    declare(out, text, node, name, scope, |_| "Unused variable".to_owned());
                }
            } else if has_modifier(node, text, &["private"]) {
                let Some(name) = child(node, "variable_declaration").and_then(|v| child(v, "simple_identifier")) else { return };
                if &text[name.byte_range()] == "serialVersionUID" {
                    return;
                }
                declare(out, text, node, name, file, |n| format!("Property \"{n}\" is never used"));
            }
        }
        _ => {}
    }
}

fn java(node: Node, text: &str, out: &mut Vec<Declared>) {
    let declarators = |node: Node<'_>| -> Vec<Range<usize>> {
        let mut cursor = node.walk();
        node.children_by_field_name("declarator", &mut cursor).filter_map(|d| d.child_by_field_name("name")).map(|n| n.byte_range()).collect()
    };
    let Some(file) = std::iter::successors(Some(node), |n| n.parent()).last() else { return };
    let name_at = |range: Range<usize>| file.descendant_for_byte_range(range.start, range.end);
    match node.kind() {
        "local_variable_declaration" if !annotated(node) => {
            let scope = match node.parent() {
                Some(p) if matches!(p.kind(), "block" | "constructor_body") => p,
                // A `case`'s variable is seen by the later cases.
                Some(p) if p.kind() == "switch_block_statement_group" => p.parent().unwrap_or(p),
                _ => return,
            };
            for name in declarators(node).into_iter().filter_map(name_at) {
                declare(out, text, node, name, scope, |n| format!("Variable '{n}' is never used"));
            }
        }
        "field_declaration" if has_modifier(node, text, &["private"]) && !annotated(node) => {
            // An annotated class may read its fields itself (Lombok, Room).
            if std::iter::successors(node.parent(), |n| n.parent()).any(annotated) {
                return;
            }
            for name in declarators(node).into_iter().filter_map(name_at) {
                if !["serialVersionUID", "serialPersistentFields"].contains(&&text[name.byte_range()]) {
                    declare(out, text, node, name, file, |n| format!("Private field '{n}' is never used"));
                }
            }
        }
        "method_declaration" if has_modifier(node, text, &["private"]) && !annotated(node) && !has_modifier(node, text, &["native"]) => {
            let Some(name) = node.child_by_field_name("name") else { return };
            // Serialization calls these.
            if ["writeObject", "readObject", "readObjectNoData", "writeReplace", "readResolve", "main"].contains(&&text[name.byte_range()]) {
                return;
            }
            let types = node.child_by_field_name("parameters").map_or_else(Vec::new, |parameters| {
                let mut cursor = parameters.walk();
                parameters
                    .named_children(&mut cursor)
                    .filter_map(|p| match p.kind() {
                        "formal_parameter" => Some(text[p.child_by_field_name("type")?.byte_range()].to_owned()),
                        "spread_parameter" => Some(format!("{}...", &text[p.named_child(0).filter(|c| c.kind() != "modifiers").or_else(|| p.named_child(1))?.byte_range()])),
                        _ => None,
                    })
                    .collect()
            });
            declare(out, text, node, name, file, |n| format!("Private method '{n}({})' is never used", types.join(", ")));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(lang: Lang, text: &str) -> Vec<(&str, String)> {
        unused_declarations(lang, text).into_iter().map(|u| (&text[u.name], u.message)).collect()
    }

    #[test]
    fn kotlin_unused_declarations() {
        let text = r#"
class A(private val kept: Int) {
    private val unused = 1
    private val used = 2
    private val inTemplate = 3
    private val onlyInComment = 4 // onlyInComment
    @Volatile private var annotated = 5
    private fun helper() = used
    private fun String.shout() = this
    @Preview private fun PreviewScreen() {}
    private operator fun plus(x: Int) = x
    private fun readResolve(): Any = this
    override fun toString(): String {
        val dead = 1
        val live = 2
        val (first, _) = pair()
        val lazyOne by lazy { 1 }
        items.forEach { val inner = it }
        do { val seen = next() } while (seen > 0)
        return "$live $inTemplate".shout()
    }
}
private fun top() = 1
fun public() = 2
"#;
        assert_eq!(
            found(Lang::Kotlin, text),
            vec![
                ("unused", "Property \"unused\" is never used".into()),
                ("onlyInComment", "Property \"onlyInComment\" is never used".into()),
                ("helper", "Function \"helper\" is never used".into()),
                ("dead", "Unused variable".into()),
                ("first", "Unused variable".into()),
                ("inner", "Unused variable".into()),
                ("top", "Function \"top\" is never used".into()),
            ]
        );
        assert!(found(Lang::Kotlin, "@file:Suppress(\"unused\")\nprivate fun a() = 1\n").is_empty());
        assert!(found(Lang::Kotlin, "class B {\n    @Suppress(\"unused\")\n    private fun a() = 1\n    //noinspection unused\n    private val b = 1\n}\n").is_empty());
    }

    #[test]
    fn a_statement_starting_with_a_parenthesis() {
        let text = "fun run(tool: Any) {\n    val context = create(tool)\n    (tool as Inspection).level = 1\n    use(context)\n    wrap(context\n        (1))\n}\n";
        assert_eq!(found(Lang::Kotlin, text), vec![]);
        let tree = crate::index::symbols::parse(Lang::Kotlin, text).unwrap();
        assert!(!tree.root_node().has_error(), "{}", tree.root_node().to_sexp());
    }

    #[test]
    fn java_unused_declarations() {
        let text = r#"
class A {
    private static final long serialVersionUID = 1L;
    private int dead, live;
    @Inject private Object injected;
    private void unused(List<String> names, int... rest) {}
    private void used() {}
    private Object writeReplace() { return this; }
    public void run(int argument) {
        int gone = 1;
        int kept = live;
        for (int i = 0; ; ) { used(kept); break; }
        switch (argument) {
            case 1:
                int shared = 1;
                break;
            default:
                shared = 2;
        }
    }
}
"#;
        assert_eq!(
            found(Lang::Java, text),
            vec![
                ("dead", "Private field 'dead' is never used".into()),
                ("unused", "Private method 'unused(List<String>, int...)' is never used".into()),
                ("gone", "Variable 'gone' is never used".into()),
            ]
        );
        assert!(found(Lang::Java, "@Entity class B { private int column; }").is_empty());
    }
}
