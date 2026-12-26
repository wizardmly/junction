//! The class names Android XML writes: a manifest's components, a layout's
//! custom views, `tools:context`, a navigation graph's destinations — what
//! Android Studio navigates, finds and renames with the class.

use std::ops::Range;

/// A manifest's attributes that name a class on any element.
const MANIFEST_ATTRIBUTES: [&str; 6] = ["android:targetActivity", "android:parentActivityName", "android:backupAgent", "android:appComponentFactory", "android:manageSpaceActivity", "android:zygotePreloadName"];
/// The elements whose `android:name` is a class (not `activity-alias`,
/// whose name is the alias).
const COMPONENTS: [&str; 6] = ["application", "activity", "service", "receiver", "provider", "instrumentation"];
/// A resource file's attributes that name a class.
const RESOURCE_ATTRIBUTES: [&str; 7] = ["class", "tools:context", "app:layoutManager", "app:layout_behavior", "app:actionViewClass", "app:actionProviderClass", "android:fragment"];
/// The elements of layouts and navigation graphs whose `android:name` is a
/// class.
const DESTINATIONS: [&str; 4] = ["fragment", "androidx.fragment.app.FragmentContainerView", "activity", "dialog"];

fn is_manifest(path: &str) -> bool {
    path.rsplit(['/', '\\']).next() == Some("AndroidManifest.xml")
}

/// Whether the file is one Android reads class names from.
pub fn reads(path: &str) -> bool {
    path.ends_with(".xml") && (is_manifest(path) || path.starts_with("res/") || path.contains("/res/"))
}

/// Where the class names are written, in order.
pub fn class_names(path: &str, text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if !reads(path) {
        return out;
    }
    let manifest = is_manifest(path);
    let bytes = text.as_bytes();
    let name_end = |from: usize| from + bytes[from..].iter().position(|b| b.is_ascii_whitespace() || matches!(b, b'=' | b'/' | b'>' | b'<')).unwrap_or(bytes.len() - from);
    let skip_space = |from: usize| from + bytes[from..].iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(bytes.len() - from);
    let past = |from: usize, end: &str| text[from..].find(end).map_or(text.len(), |i| from + i + end.len());
    let mut at = 0;
    while let Some(open) = text[at..].find('<').map(|i| at + i) {
        let rest = &text[open..];
        if let Some(end) = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>"), ("<!", ">")].iter().find(|(start, _)| rest.starts_with(start)).map(|(_, end)| *end) {
            at = past(open + 2, end);
            continue;
        }
        let closing = rest.starts_with("</");
        let start = open + if closing { 2 } else { 1 };
        let end = name_end(start);
        let element = &text[start..end];
        // A custom view's tag is its class.
        if !manifest && element.contains('.') && is_class_name(element) {
            out.push(start..end);
        }
        at = end;
        loop {
            at = skip_space(at);
            match bytes.get(at) {
                None | Some(b'<') => break,
                Some(b'>') => {
                    at += 1;
                    break;
                }
                Some(b'/' | b'=') => {
                    at += 1;
                    continue;
                }
                _ => {}
            }
            let attribute_end = name_end(at);
            let attribute = &text[at..attribute_end];
            at = skip_space(attribute_end);
            if bytes.get(at) != Some(&b'=') {
                continue;
            }
            at = skip_space(at + 1);
            let Some(quote @ (b'"' | b'\'')) = bytes.get(at).copied() else { continue };
            let from = at + 1;
            let Some(to) = bytes[from..].iter().position(|b| *b == quote).map(|i| from + i) else { return out };
            at = to + 1;
            let names_class = if manifest {
                MANIFEST_ATTRIBUTES.contains(&attribute) || attribute == "android:name" && COMPONENTS.contains(&element)
            } else {
                RESOURCE_ATTRIBUTES.contains(&attribute) || attribute == "android:name" && DESTINATIONS.contains(&element)
            };
            if names_class && is_class_name(&text[from..to]) {
                out.push(from..to);
            }
        }
    }
    out
}

/// `com.example.Outer$Inner`, `.MainActivity`; not `@string/behavior`.
fn is_class_name(value: &str) -> bool {
    value.starts_with(|c: char| c.is_alphabetic() || c == '.' || c == '_') && value.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '$'))
}

/// The class name at `offset`.
pub fn at(path: &str, text: &str, offset: usize) -> Option<Range<usize>> {
    class_names(path, text).into_iter().find(|r| r.start <= offset && offset <= r.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names<'a>(path: &str, text: &'a str) -> Vec<&'a str> {
        class_names(path, text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn a_manifest_names_its_components() {
        let text = r#"<?xml version="1.0"?>
<manifest xmlns:android="a" package="p">
  <!-- <activity android:name=".Gone"/> -->
  <uses-permission android:name="android.permission.INTERNET"/>
  <application android:name=".App" android:label="@string/app">
    <activity android:name="com.example.Main" android:parentActivityName='.Home'>
      <intent-filter><action android:name="android.intent.action.MAIN"/></intent-filter>
    </activity>
    <activity-alias android:name=".Alias" android:targetActivity=".Main"/>
  </application>
</manifest>"#;
        assert_eq!(names("app/src/main/AndroidManifest.xml", text), [".App", "com.example.Main", ".Home", ".Main"]);
        assert!(names("app/src/main/other.xml", text).is_empty());
    }

    #[test]
    fn layouts_and_graphs_name_views_and_destinations() {
        let text = r#"<com.example.FlowLayout xmlns:android="a" tools:context=".ui.Main" app:layout_behavior="@string/behavior">
    <androidx.fragment.app.FragmentContainerView android:name="com.example.HomeFragment"/>
    <view class="com.example.Outer$Inner"/>
    <TextView android:name="not.a.Class" android:text="com.example.Text"/>
</com.example.FlowLayout>"#;
        assert_eq!(
            names("app/src/main/res/layout/main.xml", text),
            ["com.example.FlowLayout", ".ui.Main", "androidx.fragment.app.FragmentContainerView", "com.example.HomeFragment", "com.example.Outer$Inner", "com.example.FlowLayout"]
        );
        let offset = text.find("HomeFragment").unwrap();
        assert_eq!(&text[at("res/layout/main.xml", text, offset).unwrap()], "com.example.HomeFragment");
    }
}
