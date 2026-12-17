//! Android Studio's on-the-fly checks of a layout file's attributes:
//! `AndroidUnknownAttributeInspection` (an `android:` attribute the SDK
//! doesn't define) and IntelliJ's `RequiredAttributesInspection` with
//! `layout_width` / `layout_height` required of a view, as
//! `AndroidDomExtender` marks them; and Lint's `HardcodedText`, which
//! Android Studio runs as you type.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::diagnostics::{Origin, Pos, Problem, Severity};
use super::intentions::Intention;
use super::xml_value_completion::AttrInfo;

/// One finding: the byte range to underline, how bad, what it says, and
/// Alt+Enter's fix.
#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub range: Range<usize>,
    pub severity: Severity,
    pub message: String,
    pub fix: Option<QuickFix>,
}

/// A finding's quick fix: its edit, and what follows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickFix {
    pub edit: Intention,
    pub then: Then,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// The edit is the fix.
    Nothing,
    /// Value completion opens at the caret (Insert required attribute's
    /// template).
    Complete,
    /// Extract string resource: the Extract Resource dialog asks for the
    /// name; the edit's range is the value it replaces with `@string/…`.
    ExtractString,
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
        // Each attribute: its name, the name's range and the whole one's.
        let present: Vec<(&str, Range<usize>, Range<usize>)> = ATTR
            .captures_iter(attrs.as_str())
            .map(|a| {
                let (whole, name) = (a.get(0).unwrap(), a.get(1).unwrap());
                (name.as_str(), attrs.start() + name.start()..attrs.start() + name.end(), attrs.start() + whole.start()..attrs.start() + whole.end())
            })
            .collect();
        if !known.is_empty() {
            for (k, (attr, range, whole)) in present.iter().enumerate() {
                if let Some(local) = attr.strip_prefix("android:") {
                    if !known.contains_key(local) {
                        let next = present.get(k + 1).map(|(_, _, w)| w.start);
                        let fix = remove_attribute(text, attr, whole.clone(), next);
                        out.push(Finding { range: range.clone(), severity: Severity::Warning, message: format!("Unknown attribute {attr}"), fix: Some(fix) });
                    }
                }
            }
        }
        // Lint's HardcodedText: a literal where a string resource belongs.
        for (attr, _, whole) in &present {
            let Some(local) = attr.strip_prefix("android:") else { continue };
            if !matches!(local, "text" | "contentDescription" | "hint" | "label" | "prompt" | "title") {
                continue;
            }
            let quoted = &text[whole.clone()];
            let Some(open) = quoted.find(['"', '\'']) else { continue };
            let value = &quoted[open + 1..quoted.len() - 1];
            if value.is_empty() || value.starts_with(['@', '?']) {
                continue;
            }
            let start = whole.start + open + 1;
            let message = format!("Hardcoded string \"{value}\", should use @string resource");
            let range = start..start + value.len();
            let fix = QuickFix { edit: Intention { title: "Extract string resource".into(), range: range.clone(), replacement: String::new(), caret: start }, then: Then::ExtractString };
            out.push(Finding { range, severity: Severity::Warning, message, fix: Some(fix) });
        }
        // A view: a class name (`TextView`, `com.example.Chart`), not
        // `include`, `merge`, `requestFocus` or data binding's tags.
        let view = tag.starts_with(|c: char| c.is_ascii_uppercase()) || tag.contains('.');
        let styled = present.iter().any(|(a, _, _)| *a == "style");
        let in_table = open.last().is_some_and(|p| matches!(p.rsplit('.').next(), Some("TableRow" | "TableLayout")));
        if view && !styled && !in_table {
            for required in ["android:layout_width", "android:layout_height"] {
                if !present.iter().any(|(a, _, _)| *a == required) {
                    let after = present.last().map(|(_, _, w)| w.clone());
                    let fix = insert_attribute(text, required, name.end(), after);
                    out.push(Finding { range: name.range(), severity: Severity::Error, message: format!("Element {tag} doesn't have required attribute {required}"), fix: Some(fix) });
                }
            }
        }
        if empty.as_str().is_empty() {
            open.push(tag.to_owned());
        }
    }
    out
}

/// IntelliJ's `RemoveAttributeIntentionFix`: the attribute goes, with the
/// space before it (its whole line when it has one to itself); the caret
/// goes to the next attribute.
fn remove_attribute(text: &str, attr: &str, whole: Range<usize>, next: Option<usize>) -> QuickFix {
    let line_start = text[..whole.start].rfind('\n').map_or(0, |i| i + 1);
    let rest = &text[whole.end..];
    let line_end = whole.end + rest.find('\n').unwrap_or(rest.len());
    let alone = text[line_start..whole.start].trim().is_empty() && text[whole.end..line_end].trim().is_empty();
    let range = if alone && line_start > 0 {
        line_start - 1..line_end
    } else {
        whole.start - (text[..whole.start].len() - text[..whole.start].trim_end().len())..whole.end
    };
    let removed = range.len();
    let caret = next.map_or(range.start, |n| n - removed);
    QuickFix { edit: Intention { title: format!("Remove attribute {attr}"), range: range.clone(), replacement: String::new(), caret }, then: Then::Nothing }
}

/// IntelliJ's `InsertRequiredAttributeFix`: `name=""` after the last
/// attribute (on a line of its own, indented the same, when that one has
/// a line to itself), the caret between the quotes.
fn insert_attribute(text: &str, attr: &str, tag_end: usize, last: Option<Range<usize>>) -> QuickFix {
    let at = last.as_ref().map_or(tag_end, |w| w.end);
    let lead = match &last {
        Some(w) => {
            let line_start = text[..w.start].rfind('\n').map_or(0, |i| i + 1);
            let indent = &text[line_start..w.start];
            if line_start > 0 && indent.trim().is_empty() { format!("\n{indent}") } else { " ".to_owned() }
        }
        None => " ".to_owned(),
    };
    let replacement = format!("{lead}{attr}=\"\"");
    let caret = at + replacement.len() - 1;
    QuickFix { edit: Intention { title: format!("Insert required attribute {attr}"), range: at..at, replacement, caret }, then: Then::Complete }
}

/// An attribute value's text: XML's entities read.
pub fn attribute_text(raw: &str) -> String {
    raw.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The Extract Resource dialog's name for a string: its words in lower
/// case joined by `_` ("Sign in!" → `sign_in`), at most 30 characters
/// cut at a word.
pub fn resource_name(value: &str) -> String {
    let mut out = String::new();
    for word in value.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        let word = word.to_ascii_lowercase();
        if !out.is_empty() && out.len() + 1 + word.len() > 30 {
            break;
        }
        if !out.is_empty() {
            out.push('_');
        }
        out.push_str(&word[..word.len().min(30)]);
    }
    out
}

/// The fixes of the findings at `offset`: those whose range holds it
/// first, then the rest on its line.
pub fn fixes_at(text: &str, findings: Vec<Finding>, offset: usize) -> Vec<QuickFix> {
    let line = |at: usize| text[..at].matches('\n').count();
    let mut on_line: Vec<Finding> = findings.into_iter().filter(|f| line(f.range.start) == line(offset)).collect();
    on_line.sort_by_key(|f| !(f.range.start <= offset && offset <= f.range.end));
    on_line.into_iter().filter_map(|f| f.fix).collect()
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
    fn reports_hardcoded_text() {
        let sized = "android:layout_width=\"1dp\" android:layout_height=\"1dp\"";
        let text = format!("<Button {sized} android:text=\"Hello\" android:hint='Name'\n    android:contentDescription=\"@string/d\" android:title=\"?attr/t\" android:label=\"\" tools:text=\"Preview\" android:tag=\"x\" />");
        let found = check(&text, &HashMap::new());
        assert_eq!(found.iter().map(|f| f.message.as_str()).collect::<Vec<_>>(), ["Hardcoded string \"Hello\", should use @string resource", "Hardcoded string \"Name\", should use @string resource"]);
        assert_eq!((&text[found[0].range.clone()], &text[found[1].range.clone()]), ("Hello", "Name"));
        assert!(found.iter().all(|f| f.severity == Severity::Warning));
    }

    #[test]
    fn offers_to_extract_hardcoded_text() {
        let text = "<Button android:layout_width=\"1dp\" android:layout_height=\"1dp\" android:text=\"Tom &amp; Jerry\" />";
        let f = fix(text, "Tom");
        assert_eq!((f.edit.title.as_str(), f.then), ("Extract string resource", Then::ExtractString));
        assert_eq!(&text[f.edit.range.clone()], "Tom &amp; Jerry");
        assert_eq!(attribute_text(&text[f.edit.range.clone()]), "Tom & Jerry");
    }

    #[test]
    fn names_a_resource_after_its_text() {
        assert_eq!(resource_name("Sign in!"), "sign_in");
        assert_eq!(resource_name("Hello, World 2"), "hello_world_2");
        assert_eq!(resource_name("The quick brown fox jumps over the lazy dog"), "the_quick_brown_fox_jumps_over");
        assert_eq!(resource_name("你好"), "");
    }

    #[test]
    fn places_problems_by_line_and_character() {
        let text = "<a>\n  <é android:x=\"1\" />";
        let p = problems(text, vec![Finding { range: text.find("android:x").unwrap()..text.find("=").unwrap(), severity: Severity::Warning, message: String::new(), fix: None }]);
        assert_eq!((p[0].start, p[0].end), (Pos::new(1, 5), Pos::new(1, 14)));
    }

    fn apply(text: &str, fix: &QuickFix) -> String {
        let mut out = text.to_owned();
        out.replace_range(fix.edit.range.clone(), &fix.edit.replacement);
        out.insert(fix.edit.caret, '|');
        out
    }

    fn fix(text: &str, at: &str) -> QuickFix {
        let offset = text.find(at).unwrap();
        fixes_at(text, check(text, &known()), offset).into_iter().next().unwrap()
    }

    #[test]
    fn removes_an_unknown_attribute() {
        let sized = "android:layout_width=\"1dp\" android:layout_height=\"1dp\"";
        // On its own line: the line goes, the caret to the next attribute.
        let text = format!("<TextView {sized}\n    android:txet=\"a\"\n    android:text=\"b\" />");
        let f = fix(&text, "txet");
        assert_eq!(f.edit.title, "Remove attribute android:txet");
        assert_eq!(f.then, Then::Nothing);
        assert_eq!(apply(&text, &f), format!("<TextView {sized}\n    |android:text=\"b\" />"));
        // Among others on a line: it and the space before it.
        let text = format!("<TextView {sized} android:txet = 'a' />");
        assert_eq!(apply(&text, &fix(&text, "txet")), format!("<TextView {sized}| />"));
    }

    #[test]
    fn inserts_a_required_attribute() {
        // After the last attribute, on a line like it.
        let text = "<Button\n    android:layout_width=\"wrap_content\"\n    />";
        let f = fix(text, "Button");
        assert_eq!(f.edit.title, "Insert required attribute android:layout_height");
        assert_eq!(f.then, Then::Complete);
        assert_eq!(apply(text, &f), "<Button\n    android:layout_width=\"wrap_content\"\n    android:layout_height=\"|\"\n    />");
        // On the same line, or after the name when there are none.
        let text = "<Button android:layout_width=\"1dp\"/>";
        assert_eq!(apply(text, &fix(text, "Button")), "<Button android:layout_width=\"1dp\" android:layout_height=\"|\"/>");
        let text = "<Button>";
        let fixes = fixes_at(text, check(text, &known()), 3);
        assert_eq!(fixes.iter().map(|f| f.edit.title.as_str()).collect::<Vec<_>>(), ["Insert required attribute android:layout_width", "Insert required attribute android:layout_height"]);
        assert_eq!(apply(text, &fixes[0]), "<Button android:layout_width=\"|\">");
    }
}
