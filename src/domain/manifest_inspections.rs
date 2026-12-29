//! Android Studio's on-the-fly checks of AndroidManifest.xml: a component
//! with an intent filter must say whether it is exported (Android 12), a
//! class named relative to the namespace must exist, and an `android:`
//! attribute must be one the SDK declares.

use std::collections::HashMap;
use std::ops::Range;

use super::diagnostics::Severity;
use super::intentions::Intention;
use super::layout_inspections::{Finding, QuickFix, TAG, Then, attributes, remove_attribute};
use super::xml_value_completion::AttrInfo;

/// The manifest's findings. `known` is `attrs_manifest.xml`'s attributes
/// (empty: none is called unknown); `missing` whether a class written
/// relative (`.Main`) is declared nowhere; `main` whether this is the main
/// source set's manifest, which overlays needn't repeat.
pub fn check(text: &str, known: &HashMap<String, AttrInfo>, missing: &dyn Fn(&str) -> bool, main: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    // The open components that don't say `android:exported`: the tag, its
    // name's range and where the attribute goes.
    let mut silent: Vec<(&str, Range<usize>, usize, Option<Range<usize>>)> = Vec::new();
    for c in TAG.captures_iter(text) {
        let (Some(slash), Some(name), Some(attrs), Some(empty)) = (c.get(1), c.get(2), c.get(3), c.get(4)) else { continue };
        let tag = name.as_str();
        if !slash.as_str().is_empty() {
            silent.retain(|(t, ..)| *t != tag);
            continue;
        }
        let present = attributes(attrs);
        if !known.is_empty() {
            for (k, (attr, range, whole)) in present.iter().enumerate() {
                if attr.strip_prefix("android:").is_some_and(|local| !known.contains_key(local)) {
                    let next = present.get(k + 1).map(|(_, _, w)| w.start);
                    let fix = remove_attribute(text, attr, whole.clone(), next);
                    out.push(Finding { range: range.clone(), severity: Severity::Warning, message: format!("Unknown attribute {attr}"), fixes: vec![fix], lint: None });
                }
            }
        }
        match tag {
            "activity" | "activity-alias" | "service" | "receiver" if main && empty.as_str().is_empty() && !present.iter().any(|(a, _, _)| matches!(*a, "android:exported" | "tools:node")) => {
                silent.push((tag, name.range(), name.end(), present.last().map(|(_, _, w)| w.clone())));
            }
            "intent-filter" => {
                // The innermost component is the filter's.
                if let Some((component, range, tag_end, last)) = silent.pop() {
                    let message = format!("android:exported needs to be explicitly specified for element <{component}>. Apps targeting Android 12 and higher are required to specify an explicit value for android:exported when the corresponding component has an intent filter defined.");
                    let fixes = ["true", "false"].into_iter().map(|value| set_exported(text, tag_end, last.clone(), value)).collect();
                    out.push(Finding { range, severity: Severity::Error, message, fixes, lint: None });
                }
            }
            _ => {}
        }
    }
    out.extend(super::xml_classes::class_names("AndroidManifest.xml", text).into_iter().filter_map(|range| {
        let written = &text[range.clone()];
        let relative = written.starts_with('.') || !written.contains('.');
        (relative && !written.is_empty() && !written.contains("${") && !written.starts_with('@') && missing(written))
            .then(|| Finding { message: format!("Unresolved class '{}'", written.trim_start_matches('.')), range, severity: Severity::Error, fixes: Vec::new(), lint: None })
    }));
    out.sort_by_key(|f| f.range.start);
    out
}

/// `android:exported="…"` after the element's last attribute, on a line of
/// its own when that one has a line to itself.
fn set_exported(text: &str, tag_end: usize, last: Option<Range<usize>>, value: &str) -> QuickFix {
    let at = last.as_ref().map_or(tag_end, |w| w.end);
    let lead = last
        .as_ref()
        .and_then(|w| {
            let line_start = text[..w.start].rfind('\n')? + 1;
            let indent = &text[line_start..w.start];
            indent.trim().is_empty().then(|| format!("\n{indent}"))
        })
        .unwrap_or_else(|| " ".to_owned());
    let replacement = format!("{lead}android:exported=\"{value}\"");
    let caret = at + replacement.len();
    QuickFix { edit: Intention { title: format!("Add android:exported=\"{value}\""), range: at..at, replacement, caret }, then: Then::Nothing }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> HashMap<String, AttrInfo> {
        ["name", "exported", "label"].into_iter().map(|n| (n.to_owned(), AttrInfo::default())).collect()
    }

    fn messages(text: &str) -> Vec<String> {
        check(text, &known(), &|c| c == ".Gone", true).into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_filtered_component_says_whether_it_is_exported() {
        let text = "<application>\n    <activity\n        android:name=\".Main\">\n        <intent-filter />\n    </activity>\n</application>";
        let found = check(text, &known(), &|_| false, true);
        assert_eq!(found.len(), 1);
        assert_eq!(&text[found[0].range.clone()], "activity");
        assert_eq!(found[0].severity, Severity::Error);
        let fix = &found[0].fixes[0].edit;
        let fixed = format!("{}{}{}", &text[..fix.range.start], fix.replacement, &text[fix.range.end..]);
        assert!(fixed.contains("android:name=\".Main\"\n        android:exported=\"true\">"), "{fixed}");
        assert_eq!(found[0].fixes[1].edit.title, "Add android:exported=\"false\"");
        // Said, filterless, or in an overlay: nothing to report.
        assert!(messages("<activity android:exported=\"false\"><intent-filter /></activity>").is_empty());
        assert!(messages("<activity android:name=\".A\"></activity><provider><intent-filter /></provider>").is_empty());
        assert!(messages("<service android:name=\".S\" />\n<x><intent-filter /></x>").is_empty());
        assert!(check(text, &known(), &|_| false, false).is_empty());
    }

    #[test]
    fn relative_classes_must_exist_and_attributes_be_known() {
        let text = "<manifest><application android:name=\".Gone\" android:lable=\"x\">\n<activity android:name=\"other.Gone\" /><service android:name=\"${applicationId}.Gone\" />\n</application></manifest>";
        assert_eq!(messages(text), ["Unresolved class 'Gone'", "Unknown attribute android:lable"]);
    }
}
