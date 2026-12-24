//! Syntax errors of the file being edited. Java's are IntelliJ's
//! ([`java_syntax`]); the other languages' come from the tree-sitter parse:
//! its ERROR and MISSING nodes, as the parser recovers from them.

use tree_sitter::Node;

use crate::domain::diagnostics::{Origin, Pos, Problem, Severity, SyntaxChecker};
use crate::index::lang::Lang;
use crate::index::{java_syntax, symbols};

pub struct TreeSitterSyntax {
    pub lang: Lang,
}

/// At most this many errors: past a few, recovery reports noise.
const LIMIT: usize = 20;
/// Of Java's at most this many: they aren't guesses.
const JAVA_LIMIT: usize = 500;

impl SyntaxChecker for TreeSitterSyntax {
    fn check(&self, text: &str) -> Vec<Problem> {
        if self.lang == Lang::Java
            && let Some(errors) = java_syntax::syntax_errors(text)
        {
            return errors.into_iter().take(JAVA_LIMIT).map(|e| java_problem(text, e)).collect();
        }
        let Some(tree) = symbols::parse(self.lang, text) else { return Vec::new() };
        let root = tree.root_node();
        let mut out = Vec::new();
        if root.has_error() {
            collect(root, text, &mut out);
        }
        if self.lang == Lang::Kotlin && out.len() < LIMIT {
            keywords_as_names(root, text, &mut out);
            out.sort_by_key(|p| (p.start, p.end));
        }
        out
    }
}

/// What is missing is marked at the end of the code before it, on the
/// character there or, at a line's end, past it.
fn java_problem(text: &str, error: java_syntax::SyntaxError) -> Problem {
    let start = Pos::of(text, error.range.start);
    let end = if error.range.is_empty() { Pos::new(start.line, start.col + 1) } else { Pos::of(text, error.range.end) };
    Problem { start, end, severity: Severity::Error, message: error.message.to_owned(), origin: Origin::Syntax, fix: None }
}

/// Kotlin's hard keywords, which the grammar also takes as names
/// (`val x = val`, `f(class)`); Kotlin's parser stops at them.
const HARD_KEYWORDS: &[&str] = &[
    "as", "break", "class", "continue", "do", "else", "for", "fun", "if", "in", "interface", "is", "object", "package", "return", "throw", "try", "typealias",
    "typeof", "val", "var", "when", "while",
];

/// Where a name is a whole value: an argument, an initializer, a returned
/// or assigned value. (The grammar sometimes reads valid declarations as
/// infix expressions of their keywords, `private fun` after annotations;
/// those places aren't checked.)
const VALUE_PLACES: &[&str] = &["value_argument", "property_declaration", "jump_expression", "assignment", "parenthesized_expression"];

/// A hard keyword where the tree has a name in a value's place: Kotlin's
/// "Expecting an element". Not inside an ERROR (reported already), nor
/// after `::` (`Foo::class`).
fn keywords_as_names(root: Node, text: &str, out: &mut Vec<Problem>) {
    let mut cursor = root.walk();
    'walk: loop {
        let node = cursor.node();
        let mut descend = !node.is_error();
        if node.kind() == "simple_identifier" {
            descend = false;
            let word = &text[node.byte_range()];
            let place = node.parent().map(|p| p.kind());
            if HARD_KEYWORDS.contains(&word) && place.is_some_and(|k| VALUE_PLACES.contains(&k)) && !after_double_colon(node, text) {
                let (start, end) = (Pos::of(text, node.start_byte()), Pos::of(text, node.end_byte()));
                out.push(Problem { start, end, severity: Severity::Error, message: "Expecting an element".into(), origin: Origin::Syntax, fix: None });
                if out.len() >= LIMIT {
                    return;
                }
            }
        }
        if descend && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }
}

fn after_double_colon(node: Node, text: &str) -> bool {
    text[..node.start_byte()].trim_end().ends_with("::")
}

fn collect(node: Node, text: &str, out: &mut Vec<Problem>) {
    if out.len() >= LIMIT {
        return;
    }
    // A zero-width node holding the error itself: a MISSING leaf the
    // grammar hides (Kotlin's `simple_identifier` over `_alpha_identifier`).
    let hidden_missing = node.has_error() && node.start_byte() == node.end_byte() && node.child_count() == 0;
    if node.is_missing() || hidden_missing {
        // IntelliJ: "'}' expected", at the place it should be.
        let at = Pos::of(text, node.start_byte());
        let what = if hidden_missing { node.kind().trim_start_matches("simple_") } else { node.kind() };
        let message = if what.chars().all(|c| c.is_alphanumeric() || c == '_') { format!("{} expected", what.replace('_', " ")) } else { format!("'{what}' expected") };
        out.push(Problem { start: at, end: Pos::new(at.line, at.col + 1), severity: Severity::Error, message, origin: Origin::Syntax, fix: None });
        return;
    }
    if node.is_error() {
        // The unexpected text, on its first line only.
        let start = node.start_byte();
        let line_end = text[start..].find('\n').map_or(text.len(), |i| start + i);
        let end = node.end_byte().min(line_end).max(start);
        let snippet: String = text[start..end].trim().chars().take(30).collect();
        let message = if snippet.is_empty() { "Unexpected tokens".to_owned() } else { format!("Unexpected tokens: {snippet}") };
        let (s, mut e) = (Pos::of(text, start), Pos::of(text, end));
        if e == s {
            e.col += 1;
        }
        out.push(Problem { start: s, end: e, severity: Severity::Error, message, origin: Origin::Syntax, fix: None });
        return;
    }
    if !node.has_error() {
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, text, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_kotlin_and_java_errors() {
        let ok = TreeSitterSyntax { lang: Lang::Kotlin };
        assert!(ok.check("fun f() {\n    val x = 1\n}\n").is_empty());
        let broken = ok.check("fun f() {\n    val x = \n}\nclass A {\n");
        assert!(!broken.is_empty());
        assert!(broken.iter().all(|p| p.severity == Severity::Error && p.origin == Origin::Syntax));
        let p = ok.check("class A {\n    fun f() {\n        val x = (1 + )\n    }\n}\n");
        assert!(!p.is_empty(), "{p:?}");
        let java = TreeSitterSyntax { lang: Lang::Java };
        let p = java.check("class A {\n    void f() {\n        int x = 1\n    }\n}\n");
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].start.line, 2);
        assert!(p[0].message.contains("';'"), "{p:?}");
    }

    #[test]
    fn kotlin_keywords_are_not_values() {
        let kt = TreeSitterSyntax { lang: Lang::Kotlin };
        for text in ["fun f() {\n    val x = val\n}\n", "fun f() {\n    g(class)\n}\n", "fun f(): Int {\n    return while\n}\n"] {
            let p = kt.check(text);
            assert_eq!(p.len(), 1, "{text}: {p:?}");
            assert_eq!((p[0].start.line, p[0].message.as_str()), (1, "Expecting an element"), "{text}");
        }
        // Valid uses: `::class`, names that are soft keywords, keywords in strings.
        assert!(kt.check("fun f() {\n    g(A::class, value, data)\n    val s = \"val\"\n}\n").is_empty());
    }
}

