//! Android Studio's on-the-fly checks of a layout file's attributes:
//! `AndroidUnknownAttributeInspection` (an `android:` attribute the SDK
//! doesn't define) and IntelliJ's `RequiredAttributesInspection` with
//! `layout_width` / `layout_height` required of a view, as
//! `AndroidDomExtender` marks them; and the Lint checks Android Studio
//! runs as you type: `HardcodedText`, `ContentDescription`, `SpUsage`,
//! `SmallSp` and `PxUsage`, each quiet under a `tools:ignore` naming it.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::diagnostics::{Origin, Pos, Problem, Severity};
use super::intentions::Intention;
use super::xml_value_completion::AttrInfo;

/// One finding: the byte range to underline, how bad, what it says, and
/// Alt+Enter's fixes.
#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub range: Range<usize>,
    pub severity: Severity,
    pub message: String,
    /// Alt+Enter's fixes, in Android Studio's order.
    pub fixes: Vec<QuickFix>,
    /// The Lint issue it reports (`HardcodedText`), which a
    /// `tools:ignore` can suppress; None for the XML checks.
    pub lint: Option<&'static str>,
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

/// A tag (its `/`, name, attributes and `/` of an empty one), skipping
/// comments, CDATA, declarations and processing instructions.
pub(crate) static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<!--(?s:.*?)-->|<!\[CDATA\[(?s:.*?)\]\]>|<[?!][^>]*>|<(/?)([\w:.-]+)((?:"[^"]*"|'[^']*'|[^>"'])*?)(/?)>"#).unwrap());
static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([\w:.-]+)\s*=\s*(?:"[^"]*"|'[^']*')"#).unwrap());

/// The layout's findings. `known` is the SDK's attributes (local names);
/// empty, no attribute is called unknown.
pub fn check(text: &str, known: &HashMap<String, AttrInfo>) -> Vec<Finding> {
    let mut out = Vec::new();
    // The open elements: each tag and the Lint issues its `tools:ignore`
    // names.
    let mut open: Vec<(String, Vec<String>)> = Vec::new();
    for c in TAG.captures_iter(text) {
        let (Some(slash), Some(name), Some(attrs), Some(empty)) = (c.get(1), c.get(2), c.get(3), c.get(4)) else { continue };
        let tag = name.as_str();
        if !slash.as_str().is_empty() {
            if let Some(k) = open.iter().rposition(|(n, _)| n == tag) {
                open.truncate(k);
            }
            continue;
        }
        let present = attributes(attrs);
        if !known.is_empty() {
            for (k, (attr, range, whole)) in present.iter().enumerate() {
                if let Some(local) = attr.strip_prefix("android:") {
                    if !known.contains_key(local) {
                        let next = present.get(k + 1).map(|(_, _, w)| w.start);
                        let fix = remove_attribute(text, attr, whole.clone(), next);
                        out.push(Finding { range: range.clone(), severity: Severity::Warning, message: format!("Unknown attribute {attr}"), fixes: vec![fix], lint: None });
                    }
                }
            }
        }
        let ignores = ignores_of(text, &present);
        // Lint's `tools:ignore`, here or on an element around it.
        let lint = |issue: &str| !ignores.iter().chain(open.iter().flat_map(|(_, i)| i)).any(|i| i == issue || i == "all");
        let first = out.len();
        // Lint's HardcodedText: a literal where a string resource belongs.
        for (attr, _, whole) in present.iter().filter(|_| lint("HardcodedText")) {
            let Some(local) = attr.strip_prefix("android:") else { continue };
            if !matches!(local, "text" | "contentDescription" | "hint" | "label" | "prompt" | "title") {
                continue;
            }
            let (start, value) = value_of(text, whole.clone());
            if value.is_empty() || value.starts_with(['@', '?']) {
                continue;
            }
            let message = format!("Hardcoded string \"{value}\", should use @string resource");
            let range = start..start + value.len();
            let fix = QuickFix { edit: Intention { title: "Extract string resource".into(), range: range.clone(), replacement: String::new(), caret: start }, then: Then::ExtractString };
            out.push(Finding { range, severity: Severity::Warning, message, fixes: vec![fix], lint: Some("HardcodedText") });
        }
        units(text, &present, &lint, &mut out);
        // Lint's ContentDescription: an image without words for TalkBack.
        if matches!(tag, "ImageView" | "ImageButton") && lint("ContentDescription") {
            let attr = |n: &str| present.iter().find(|(a, _, _)| *a == n).map(|(_, _, w)| value_of(text, w.clone()));
            match attr("android:contentDescription") {
                _ if attr("android:importantForAccessibility").is_some_and(|(_, v)| v == "no") => {}
                None => {
                    let after = present.last().map(|(_, _, w)| w.clone());
                    let mut fix = insert_attribute(text, "android:contentDescription", name.end(), after);
                    fix.edit.title = "Set contentDescription".into();
                    out.push(Finding { range: name.range(), severity: Severity::Warning, message: "Missing contentDescription attribute on image".into(), fixes: vec![fix], lint: Some("ContentDescription") });
                }
                Some((_, "")) => {
                    let name = present.iter().find(|(a, _, _)| *a == "android:contentDescription").map(|(_, r, _)| r.clone()).unwrap_or(name.range());
                    out.push(Finding { range: name, severity: Severity::Warning, message: "Empty contentDescription attribute on image".into(), fixes: Vec::new(), lint: Some("ContentDescription") });
                }
                Some(_) => {}
            }
        }
        // Each Lint warning's Suppress: Add tools:ignore="…" attribute.
        for f in out[first..].iter_mut() {
            if let Some(issue) = f.lint {
                f.fixes.push(suppress(text, issue, name.end(), &present));
            }
        }
        // A view: a class name (`TextView`, `com.example.Chart`), not
        // `include`, `merge`, `requestFocus` or data binding's tags.
        let view = tag.starts_with(|c: char| c.is_ascii_uppercase()) || tag.contains('.');
        let styled = present.iter().any(|(a, _, _)| *a == "style");
        let in_table = open.last().is_some_and(|(p, _)| matches!(p.rsplit('.').next(), Some("TableRow" | "TableLayout")));
        if view && !styled && !in_table {
            for required in ["android:layout_width", "android:layout_height"] {
                if !present.iter().any(|(a, _, _)| *a == required) {
                    let after = present.last().map(|(_, _, w)| w.clone());
                    let fix = insert_attribute(text, required, name.end(), after);
                    out.push(Finding { range: name.range(), severity: Severity::Error, message: format!("Element {tag} doesn't have required attribute {required}"), fixes: vec![fix], lint: None });
                }
            }
        }
        if empty.as_str().is_empty() {
            open.push((tag.to_owned(), ignores));
        }
    }
    out
}

/// An attribute's value (inside the quotes) and where it starts.
fn value_of(text: &str, whole: Range<usize>) -> (usize, &str) {
    let quoted = &text[whole.clone()];
    let open = quoted.find(['"', '\'']).map_or(quoted.len(), |i| i + 1);
    let end = quoted.len().saturating_sub(1).max(open);
    (whole.start + open, &quoted[open..end])
}

/// Lint's checks of dimension units on each `android:` attribute.
fn units(text: &str, present: &[(&str, Range<usize>, Range<usize>)], lint: &dyn Fn(&str) -> bool, out: &mut Vec<Finding>) {
    for (attr, _, whole) in present.iter().filter(|(a, _, _)| a.starts_with("android:")) {
        let (start, value) = value_of(text, whole.clone());
        unit_check(attr, start, value, lint, out);
    }
}

/// Lint's checks of a dimension's unit, the value of `attr` at `start`:
/// SpUsage (a text size in dp), SmallSp (one under 12sp) and PxUsage (px
/// but for 0px and 1px).
fn unit_check(attr: &str, start: usize, value: &str, lint: &dyn Fn(&str) -> bool, out: &mut Vec<Finding>) {
    static DIMEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(-?\d+(?:\.\d+)?)(dp|dip|sp|px)$").unwrap());
    let Some(c) = DIMEN.captures(value) else { return };
    let (number, unit) = (&c[1], &c[2]);
    let unit_range = start + c.get(2).unwrap().start()..start + value.len();
    let text_size = attr == "android:textSize";
    let replace = |to: &str| QuickFix { edit: Intention { title: format!("Replace with {to}"), range: unit_range.clone(), replacement: to.to_owned(), caret: unit_range.start + to.len() }, then: Then::Nothing };
    let range = start..start + value.len();
    if text_size && matches!(unit, "dp" | "dip") && lint("SpUsage") {
        out.push(Finding { range: range.clone(), severity: Severity::Warning, message: format!("Should use \"sp\" instead of \"{unit}\" for text sizes"), fixes: vec![replace("sp")], lint: Some("SpUsage") });
    }
    if text_size && unit == "sp" && lint("SmallSp") && number.parse::<f64>().is_ok_and(|n| n > 0.0 && n < 12.0) {
        out.push(Finding { range: range.clone(), severity: Severity::Warning, message: format!("Avoid using sizes smaller than 12sp: {value}"), fixes: Vec::new(), lint: Some("SmallSp") });
    }
    if unit == "px" && !matches!(number, "0" | "1") && lint("PxUsage") {
        let to = if text_size { "sp" } else { "dp" };
        out.push(Finding { range, severity: Severity::Warning, message: format!("Avoid using \"px\" as units; use \"{to}\" instead"), fixes: vec![replace(to)], lint: Some("PxUsage") });
    }
}

/// A values file's Lint findings: the units of its `<dimen>`s and of its
/// styles' `<item>`s (`android:textSize`'s as a text size), each quiet
/// under a `tools:ignore` naming it and with its Suppress fix.
pub fn check_values(text: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut open: Vec<(String, Vec<String>)> = Vec::new();
    for c in TAG.captures_iter(text) {
        let (Some(slash), Some(name), Some(attrs), Some(empty)) = (c.get(1), c.get(2), c.get(3), c.get(4)) else { continue };
        let tag = name.as_str();
        if !slash.as_str().is_empty() {
            if let Some(k) = open.iter().rposition(|(n, _)| n == tag) {
                open.truncate(k);
            }
            continue;
        }
        let present = attributes(attrs);
        let ignores = ignores_of(text, &present);
        if !empty.as_str().is_empty() {
            continue;
        }
        if matches!(tag, "dimen" | "item") {
            let lint = |issue: &str| !ignores.iter().chain(open.iter().flat_map(|(_, i)| i)).any(|i| i == issue || i == "all");
            let content = c.get(0).unwrap().end();
            let raw = &text[content..content + text[content..].find('<').unwrap_or(text.len() - content)];
            let value = raw.trim();
            let start = content + (raw.len() - raw.trim_start().len());
            let attr = match tag {
                "item" => present.iter().find(|(a, _, _)| *a == "name").map(|(_, _, w)| value_of(text, w.clone()).1).unwrap_or(""),
                _ => "dimen",
            };
            let first = out.len();
            unit_check(attr, start, value, &lint, &mut out);
            for f in out[first..].iter_mut() {
                if let Some(issue) = f.lint {
                    f.fixes.push(suppress(text, issue, name.end(), &present));
                }
            }
        }
        open.push((tag.to_owned(), ignores));
    }
    out
}

/// An element's attributes: each name, the name's range and the whole
/// attribute's.
pub(crate) fn attributes<'t>(attrs: regex::Match<'t>) -> Vec<(&'t str, Range<usize>, Range<usize>)> {
    ATTR.captures_iter(attrs.as_str())
        .map(|a| {
            let (whole, name) = (a.get(0).unwrap(), a.get(1).unwrap());
            (name.as_str(), attrs.start() + name.start()..attrs.start() + name.end(), attrs.start() + whole.start()..attrs.start() + whole.end())
        })
        .collect()
}

/// The Lint issues an element's `tools:ignore` names.
fn ignores_of(text: &str, present: &[(&str, Range<usize>, Range<usize>)]) -> Vec<String> {
    present
        .iter()
        .find(|(a, _, _)| *a == "tools:ignore")
        .map(|(_, _, whole)| value_of(text, whole.clone()).1.split(',').map(|i| i.trim().to_owned()).collect())
        .unwrap_or_default()
}

const TOOLS_URI: &str = "http://schemas.android.com/tools";

/// Lint's suppress fix: `issue` added to the element's `tools:ignore`
/// (the attribute added after the last one when there's none), and the
/// root tag's `xmlns:tools` when the file doesn't declare it.
fn suppress(text: &str, issue: &str, tag_end: usize, present: &[(&str, Range<usize>, Range<usize>)]) -> QuickFix {
    let mut edits: Vec<(usize, String)> = Vec::new();
    match present.iter().find(|(a, _, _)| *a == "tools:ignore") {
        Some((_, _, whole)) => {
            let (start, value) = value_of(text, whole.clone());
            let sep = if value.trim().is_empty() { "" } else { "," };
            edits.push((start + value.len(), format!("{sep}{issue}")));
        }
        None => {
            let mut insert = insert_attribute(text, "tools:ignore", tag_end, present.last().map(|(_, _, w)| w.clone()));
            insert.edit.replacement.insert_str(insert.edit.replacement.len() - 1, issue);
            edits.push((insert.edit.range.start, insert.edit.replacement));
        }
    }
    static DECLARED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"xmlns:tools\s*=").unwrap());
    if !DECLARED.is_match(text) {
        if let Some(decl) = super::xml_value_completion::namespace_insertion(text, "tools", TOOLS_URI) {
            edits.push(decl);
        }
    }
    edits.sort_by_key(|(at, _)| *at);
    // One edit over the span both insertions are in.
    let (start, end) = (edits[0].0, edits[edits.len() - 1].0);
    let mut replacement = String::new();
    let mut at = start;
    for (pos, insert) in &edits {
        replacement.push_str(&text[at..*pos]);
        replacement.push_str(insert);
        at = *pos;
    }
    let caret = start + replacement.len();
    QuickFix { edit: Intention { title: format!("Suppress: Add tools:ignore=\"{issue}\" attribute"), range: start..end, replacement, caret }, then: Then::Nothing }
}

/// IntelliJ's `RemoveAttributeIntentionFix`: the attribute goes, with the
/// space before it (its whole line when it has one to itself); the caret
/// goes to the next attribute.
pub(crate) fn remove_attribute(text: &str, attr: &str, whole: Range<usize>, next: Option<usize>) -> QuickFix {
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
    on_line.into_iter().flat_map(|f| f.fixes).collect()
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
    fn checks_images_and_units_as_lint_does() {
        let sized = "android:layout_width=\"1dp\" android:layout_height=\"1dp\"";
        let text = format!("<LinearLayout {sized}>\n<ImageView {sized} />\n<ImageButton {sized} android:contentDescription=\"\" />\n<ImageView {sized} android:importantForAccessibility=\"no\" />\n<TextView {sized} android:textSize=\"14dp\" android:padding=\"8px\" android:minHeight=\"1px\" />\n<TextView {sized} android:textSize=\"10sp\" />\n<TextView {sized} android:textSize=\"16px\" />\n</LinearLayout>");
        let found = check(&text, &HashMap::new());
        assert_eq!(
            found.iter().map(|f| f.message.as_str()).collect::<Vec<_>>(),
            [
                "Missing contentDescription attribute on image",
                "Empty contentDescription attribute on image",
                "Should use \"sp\" instead of \"dp\" for text sizes",
                "Avoid using \"px\" as units; use \"dp\" instead",
                "Avoid using sizes smaller than 12sp: 10sp",
                "Avoid using \"px\" as units; use \"sp\" instead",
            ]
        );
        assert_eq!(&text[found[0].range.clone()], "ImageView");
        let set = &found[0].fixes[0];
        assert_eq!((set.edit.title.as_str(), set.then), ("Set contentDescription", Then::Complete));
        let sp = &found[2].fixes[0];
        assert_eq!(&text[found[1].range.clone()], "android:contentDescription");
        assert_eq!(&text[found[2].range.clone()], "14dp");
        let mut fixed = text.clone();
        fixed.replace_range(sp.edit.range.clone(), &sp.edit.replacement);
        assert!(fixed.contains("android:textSize=\"14sp\""));
        assert_eq!(found[3].fixes[0].edit.title, "Replace with dp");
    }

    #[test]
    fn keeps_quiet_where_tools_ignore_says() {
        let sized = "android:layout_width=\"1dp\" android:layout_height=\"1dp\"";
        let text = format!("<A {sized} tools:ignore=\"HardcodedText, SpUsage\">\n<TextView {sized} android:text=\"Hi\" android:textSize=\"14dp\" />\n</A>\n<B {sized}><ImageView {sized} tools:ignore=\"all\" /><TextView {sized} android:text=\"Hi\" /></B>");
        let found = check(&text, &HashMap::new());
        assert_eq!(found.iter().map(|f| f.message.as_str()).collect::<Vec<_>>(), ["Hardcoded string \"Hi\", should use @string resource"]);
        assert!(found[0].range.start > text.find("<B").unwrap());
    }

    #[test]
    fn suppresses_with_tools_ignore() {
        // The attribute and the root's xmlns:tools.
        let text = "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:layout_width=\"1dp\"\n    android:layout_height=\"1dp\">\n    <TextView\n        android:layout_width=\"1dp\"\n        android:layout_height=\"1dp\"\n        android:text=\"Hi\" />\n</LinearLayout>";
        let fixes = fixes_at(text, check(text, &known()), text.find("Hi").unwrap());
        assert_eq!(fixes.iter().map(|f| f.edit.title.as_str()).collect::<Vec<_>>(), ["Extract string resource", "Suppress: Add tools:ignore=\"HardcodedText\" attribute"]);
        let out = apply(text, &fixes[1]);
        assert_eq!(out, "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    xmlns:tools=\"http://schemas.android.com/tools\"\n    android:layout_width=\"1dp\"\n    android:layout_height=\"1dp\">\n    <TextView\n        android:layout_width=\"1dp\"\n        android:layout_height=\"1dp\"\n        android:text=\"Hi\"\n        tools:ignore=\"HardcodedText\"| />\n</LinearLayout>");
        // Added to one there is, the namespace already declared.
        let text = "<TextView xmlns:tools=\"http://schemas.android.com/tools\" android:layout_width=\"1dp\" android:layout_height=\"1dp\" tools:ignore=\"SpUsage\" android:text=\"Hi\" />";
        let fixes = fixes_at(text, check(text, &known()), text.find("Hi").unwrap());
        assert_eq!(apply(text, &fixes[1]), text.replace("\"SpUsage\"", "\"SpUsage,HardcodedText|\""));
        // Not for the XML checks.
        let text = "<Button android:layout_width=\"1dp\" />";
        assert_eq!(fixes_at(text, check(text, &known()), 2).len(), 1);
    }

    #[test]
    fn checks_units_in_values_files() {
        let text = "<resources xmlns:tools=\"http://schemas.android.com/tools\">\n    <dimen name=\"gap\">8px</dimen>\n    <dimen name=\"line\">1px</dimen>\n    <style name=\"Title\">\n        <item name=\"android:textSize\"> 14dp </item>\n        <item name=\"android:padding\">4dp</item>\n    </style>\n    <style name=\"Small\" tools:ignore=\"SmallSp\">\n        <item name=\"android:textSize\">10sp</item>\n    </style>\n    <dimen name=\"tiny\" tools:ignore=\"PxUsage\">3px</dimen>\n</resources>\n";
        let found = check_values(text);
        assert_eq!(found.iter().map(|f| f.message.as_str()).collect::<Vec<_>>(), ["Avoid using \"px\" as units; use \"dp\" instead", "Should use \"sp\" instead of \"dp\" for text sizes"]);
        assert_eq!((&text[found[0].range.clone()], &text[found[1].range.clone()]), ("8px", "14dp"));
        assert_eq!(found[1].fixes.iter().map(|f| f.edit.title.as_str()).collect::<Vec<_>>(), ["Replace with sp", "Suppress: Add tools:ignore=\"SpUsage\" attribute"]);
        let out = apply(text, &found[1].fixes[1]);
        assert!(out.contains("<item name=\"android:textSize\" tools:ignore=\"SpUsage\"|>"), "{out}");
    }

    #[test]
    fn places_problems_by_line_and_character() {
        let text = "<a>\n  <é android:x=\"1\" />";
        let p = problems(text, vec![Finding { range: text.find("android:x").unwrap()..text.find("=").unwrap(), severity: Severity::Warning, message: String::new(), fixes: Vec::new(), lint: None }]);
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
