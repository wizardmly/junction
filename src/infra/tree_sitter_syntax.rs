//! Syntax errors of the file being edited. Java's and Kotlin's are IntelliJ's
//! ([`java_syntax`], [`kotlin_syntax`]); the other languages' come from the
//! tree-sitter parse: its ERROR and MISSING nodes, as the parser recovers from
//! them.

use std::ops::Range;

use tree_sitter::Node;

use crate::domain::diagnostics::{Origin, Pos, Problem, Severity, SyntaxChecker};
use crate::index::lang::Lang;
use crate::index::{java_syntax, kotlin_syntax, symbols};

pub struct TreeSitterSyntax {
    lang: Lang,
    /// A `.kts` file.
    script: bool,
}

impl TreeSitterSyntax {
    pub fn new(lang: Lang, path: &str) -> Self {
        TreeSitterSyntax { lang, script: path.ends_with(".kts") }
    }
}

/// At most this many errors: past a few, recovery reports noise.
const LIMIT: usize = 20;
/// Of IntelliJ's at most this many: they aren't guesses.
const INTELLIJ_LIMIT: usize = 500;

impl SyntaxChecker for TreeSitterSyntax {
    fn check(&self, text: &str) -> Vec<Problem> {
        let of_intellij: Option<Vec<_>> = match self.lang {
            Lang::Java => java_syntax::syntax_errors(text).map(|errors| errors.into_iter().map(|e| (e.range, e.message)).collect()),
            Lang::Kotlin => kotlin_syntax::syntax_errors(text, self.script).map(|errors| errors.into_iter().map(|e| (e.range, e.message)).collect()),
            _ => None,
        };
        if let Some(errors) = of_intellij {
            return errors.into_iter().take(INTELLIJ_LIMIT).map(|(range, message)| intellij_problem(text, range, message)).collect();
        }
        let Some(tree) = symbols::parse(self.lang, text) else { return Vec::new() };
        let root = tree.root_node();
        let mut out = Vec::new();
        if root.has_error() {
            collect(root, text, &mut out);
        }
        out
    }
}

/// What is missing is marked at the end of the code before it, on the
/// character there or, at a line's end, past it.
fn intellij_problem(text: &str, range: Range<usize>, message: &str) -> Problem {
    let start = Pos::of(text, range.start);
    let end = if range.is_empty() { Pos::new(start.line, start.col + 1) } else { Pos::of(text, range.end) };
    Problem { start, end, severity: Severity::Error, message: message.to_owned(), origin: Origin::Syntax, fix: None }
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

    fn problems(lang: Lang, path: &str, text: &str) -> Vec<(u32, u32, u32, String)> {
        let found = TreeSitterSyntax::new(lang, path).check(text);
        assert!(found.iter().all(|p| p.severity == Severity::Error && p.origin == Origin::Syntax));
        found.into_iter().map(|p| (p.start.line, p.start.col, p.end.col, p.message)).collect()
    }

    #[test]
    fn finds_kotlin_and_java_errors() {
        let kotlin = |text| problems(Lang::Kotlin, "A.kt", text);
        assert_eq!(kotlin("fun f() {\n    val x = 1\n}\n"), []);
        // Past the end of the line, not in the code below.
        assert_eq!(kotlin("class A {\n    fun f() {\n        val x =\n    }\n}\n"), [(2, 15, 16, "Expecting an expression".into())]);
        assert_eq!(kotlin("fun f() {\n    val x = val\n}\n"), [(1, 11, 12, "Expecting an expression".into()), (1, 15, 16, "Expecting property name or receiver type".into())]);
        let java = problems(Lang::Java, "A.java", "class A {\n    void f() {\n        int x = 1\n    }\n}\n");
        assert_eq!(java, [(2, 17, 18, "';' expected".into())]);
    }

    #[test]
    fn statements_are_only_in_scripts() {
        let text = "plugins {\n    id(\"a\")\n}\n";
        assert_eq!(problems(Lang::Kotlin, "build.gradle.kts", text), []);
        assert!(!problems(Lang::Kotlin, "A.kt", text).is_empty());
    }

    #[test]
    fn other_languages_have_the_grammars_errors() {
        assert!(!problems(Lang::Go, "a.go", "package a\n\nfunc f() {\n\tx := (1 + \n}\n").is_empty());
    }
}
