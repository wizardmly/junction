//! Android Studio's on-the-fly checks of a layout file's attributes:
//! `AndroidUnknownAttributeInspection` (an `android:` attribute the SDK
//! doesn't define) and IntelliJ's `RequiredAttributesInspection` with
//! `layout_width` / `layout_height` required of a view, as
//! `AndroidDomExtender` marks them.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::diagnostics::{Origin, Pos, Problem, Severity};
use super::xml_value_completion::AttrInfo;

/// One finding: the byte range to underline, how bad, and what it says.
#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub range: Range<usize>,
    pub severity: Severity,
    pub message: String,
}

/// The layout's findings. `known` is the SDK's attributes (local names);
/// empty, no attribute is called unknown.
pub fn check(text: &str, known: &HashMap<String, AttrInfo>) -> Vec<Finding> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<!--(?s:.*?)-->|<!\[CDATA\[(?s:.*?)\]\]>|<[?!][^>]*>|<(/?)([\w:.-]+)((?:"[^"]*"|'[^']*'|[^>"'])*?)(/?)>"#).unwrap());
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([\w:.-]+)\s*=\s*(?:"[^"]*"|'[^']*')"#).unwrap());
    let mut out = Vec::new();
    let mut open: Vec<String> = Vec::new();
    for c in TAG.captures_iter(text) {
        let (Some(slash), Some(name), Some(attrs), Some(empty)) = (c.get(1), c.get(2), c.get(3), c.get(4)) else { continue };
        let tag = name.as_str();
        if !slash.as_str().is_empty() {
            if let Some(k) = open.iter().rposition(|n| n == tag) {
                open.truncate(k);
            }
            continue;
        }
        let present: Vec<(&str, Range<usize>)> = ATTR.captures_iter(attrs.as_str()).map(|a| (a.get(1).unwrap().as_str(), attrs.start() + a.get(1).unwrap().start()..attrs.start() + a.get(1).unwrap().end())).collect();
        if !known.is_empty() {
            for (attr, range) in &present {
                if let Some(local) = attr.strip_prefix("android:") {
                    if !known.contains_key(local) {
                        out.push(Finding { range: range.clone(), severity: Severity::Warning, message: format!("Unknown attribute {attr}") });
                    }
                }
            }
        }
        // A view: a class name (`TextView`, `com.example.Chart`), not
        // `include`, `merge`, `requestFocus` or data binding's tags.
        let view = tag.starts_with(|c: char| c.is_ascii_uppercase()) || tag.contains('.');
        let styled = present.iter().any(|(a, _)| *a == "style");
        let in_table = open.last().is_some_and(|p| matches!(p.rsplit('.').next(), Some("TableRow" | "TableLayout")));
        if view && !styled && !in_table {
            for required in ["android:layout_width", "android:layout_height"] {
                if !present.iter().any(|(a, _)| *a == required) {
                    out.push(Finding { range: name.range(), severity: Severity::Error, message: format!("Element {tag} doesn't have required attribute {required}") });
                }
            }
        }
        if empty.as_str().is_empty() {
            open.push(tag.to_owned());
        }
    }
    out
}

/// The findings as the editor's problems, in lines and character columns.
pub fn problems(text: &str, findings: Vec<Finding>) -> Vec<Problem> {
    let pos = |at: usize| {
        let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        Pos::new(text[..line_start].matches('\n').count() as u32, text[line_start..at].chars().count() as u32)
    };
    findings.into_iter().map(|f| Problem { start: pos(f.range.start), end: pos(f.range.end), severity: f.severity, message: f.message, origin: Origin::Inspection, fix: None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> HashMap<String, AttrInfo> {
        ["layout_width", "layout_height", "text", "orientation"].into_iter().map(|n| (n.to_owned(), AttrInfo::default())).collect()
    }

    fn messages(text: &str) -> Vec<String> {
        check(text, &known()).into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn reports_unknown_attributes() {
        let text = "<TextView android:layout_width=\"1dp\" android:layout_height=\"1dp\"\n    android:txet=\"a\" app:anything=\"b\" tools:text=\"c\" />";
        let found = check(text, &known());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].message, "Unknown attribute android:txet");
        assert_eq!(&text[found[0].range.clone()], "android:txet");
        assert_eq!(found[0].severity, Severity::Warning);
        // Without the SDK's attributes, nothing is unknown.
        assert!(check(text, &HashMap::new()).is_empty());
    }

    #[test]
    fn reports_a_views_missing_size() {
        let text = "<LinearLayout android:layout_width=\"match_parent\" android:layout_height=\"match_parent\">\n    <TextView android:layout_width=\"wrap_content\" />\n</LinearLayout>";
        let found = check(text, &known());
        assert_eq!(found.iter().map(|f| f.message.as_str()).collect::<Vec<_>>(), ["Element TextView doesn't have required attribute android:layout_height"]);
        assert_eq!(&text[found[0].range.clone()], "TextView");
        assert_eq!(found[0].severity, Severity::Error);
        // Not for a styled view, one in a table, or a non-view tag.
        assert!(messages("<Button style=\"@style/B\" />").is_empty());
        assert!(messages("<TableRow android:layout_width=\"1dp\" android:layout_height=\"1dp\"><TextView /></TableRow>").is_empty());
        assert!(messages("<merge><include layout=\"@layout/a\" /><requestFocus /></merge>").is_empty());
        // Comments and declarations are skipped; a qualified view counts.
        assert_eq!(messages("<?xml version=\"1.0\"?>\n<!-- <TextView /> -->\n<com.example.Chart android:layout_width=\"1dp\" />"), ["Element com.example.Chart doesn't have required attribute android:layout_height"]);
        // A sibling after a closed table is checked again.
        assert_eq!(messages("<A android:layout_width=\"1dp\" android:layout_height=\"1dp\"><TableRow android:layout_width=\"1dp\" android:layout_height=\"1dp\"></TableRow><B android:layout_width=\"1dp\" /></A>").len(), 1);
    }

    #[test]
    fn places_problems_by_line_and_character() {
        let text = "<a>\n  <é android:x=\"1\" />";
        let p = problems(text, vec![Finding { range: text.find("android:x").unwrap()..text.find("=").unwrap(), severity: Severity::Warning, message: String::new() }]);
        assert_eq!((p[0].start, p[0].end), (Pos::new(1, 5), Pos::new(1, 14)));
    }
}
