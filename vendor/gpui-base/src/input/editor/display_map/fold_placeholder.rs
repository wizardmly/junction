//! Junction: how a collapsed fold reads, the way IntelliJ draws it.
//!
//! IntelliJ collapses a fold into a placeholder on its first line, and the
//! last line goes too: `import ...`, `fun f() {...}`, `/** Docs ...*/`. The
//! placeholder is worked out from the text, so it follows edits without being
//! stored. A fold that is none of these (an XML element, say) keeps its first
//! and last line, as before.
use ropey::Rope;

use super::folding::FoldRange;
use crate::input::RopeExt as _;

/// What the placeholder stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceholderKind {
    /// A run of imports, shown as `import ...`.
    Imports,
    /// A `/* */` block comment.
    Comment,
    /// A `/** */` documentation comment.
    Doc,
    /// A bracketed body: `{...}`, `(...)` or `[...]`.
    Brackets(char),
}

/// A collapsed fold: the start line up to `start`, the placeholder, then the
/// end line from `end` on. Both are byte columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FoldPlaceholder {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) kind: PlaceholderKind,
}

impl FoldPlaceholder {
    /// The placeholder text, as in IntelliJ's folding builders: `...` for
    /// imports (`JavaFoldingUtil.addFoldsForImports`), `/*...*/` for a Java
    /// block comment (`CommentFoldingUtil`), Kotlin's `/ first line .../` and
    /// `/** first line ...*/` (`KotlinFoldingBuilder.getLanguagePlaceholderText`).
    pub(crate) fn label(&self, text: &Rope, fold: &FoldRange, kotlin: bool) -> String {
        match self.kind {
            PlaceholderKind::Imports => "...".into(),
            PlaceholderKind::Comment if kotlin => format!("/{}.../", first_comment_line(text, fold)),
            PlaceholderKind::Comment => "/*...*/".into(),
            PlaceholderKind::Doc => format!("/**{}...*/", first_comment_line(text, fold)),
            PlaceholderKind::Brackets(open) => format!("{open}...{}", closer(open).unwrap_or(open)),
        }
    }
}

fn closer(open: char) -> Option<char> {
    match open {
        '{' => Some('}'),
        '(' => Some(')'),
        '[' => Some(']'),
        _ => None,
    }
}

/// The first comment line with words in it, padded with a space on each side
/// (`getFirstLineOfComment`), or nothing.
fn first_comment_line(text: &Rope, fold: &FoldRange) -> String {
    for line in fold.start_line..=fold.end_line.min(text.lines_len().saturating_sub(1)) {
        let line = text.slice_line(line).to_string();
        let words = line
            .trim()
            .trim_start_matches("/**")
            .trim_start_matches("/*")
            .trim_start_matches("*/")
            .trim_start_matches('*')
            .trim()
            .trim_end_matches("*/")
            .trim();
        if !words.is_empty() {
            return format!(" {words} ");
        }
    }
    String::new()
}

/// How `fold` collapses, or `None` when it keeps its first and last line.
pub(crate) fn fold_placeholder(text: &Rope, fold: &FoldRange) -> Option<FoldPlaceholder> {
    if fold.end_line <= fold.start_line || fold.end_line >= text.lines_len() {
        return None;
    }
    let first = text.slice_line(fold.start_line).to_string();
    let last = text.slice_line(fold.end_line).to_string();
    let indent = first.len() - first.trim_start().len();
    let head = first.trim_start();
    let last_indent = last.len() - last.trim_start().len();

    if head.starts_with("import ") && last.trim_start().starts_with("import ") {
        return Some(FoldPlaceholder {
            start: indent + "import ".len(),
            end: last.trim_end().len(),
            kind: PlaceholderKind::Imports,
        });
    }
    if head.starts_with("/*") {
        let end = last.find("*/")? + 2;
        let doc = head.starts_with("/**") && !head.starts_with("/**/");
        return Some(FoldPlaceholder {
            start: indent,
            end,
            kind: if doc { PlaceholderKind::Doc } else { PlaceholderKind::Comment },
        });
    }
    let open = first.trim_end().chars().last()?;
    let close = closer(open)?;
    if last.trim_start().starts_with(close) {
        return Some(FoldPlaceholder {
            start: first.trim_end().len() - open.len_utf8(),
            end: last_indent + close.len_utf8(),
            kind: PlaceholderKind::Brackets(open),
        });
    }
    None
}

/// IntelliJ folds a declaration's `{ }` body rather than the declaration:
/// `@Annotated class X(...) {` folds to `{...}` on the brace's line, with the
/// annotation and header in view. A syntax tree has a fold for both, ending on
/// the same line; this drops the outer one when the inner one is a brace body
/// and the outer one would not collapse into a placeholder itself.
pub(crate) fn prefer_brace_bodies(text: &Rope, mut candidates: Vec<FoldRange>) -> Vec<FoldRange> {
    let mut bodies: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for fold in &candidates {
        if matches!(fold_placeholder(text, fold), Some(p) if p.kind == PlaceholderKind::Brackets('{')) {
            let start = bodies.entry(fold.end_line).or_insert(fold.start_line);
            *start = (*start).max(fold.start_line);
        }
    }
    if bodies.is_empty() {
        return candidates;
    }
    candidates.retain(|fold| {
        bodies.get(&fold.end_line).is_none_or(|&body| body <= fold.start_line)
            || fold_placeholder(text, fold).is_some()
    });
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholder(text: &str, start: usize, end: usize) -> Option<(FoldPlaceholder, String, String)> {
        let rope = Rope::from(text);
        let fold = FoldRange::new(start, end);
        fold_placeholder(&rope, &fold).map(|p| (p, p.label(&rope, &fold, true), p.label(&rope, &fold, false)))
    }

    #[test]
    fn imports_fold_after_the_first_keyword() {
        let text = "package a\n\nimport a.B\nimport a.C\nimport a.D\n\nclass X\n";
        let (p, kotlin, java) = placeholder(text, 2, 4).unwrap();
        assert_eq!((p.start, p.end, p.kind), (7, 10, PlaceholderKind::Imports));
        assert_eq!((kotlin.as_str(), java.as_str()), ("...", "..."));
    }

    #[test]
    fn comments_take_their_first_line_of_words() {
        let text = "/*\n * Copyright 2023 The Android Open Source Project\n *\n * Licensed\n */\npackage a\n";
        let (p, kotlin, java) = placeholder(text, 0, 4).unwrap();
        assert_eq!((p.start, p.end, p.kind), (0, 3, PlaceholderKind::Comment));
        assert_eq!(kotlin, "/ Copyright 2023 The Android Open Source Project .../");
        assert_eq!(java, "/*...*/");

        let text = "    /**\n     * Returns the thing.\n     */\n    fun f() = 1\n";
        let (p, kotlin, _) = placeholder(text, 0, 2).unwrap();
        assert_eq!((p.start, p.end, p.kind), (4, 7, PlaceholderKind::Doc));
        assert_eq!(kotlin, "/** Returns the thing. ...*/");
    }

    #[test]
    fn brackets_keep_what_follows_the_closer() {
        let text = "fun f() {\n    a()\n    b()\n}\n";
        let (p, label, _) = placeholder(text, 0, 3).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (8, 1, "{...}"));

        let text = "    setContent(\n        a,\n        b,\n    ).also {\n";
        let (p, label, _) = placeholder(text, 0, 3).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (14, 5, "(...)"));
    }

    #[test]
    fn a_declaration_folds_at_its_body() {
        let text = "@Hilt(a = 1)\nclass X(\n    a: Int,\n) : Y() {\n    val b = 1\n    val c = 2\n}\n";
        let rope = Rope::from(text);
        let kept = prefer_brace_bodies(&rope, vec![FoldRange::new(0, 6), FoldRange::new(1, 3), FoldRange::new(3, 6)]);
        assert_eq!(kept, vec![FoldRange::new(1, 3), FoldRange::new(3, 6)]);
        // A body that is the declaration's own line keeps it (same start line).
        let rope = Rope::from("fun f() {\n    a()\n    b()\n}\n");
        assert_eq!(prefer_brace_bodies(&rope, vec![FoldRange::new(0, 3)]), vec![FoldRange::new(0, 3)]);
    }

    #[test]
    fn other_folds_keep_both_lines() {
        assert!(placeholder("<LinearLayout\n    a=\"b\">\n    <View/>\n</LinearLayout>\n", 0, 3).is_none());
        assert!(placeholder("fun f() {\n    a()\n    b()\n    c() }\n", 0, 3).is_none());
    }
}
