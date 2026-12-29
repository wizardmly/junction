//! What AndroidManifest.xml completes, as Android Studio does: an element's
//! `android:` attributes (the `AndroidManifest…` styleable named after it in
//! the SDK's `attrs_manifest.xml`), the elements another takes, and the
//! names `android:name` may give.

use std::collections::HashMap;

use super::completion::match_score;
use super::xml_value_completion::{Item, NameSite, named_attributes};

/// The styleable of the element `tag` in `parent`: `uses-permission` takes
/// `AndroidManifestUsesPermission`'s attributes. Some are named after both
/// (`AndroidManifestQueriesPackage`), and those win.
fn styleable(tag: &str, parent: Option<&str>, styleables: &HashMap<String, Vec<String>>) -> Option<String> {
    let camel = |name: &str| name.split('-').map(|part| part.get(..1).unwrap_or_default().to_ascii_uppercase() + part.get(1..).unwrap_or_default()).collect::<String>();
    if tag == "manifest" {
        return Some("AndroidManifest".to_owned()).filter(|n| styleables.contains_key(n));
    }
    let own = camel(tag);
    let nested = parent.map(|p| format!("AndroidManifest{}{own}", camel(p)));
    nested.into_iter().chain([format!("AndroidManifest{own}")]).find(|n| styleables.contains_key(n))
}

/// The attributes the element at `site` still takes.
pub fn attribute_names(site: &NameSite, styleables: &HashMap<String, Vec<String>>, offset: usize) -> Vec<(Item, String)> {
    let groups: Vec<String> = styleable(&site.tag, site.parent.as_deref(), styleables).into_iter().collect();
    named_attributes(site, &groups, styleables, "android", offset)
}

/// The elements `parent` takes (the root: none).
fn child_tags(parent: Option<&str>) -> &'static [&'static str] {
    match parent {
        None => &["manifest"],
        Some("manifest") => &["application", "compatible-screens", "instrumentation", "permission", "permission-group", "permission-tree", "queries", "supports-gl-texture", "supports-screens", "uses-configuration", "uses-feature", "uses-permission", "uses-permission-sdk-23", "uses-sdk"],
        Some("application") => &["activity", "activity-alias", "meta-data", "profileable", "property", "provider", "receiver", "service", "uses-library", "uses-native-library"],
        Some("activity") => &["intent-filter", "layout", "meta-data", "property"],
        Some("activity-alias" | "service" | "receiver") => &["intent-filter", "meta-data", "property"],
        Some("provider") => &["grant-uri-permission", "intent-filter", "meta-data", "path-permission", "property"],
        Some("intent-filter" | "intent") => &["action", "category", "data"],
        Some("queries") => &["intent", "package", "provider"],
        Some("compatible-screens") => &["screen"],
        _ => &[],
    }
}

/// The element names matching `typed`, which starts at `start`.
pub fn tag_names(typed: &str, parent: Option<&str>, start: usize, offset: usize) -> Vec<Item> {
    child_tags(parent).iter().filter_map(|tag| Some(Item { text: (*tag).to_owned(), replace: start..offset, detail: None, score: match_score(typed, tag)? })).collect()
}

/// The classes a component's attribute names extend one of these: the
/// framework's, and the libraries' usual ones (whose sources may not be
/// read). Empty when the attribute doesn't name a class.
pub fn component_bases(tag: &str, attribute: &str) -> &'static [&'static str] {
    const ACTIVITY: &[&str] = &["Activity", "ComponentActivity", "FragmentActivity", "AppCompatActivity", "ListActivity"];
    match (tag, attribute) {
        ("activity", "android:name" | "android:parentActivityName") | ("activity-alias", "android:targetActivity" | "android:parentActivityName") => ACTIVITY,
        ("service", "android:name") => &["Service", "LifecycleService", "IntentService", "JobService", "JobIntentService", "FirebaseMessagingService", "MediaSessionService", "MediaLibraryService", "TileService"],
        ("receiver", "android:name") => &["BroadcastReceiver", "AppWidgetProvider", "GlanceAppWidgetReceiver", "DeviceAdminReceiver"],
        ("provider", "android:name") => &["ContentProvider", "FileProvider", "DocumentsProvider"],
        ("application", "android:name") => &["Application", "MultiDexApplication"],
        ("application", "android:backupAgent") => &["BackupAgent", "BackupAgentHelper"],
        ("instrumentation", "android:name") => &["Instrumentation", "AndroidJUnitRunner"],
        _ => &[],
    }
}

/// How a manifest writes the class `qualified`: `.Name` under the module's
/// `namespace`.
pub fn written_class(qualified: &str, namespace: Option<&str>) -> String {
    match namespace.and_then(|n| qualified.strip_prefix(n)).filter(|rest| rest.starts_with('.')) {
        Some(rest) => rest.to_owned(),
        None => qualified.to_owned(),
    }
}

/// The SDK's lists (in its platform's `data` folder) naming what
/// `android:name` of `tag` may be.
pub fn name_lists(tag: &str) -> &'static [&'static str] {
    match tag {
        "action" => &["activity_actions.txt", "broadcast_actions.txt", "service_actions.txt"],
        "category" => &["categories.txt"],
        "uses-feature" => &["features.txt"],
        "uses-permission" | "uses-permission-sdk-23" => &["api-versions.xml"],
        _ => &[],
    }
}

/// The names in one of [`name_lists`]'s files: a name a line, or
/// `api-versions.xml`'s `Manifest.permission` fields.
pub fn listed_names(file: &str, contents: &str) -> Vec<String> {
    if file != "api-versions.xml" {
        return contents.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned).collect();
    }
    let Some(start) = contents.find("<class name=\"android/Manifest$permission\"") else { return Vec::new() };
    let body = &contents[start..contents[start..].find("</class>").map_or(contents.len(), |e| start + e)];
    body.split("<field name=\"").skip(1).filter_map(|rest| rest.split('"').next()).map(|name| format!("android.permission.{name}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::xml_value_completion::{name_site, parse_styleables};

    const ATTRS: &str = r#"<resources>
        <declare-styleable name="AndroidManifest"><attr name="versionCode" /></declare-styleable>
        <declare-styleable name="AndroidManifestActivity" parent="AndroidManifestApplication"><attr name="name" /><attr name="screenOrientation" /></declare-styleable>
        <declare-styleable name="AndroidManifestUsesPermission"><attr name="name" /><attr name="maxSdkVersion" /></declare-styleable>
        <declare-styleable name="AndroidManifestPackage"><attr name="label" /></declare-styleable>
        <declare-styleable name="AndroidManifestQueriesPackage"><attr name="name" /></declare-styleable>
    </resources>"#;

    fn names(text: &str) -> Vec<String> {
        let offset = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let site = name_site(&text, offset).unwrap();
        attribute_names(&site, &parse_styleables(ATTRS), offset).into_iter().map(|(i, _)| i.text).collect()
    }

    #[test]
    fn elements_take_their_styleables_attributes() {
        assert_eq!(names("<manifest><application><activity android:name=\".A\" scr|"), ["android:screenOrientation"]);
        assert_eq!(names("<manifest><uses-permission |"), ["android:name", "android:maxSdkVersion"]);
        assert_eq!(names("<manifest |"), ["android:versionCode"]);
        assert_eq!(names("<manifest><queries><package |"), ["android:name"]);
        assert!(names("<manifest><unknown |").is_empty());
    }

    #[test]
    fn elements_and_names() {
        let tags: Vec<String> = tag_names("uses-p", Some("manifest"), 0, 6).into_iter().map(|i| i.text).collect();
        assert_eq!(tags, ["uses-permission", "uses-permission-sdk-23"]);
        assert!(tag_names("", Some("intent-filter"), 0, 0).iter().any(|i| i.text == "action"));
        assert_eq!(written_class("com.example.app.Main", Some("com.example.app")), ".Main");
        assert_eq!(written_class("com.example.apps.Main", Some("com.example.app")), "com.example.apps.Main");
        assert_eq!(listed_names("categories.txt", "a.b\n\nc.d\n"), ["a.b", "c.d"]);
        let api = "<api><class name=\"android/Manifest\" since=\"1\"><field name=\"x\"/></class><class name=\"android/Manifest$permission\" since=\"1\"><field name=\"CAMERA\"/><field name=\"INTERNET\" since=\"2\"/></class><class name=\"android/R\"><field name=\"y\"/></class></api>";
        assert_eq!(listed_names("api-versions.xml", api), ["android.permission.CAMERA", "android.permission.INTERNET"]);
    }
}
