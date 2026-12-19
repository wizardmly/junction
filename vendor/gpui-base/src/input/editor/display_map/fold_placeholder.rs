//! Junction: how a collapsed fold reads, the way IntelliJ draws it.
//!
//! IntelliJ collapses a fold into a placeholder on its first line, and the
//! last line goes too: `import ...`, `fun f() {...}`, `/** Docs ...*/`. The
//! placeholder is worked out from the text, so it follows edits without being
//! stored. A fold that is none of these keeps its first and last line, as
//! before.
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
    /// A Kotlin function's expression body, `{...}` with a space before it
    /// when it would touch the text before.
    ExpressionBody { space: bool },
    /// A Kotlin raw string or a Java text block, `"""`.
    RawString,
    /// An XML element, `<tag...>`, or comment, `<!--...-->`.
    Xml,
    /// A custom region (`//region Name` … `//endregion`), shown as its name.
    Custom,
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
            PlaceholderKind::ExpressionBody { space } => if space { " {...}" } else { "{...}" }.into(),
            PlaceholderKind::RawString => raw_string_label(text, fold, kotlin),
            PlaceholderKind::Xml => "...".into(),
            PlaceholderKind::Custom => super::custom_folding::region_placeholder(
                &text.slice_line(fold.start_line).to_string(),
                &text.slice_line(fold.end_line).to_string(),
            )
            .unwrap_or_else(|| "...".into()),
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

/// Kotlin's `"""first line ..."""` (`getTrimmedFirstLineOfString`, with a
/// space after the words), Java's `"""first line...`
/// (`JavaFrontendFoldings.visitLiteralExpression`).
fn raw_string_label(text: &Rope, fold: &FoldRange, kotlin: bool) -> String {
    let lines: Vec<String> = (fold.start_line..=fold.end_line.min(text.lines_len().saturating_sub(1)))
        .map(|l| text.slice_line(l).to_string())
        .collect();
    // From the opening quotes on.
    let opening = lines.first().and_then(|l| l.find("\"\"\"").map(|i| l[i..].to_owned())).unwrap_or_default();
    let words = std::iter::once(opening)
        .chain(lines.into_iter().skip(1))
        .map(|l| l.replace("\"\"\"", "").trim().to_owned())
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    if kotlin {
        let space = if words.is_empty() || words.ends_with(' ') { "" } else { " " };
        format!("\"\"\"{words}{space}...\"\"\"")
    } else {
        format!("\"\"\"{words}...")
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

    // `CustomFoldingBuilder`: the whole region, opening comment to closing
    // one, collapses into the region's name.
    if super::custom_folding::region_placeholder(&first, &last).is_some() {
        return Some(FoldPlaceholder { start: indent, end: last.trim_end().len(), kind: PlaceholderKind::Custom });
    }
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
    if head.starts_with('<') {
        return xml(&first, &last, indent);
    }
    if let Some(at) = first.find("\"\"\"")
        && first[at + 3..].matches("\"\"\"").count() % 2 == 0
        && let Some(close) = last.find("\"\"\"")
    {
        return Some(FoldPlaceholder { start: at, end: close + 3, kind: PlaceholderKind::RawString });
    }
    if let Some((at, open)) = last_open(&first)
        && let Some(close) = closer(open)
        && last.trim_start().starts_with(close)
    {
        return Some(FoldPlaceholder {
            start: at,
            end: last_indent + close.len_utf8(),
            kind: PlaceholderKind::Brackets(open),
        });
    }
    expression_body(text, fold)
}

/// An XML element or comment, the way `XmlCodeFoldingBuilder.getRangeToFold`
/// cuts it: a comment between `<!--` and `-->` (`<!--...-->`); an element from after its
/// name, or after the last attribute on its first line, to the `>` that ends
/// it, which stays in view (`<application...>`, `<activity.../>` reads
/// `<activity...>`). `None` for a line that starts anything else.
fn xml(first: &str, last: &str, indent: usize) -> Option<FoldPlaceholder> {
    // A comment that starts the fold, or opens on its first line after
    // something else (`<?xml version="1.0"?><!--`).
    if let Some(at) = first.rfind("<!--")
        && !first[at..].contains("-->")
        && let Some(end) = last.find("-->")
    {
        return Some(FoldPlaceholder { start: at + 4, end, kind: PlaceholderKind::Xml });
    }
    let head = &first[indent..];
    let name_len = head[1..]
        .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')))
        .unwrap_or(head.len() - 1);
    if name_len == 0 || !head[1..].starts_with(|c: char| c.is_alphabetic() || c == '_') {
        return None;
    }
    let name = &head[1..1 + name_len];
    let start = indent + 1 + name_len + attributes_len(&head[1 + name_len..]);
    let end = match last.find(&format!("</{name}")) {
        Some(at) => at + last[at..].find('>')?,
        None => outside_quotes(last).find(|&(i, c)| c == '/' && last[i + 1..].starts_with('>'))?.0 + 1,
    };
    Some(FoldPlaceholder { start, end, kind: PlaceholderKind::Xml })
}

/// How far `attrs="…" more='…'` run at the start of `rest` up to the end of
/// the last whole attribute (none when it isn't one).
fn attributes_len(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let (mut at, mut end) = (0, 0);
    loop {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let name = at;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() && !matches!(bytes[at], b'=' | b'>' | b'/' | b'"' | b'\'') {
            at += 1;
        }
        if at == name {
            return end;
        }
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if bytes.get(at) != Some(&b'=') {
            return end;
        }
        at += 1;
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let Some(&quote) = bytes.get(at).filter(|q| matches!(q, b'"' | b'\'')) else {
            return end;
        };
        let Some(close) = rest[at + 1..].find(quote as char) else {
            return end;
        };
        at += close + 2;
        end = at;
    }
}

/// The characters of an XML line that are not inside an attribute's quotes.
fn outside_quotes(line: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quote = None;
    line.char_indices().filter(move |&(_, c)| match quote {
        Some(q) if c == q => {
            quote = None;
            false
        }
        Some(_) => false,
        None if c == '"' || c == '\'' => {
            quote = Some(c);
            false
        }
        None => true,
    })
}

/// The last bracket the line opens and leaves open (outside strings and a
/// `//` comment): the `{` of `items.forEach { (a, b) ->` as well as of
/// `fun f() {`.
fn last_open(line: &str) -> Option<(usize, char)> {
    let mut open = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' | '\'' => {
                while let Some((_, d)) = chars.next() {
                    if d == '\\' {
                        chars.next();
                    } else if d == c {
                        break;
                    }
                }
            }
            '/' if chars.peek().is_some_and(|(_, d)| *d == '/') => break,
            '(' | '[' | '{' => open.push((i, c)),
            ')' | ']' | '}' => {
                open.pop();
            }
            _ => {}
        }
    }
    open.pop()
}

/// A Kotlin `fun` with an expression body (`= …` rather than `{ }`) folds the
/// way `KotlinFoldingBuilder.getRangeToFold` does: when the body starts on a
/// later line than `fun`, from the last line break before the body (the
/// parameter list's `(` when the parameters span lines), else from the body;
/// to the end of the body, `{...}` in its place. `None` when the fold does
/// not start such a function or the fold would start on another line.
fn expression_body(text: &Rope, fold: &FoldRange) -> Option<FoldPlaceholder> {
    let lines: Vec<String> = (fold.start_line..=fold.end_line).map(|l| text.slice_line(l).to_string()).collect();
    let first = &lines[0];
    // The parameters ended on an earlier line and the body starts on the
    // next one: the fold starts at the line break after `=`.
    if first.trim_end().ends_with('=') && first.trim_start().starts_with(')') {
        let start = first.trim_end().len();
        return Some(FoldPlaceholder {
            start,
            end: lines.last()?.trim_end().len(),
            kind: PlaceholderKind::ExpressionBody { space: true },
        });
    }
    let fun = first
        .match_indices("fun")
        .map(|(i, _)| i)
        .find(|&i| {
            let before = first[..i].chars().next_back();
            let after = first[i + 3..].chars().next();
            before.is_none_or(char::is_whitespace) && after.is_some_and(|c| c.is_whitespace() || c == '<')
        })?;
    // The signature up to the first `=` or `{` outside brackets and strings;
    // the parameter list is the first `(` there.
    let mut depth = 0usize;
    let mut params: Option<((usize, usize), Option<usize>)> = None;
    let mut equals = None;
    'scan: for (row, line) in lines.iter().enumerate() {
        let from = if row == 0 { fun + 3 } else { 0 };
        let mut chars = line.char_indices().skip_while(|(i, _)| *i < from).peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' | '\'' => {
                    while let Some((_, d)) = chars.next() {
                        if d == '\\' {
                            chars.next();
                        } else if d == c {
                            break;
                        }
                    }
                }
                '/' if chars.peek().is_some_and(|(_, d)| *d == '/') => break,
                '(' | '[' => {
                    if c == '(' && depth == 0 && params.is_none() {
                        params = Some(((row, i), None));
                    }
                    depth += 1;
                }
                ')' | ']' => {
                    depth = depth.saturating_sub(1);
                    if let Some((_, close @ None)) = params.as_mut()
                        && depth == 0
                    {
                        *close = Some(row);
                    }
                }
                '{' if depth == 0 => return None,
                '=' if depth == 0 => {
                    equals = Some((row, i));
                    break 'scan;
                }
                _ => {}
            }
        }
    }
    let (eq_row, eq_col) = equals?;
    // Where the body starts: the first non-blank after `=`.
    let (body_row, body_col) = std::iter::once((eq_row, eq_col + 1))
        .chain((eq_row + 1..lines.len()).map(|row| (row, 0)))
        .find_map(|(row, from)| lines[row][from..].find(|c: char| !c.is_whitespace()).map(|i| (row, from + i)))?;
    let space_before = |col: usize| first[..col].chars().next_back().is_some_and(|c| !c.is_whitespace());
    let start = if body_row == 0 {
        body_col
    } else if body_row > eq_row {
        // The line break after `=`.
        if eq_row != 0 {
            return None;
        }
        eq_col + 1
    } else if lines[eq_row][..eq_col].trim().is_empty() {
        // `=` starts its line: the line break before it.
        if eq_row != 1 {
            return None;
        }
        first.trim_end().len()
    } else {
        // The parameter list, when it spans lines.
        match params {
            Some(((0, open), Some(close))) if close > 0 => open,
            _ => return None,
        }
    };
    let last = lines.last()?;
    Some(FoldPlaceholder {
        start,
        end: last.trim_end().len(),
        kind: PlaceholderKind::ExpressionBody { space: space_before(start) },
    })
}

/// IntelliJ folds a declaration's `{ }` body rather than the declaration:
/// `@Annotated class X(...) {` folds to `{...}` on the brace's line, with the
/// annotation and header in view. A syntax tree has a fold for both, ending on
/// the same line; this drops the outer one when the inner one is a brace body
/// and the outer one would not collapse into a placeholder itself. Also drops
/// a two-line fold with no placeholder: it would keep both its lines.
pub(crate) fn prefer_brace_bodies(text: &Rope, mut candidates: Vec<FoldRange>) -> Vec<FoldRange> {
    // A two-line fold that keeps both its lines hides nothing.
    candidates.retain(|fold| fold.end_line > fold.start_line + 1 || fold_placeholder(text, fold).is_some());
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

        // A lambda's parameters stay in view, as IntelliJ folds from `{`.
        let text = "    items.forEach { (a, b) -> // pairs\n        a()\n        b()\n    }\n";
        let (p, label, _) = placeholder(text, 0, 3).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (18, 5, "{...}"));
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
    fn expression_bodies_fold_from_the_line_break_before_them() {
        // The parameters span lines: from their `(` (nowinandroid's
        // OfflineFirstNewsRepository.getNewsResources).
        let text = "    override fun getNewsResources(\n        query: Query = Query(a = 1),\n    ): Flow<List<R>> = dao.get(\n        a,\n    )\n        .map { it }\n";
        let (p, label, _) = placeholder(text, 0, 5).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (33, 19, " {...}"));
        // The body on the next line: from the line break after `=`.
        let text = "fun f(): Int =\n    listOf(1)\n        .sum()\n";
        let (p, label, _) = placeholder(text, 0, 2).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (14, 14, " {...}"));
        // The body on `fun`'s line: from the body.
        let text = "fun f() = listOf(1)\n    .map { it }\n    .sum()\n";
        let (p, label, _) = placeholder(text, 0, 2).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (10, 10, "{...}"));
        // The fold starts after the parameters, at `=` (the body on the next line).
        let text = "    ): Flow<R> =\n        a()\n            .b()\n";
        let (p, label, _) = placeholder(text, 0, 2).unwrap();
        assert_eq!((p.start, p.end, label.as_str()), (16, 16, " {...}"));
        // A block body is not one.
        assert!(placeholder("fun f(a: Int = 1)\n{\n    a()\n    b() }\n", 0, 3).is_none());
    }

    #[test]
    fn raw_strings_show_their_first_line() {
        let text = "    val s = \"\"\"\n        |Hello\n        |world\n    \"\"\".trimMargin()\n";
        let (p, kotlin, java) = placeholder(text, 0, 3).unwrap();
        assert_eq!((p.start, p.end, p.kind), (12, 7, PlaceholderKind::RawString));
        assert_eq!((kotlin.as_str(), java.as_str()), ("\"\"\"|Hello ...\"\"\"", "\"\"\"|Hello..."));
    }

    #[test]
    fn xml_folds_after_the_name_or_the_first_lines_attributes() {
        let shown = |text: &str, end: usize| {
            let (p, label, _) = placeholder(text, 0, end).expect("folds");
            assert_eq!(p.kind, PlaceholderKind::Xml);
            let lines: Vec<&str> = text.lines().collect();
            format!("{}{label}{}", &lines[0][..p.start], &lines[end][p.end..])
        };
        let application = "<application\n    android:name=\".A\"\n    android:icon=\"x\">\n    <activity/>\n</application>\n";
        assert_eq!(shown(application, 4), "<application...>");
        assert_eq!(shown("<manifest xmlns:android=\"http://a\"\n    package=\"b\">\n</manifest>\n", 2), "<manifest xmlns:android=\"http://a\"...>");
        assert_eq!(shown("    <activity\n        android:name=\".Main\"\n        android:exported=\"true\" />\n", 2), "    <activity...>");
        assert_eq!(shown("<intent-filter>\n    <action/>\n</intent-filter> <!-- x -->\n", 2), "<intent-filter...> <!-- x -->");
        assert_eq!(shown("<item name=\"a>b\"\n    x=\"1/>\">v</item>\n", 1), "<item name=\"a>b\"...>");
        assert_eq!(shown("    <!--\n    License\n    -->\n", 2), "    <!--...-->");
        assert_eq!(shown("<?xml version=\"1.0\"?><!--\n    License\n-->\n", 2), "<?xml version=\"1.0\"?><!--...-->");
        assert!(placeholder("<?xml version=\"1.0\"?>\n<a>\n</a>\n", 0, 2).is_none());
    }

    #[test]
    fn two_line_folds_stay_only_with_a_placeholder() {
        let text = Rope::from("fun f() {\n}\nimport a\nimport b\nval x = listOf(1,\n    2)\n");
        let folds = vec![FoldRange::new(0, 1), FoldRange::new(2, 3), FoldRange::new(4, 5)];
        assert_eq!(prefer_brace_bodies(&text, folds), vec![FoldRange::new(0, 1), FoldRange::new(2, 3)]);
        let (_, label, _) = placeholder("fun f() {\n}\n", 0, 1).unwrap();
        assert_eq!(label, "{...}");
    }

    #[test]
    fn other_folds_keep_both_lines() {
        assert!(placeholder("fun f() {\n    a()\n    b()\n    c() }\n", 0, 3).is_none());
    }
}
