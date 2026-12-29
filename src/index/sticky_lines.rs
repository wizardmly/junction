//! Sticky Lines, as IntelliJ's `StickyLinesCollector` with the languages'
//! `BreadcrumbsProvider.acceptStickyElement`: the scopes whose first line
//! stays pinned at the top of the editor while their body is scrolled
//! through. Java's are its members and lambdas
//! (`JavaBreadcrumbsInfoProvider`), Kotlin's its declarations, lambdas,
//! anonymous objects / functions and property accessors
//! (`KotlinBreadcrumbsInfoProvider`'s sticky handlers); other languages
//! take their Structure elements.

use super::lang::Lang;
use super::symbols;

/// A scope: the line shown (the name's, for a declaration) and the last
/// line of the element, 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub line: u32,
    pub end: u32,
}

/// IntelliJ's `VisualStickyLines.scopeMinSize`: shorter scopes don't stick.
pub const MIN_SCOPE_LINES: u32 = 5;

/// The file's scopes, sorted by line, at most one per line (the outer
/// one), each at least [`MIN_SCOPE_LINES`] long.
pub fn scopes(lang: Lang, text: &str) -> Vec<Scope> {
    let mut out: Vec<Scope> = symbols::extract_shared(lang, text).iter().map(|s| Scope { line: s.line, end: s.end_line }).collect();
    let extra: &[&str] = match lang {
        Lang::Java => &["lambda_expression", "object_creation_expression"],
        Lang::Kotlin => &["lambda_literal", "anonymous_function", "object_literal", "getter", "setter"],
        _ => &[],
    };
    if !extra.is_empty() {
        if let Some(tree) = symbols::parse(lang, text) {
            let mut cursor = tree.walk();
            let mut stack = vec![tree.root_node()];
            while let Some(node) = stack.pop() {
                let kind = node.kind();
                // A Java `new T() { … }` is an anonymous class; a plain `new` isn't.
                let anonymous = kind != "object_creation_expression" || node.child_by_field_name("body").is_some() || has_child(&node, "class_body");
                if extra.contains(&kind) && anonymous {
                    out.push(Scope { line: node.start_position().row as u32, end: node.end_position().row as u32 });
                }
                stack.extend(node.children(&mut cursor));
            }
        }
    }
    out.retain(|s| s.end + 1 >= s.line + MIN_SCOPE_LINES);
    // The outer scope of those starting on one line (`fun f() = run {`).
    out.sort_by(|a, b| a.line.cmp(&b.line).then(b.end.cmp(&a.end)));
    out.dedup_by_key(|s| s.line);
    out
}

fn has_child(node: &tree_sitter::Node, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|c| c.kind() == kind)
}

/// A pinned line: which file line, and its top relative to the top of the
/// viewport in rows (`< index` while it is pushed out by its scope's end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinned {
    pub line: u32,
    pub y: f32,
}

/// The lines pinned over a viewport whose top is at row `top` (fractional
/// when scrolled part way through a row), as IntelliJ's
/// `VisualStickyLines.setYLocation`: a scope sticks once its line has gone
/// above the bottom of its slot and while its last line hasn't, and is
/// pushed up as its last line arrives. `row` maps a file line to its
/// display row (folds). At most `limit` lines and under half of the
/// `rows` the viewport holds.
pub fn pinned(scopes: &[Scope], top: f32, rows: f32, limit: usize, row: impl Fn(u32) -> u32) -> Vec<Pinned> {
    let mut out = Vec::new();
    let mut height = 0f32;
    let too_big = |height: f32| height + 2. > rows / 2.;
    if too_big(height) {
        return out;
    }
    let mut seen_rows = Vec::new();
    for scope in scopes {
        let start = row(scope.line) as f32;
        let end = row(scope.end) as f32;
        if seen_rows.contains(&start) || end - start + 1. < MIN_SCOPE_LINES as f32 {
            continue;
        }
        seen_rows.push(start);
        // The bottom of the next slot, in rows from the top of the text.
        let slot = top + height + 1.;
        if start + 1. < slot && slot <= end + 1. {
            let overlap = if slot <= end { 0. } else { slot - end };
            let y = height - overlap;
            height += 1. - overlap;
            if overlap < 1. {
                out.push(Pinned { line: scope.line, y });
            }
            if overlap > 0. || out.len() >= limit || too_big(height) {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kotlin_scopes_include_lambdas_and_skip_short_ones() {
        let text = "class Screen {\n    fun Content() {\n        Column {\n            Text(\"a\")\n            Text(\"b\")\n            Text(\"c\")\n        }\n        val x = 1\n    }\n\n    fun short() {\n    }\n}\n";
        let found = scopes(Lang::Kotlin, text);
        assert_eq!(found, vec![Scope { line: 0, end: 12 }, Scope { line: 1, end: 8 }, Scope { line: 2, end: 6 }]);
    }

    #[test]
    fn java_scopes_include_lambdas_and_anonymous_classes() {
        let text = "class A {\n    void run() {\n        list.forEach(x -> {\n            a();\n            b();\n            c();\n        });\n        new Thread() {\n            public void run() {\n            }\n\n        };\n    }\n}\n";
        let lines: Vec<u32> = scopes(Lang::Java, text).iter().map(|s| s.line).collect();
        assert_eq!(lines, vec![0, 1, 2, 7]);
    }

    #[test]
    fn pins_scopes_scrolled_past_and_pushes_out_at_their_end() {
        let scopes = [Scope { line: 0, end: 100 }, Scope { line: 10, end: 30 }];
        let same = |l: u32| l;
        // Nothing scrolled yet: row 0 is the class line itself.
        assert_eq!(pinned(&scopes, 0., 40., 5, same), vec![]);
        assert_eq!(pinned(&scopes, 1., 40., 5, same), vec![Pinned { line: 0, y: 0. }]);
        // The method's line has gone under the class's sticky line.
        assert_eq!(pinned(&scopes, 10., 40., 5, same), vec![Pinned { line: 0, y: 0. }, Pinned { line: 10, y: 1. }]);
        // Its last line (30) reaches the second slot and pushes it up.
        assert_eq!(pinned(&scopes, 28.5, 40., 5, same), vec![Pinned { line: 0, y: 0. }, Pinned { line: 10, y: 0.5 }]);
        assert_eq!(pinned(&scopes, 29.5, 40., 5, same), vec![Pinned { line: 0, y: 0. }]);
        // The limit, and a viewport too small for more.
        assert_eq!(pinned(&scopes, 10., 40., 1, same).len(), 1);
        assert_eq!(pinned(&scopes, 10., 5., 5, same).len(), 1);
        assert_eq!(pinned(&scopes, 10., 3., 5, same), vec![]);
    }
}
