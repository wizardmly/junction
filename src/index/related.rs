//! Android Studio's Related Symbol (`AndroidGotoRelatedLineMarkerProvider`):
//! from an Activity, Fragment or Adapter to the layouts and menus it shows
//! and its manifest entry, and from a layout or menu back to the classes
//! showing it. View binding classes stand for their layouts here too.

use std::collections::HashSet;
use std::path::Path;

use super::lang::Lang;
use super::nav::{Target, is_word_char, symbol_target};
use super::store::ProjectIndex;
use super::symbols::{Symbol, SymbolKind};

/// The classes whose layouts are theirs.
const SHOWING: [&str; 3] = ["Activity", "Fragment", "Adapter"];
/// What the manifest declares.
const DECLARED: [(&str, &str); 4] = [("Activity", "activity"), ("Service", "service"), ("Receiver", "receiver"), ("Provider", "provider")];

/// The folder kind (`layout`, `menu`) and resource name of a layout or menu
/// file: `…/res/layout-land/main.xml` is ("layout", "main").
pub fn resource_file(path: &str) -> Option<(&'static str, &str)> {
    let mut parts = path.rsplit(['/', '\\']);
    let name = parts.next()?.strip_suffix(".xml")?;
    let folder = parts.next()?;
    if parts.next()? != "res" {
        return None;
    }
    let kind = ["layout", "menu"].into_iter().find(|k| folder == *k || folder.strip_prefix(k).is_some_and(|q| q.starts_with('-')))?;
    Some((kind, name))
}

fn class_like(s: &Symbol) -> bool {
    matches!(s.kind, SymbolKind::Class | SymbolKind::Interface)
}

/// The supertypes of `class`, the project's further up too.
fn supers(index: &ProjectIndex, class: &Symbol) -> Vec<String> {
    let mut chain = class.supers.clone();
    chain.extend(super::special::super_chain(index, &class.supers));
    chain
}

fn is_a(supers: &[String], suffix: &str) -> bool {
    supers.iter().any(|s| s.ends_with(suffix))
}

/// `ActivityMain` of `ActivityMainBinding` as `activity_main`.
pub(super) fn layout_of_binding(class: &str) -> String {
    let mut out = String::new();
    for c in class.chars() {
        if c.is_uppercase() {
            if !out.is_empty() {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `activity_main` as its view binding's `ActivityMainBinding`.
fn binding_of_layout(name: &str) -> String {
    let camel: String = name.split('_').map(|part| {
        let mut chars = part.chars();
        chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
    }).collect();
    format!("{camel}Binding")
}

/// The layouts and menus named in `text`'s bytes `range`, as (folder kind,
/// name), in order, each once.
fn references(text: &str, range: std::ops::Range<usize>) -> Vec<(&'static str, String)> {
    let skip = super::nav::comments_and_strings(text, Lang::Kotlin);
    let code = |at: usize| !skip.iter().any(|r| r.contains(&at));
    let word_at = |at: usize| text[at..].split(|c: char| !is_word_char(c)).next().unwrap_or("");
    let mut found: Vec<(usize, &'static str, String)> = Vec::new();
    for (kind, marker) in [("layout", "R.layout."), ("menu", "R.menu.")] {
        for (at, _) in text[range.clone()].match_indices(marker) {
            let at = range.start + at;
            // `android.R.layout.x` is the framework's; `aR.layout` isn't `R`.
            let before = &text[..at];
            if before.ends_with("android.") || before.chars().next_back().is_some_and(is_word_char) || !code(at) {
                continue;
            }
            found.push((at, kind, word_at(at + marker.len()).to_owned()));
        }
    }
    // `ActivityMainBinding.inflate(…)`, `viewBinding(ActivityMainBinding::bind)`.
    for (at, _) in text[range.clone()].match_indices("Binding") {
        let at = range.start + at;
        let after = &text[at + "Binding".len()..];
        let called = ["::", "."].iter().any(|dot| after.strip_prefix(dot).is_some_and(|rest| ["inflate", "bind"].contains(&rest.split(|c: char| !is_word_char(c)).next().unwrap_or(""))));
        if !called || !code(at) {
            continue;
        }
        let start = text[..at].rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + 1);
        let name = &text[start..at];
        if name.starts_with(char::is_uppercase) && name != "DataBinding" && name != "ViewDataBinding" {
            found.push((at, "layout", layout_of_binding(name)));
        }
    }
    found.sort();
    let mut seen = HashSet::new();
    found.into_iter().map(|(_, kind, name)| (kind, name)).filter(|r| !r.1.is_empty() && seen.insert(r.clone())).collect()
}

/// The project's files declaring the `kind` resource `name` as `from`
/// sees them: its own module's when it has one.
pub(super) fn resource_files<'a>(index: &'a ProjectIndex, root: &Path, from: &str, kind: &str, name: &str) -> Vec<&'a str> {
    let mut found: Vec<&str> = index.all_files.iter().map(String::as_str).filter(|f| resource_file(f).is_some_and(|(k, n)| k == kind && n == name)).collect();
    let mut cache = Default::default();
    let module = super::nav::gradle_module(root, from, &mut cache);
    if found.iter().any(|f| super::nav::gradle_module(root, f, &mut cache) == module) {
        found.retain(|f| super::nav::gradle_module(root, f, &mut cache) == module);
    } else {
        found.retain(|f| index.modules.visible(from, f));
    }
    // `layout` before its qualified folders.
    found.sort_by_key(|f| (f.len(), *f));
    found
}

fn file_target(path: &str, kind: &str) -> Target {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or(path).to_owned();
    Target { path: path.to_owned(), line: 0, col: 0, name, label: format!("{kind} · XML"), container: parts.next().map(str::to_owned) }
}

/// `class`'s entries in the manifests.
fn manifest_entries(index: &ProjectIndex, root: &Path, package: &str, class: &str, tag: &str) -> Vec<Target> {
    let full = if package.is_empty() { class.to_owned() } else { format!("{package}.{class}") };
    let mut out = Vec::new();
    for path in index.all_files.iter().filter(|f| f.rsplit('/').next() == Some("AndroidManifest.xml")) {
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        for (at, _) in text.match_indices(&format!("<{tag}")) {
            let element = &text[at..at + text[at..].find('>').unwrap_or(text.len() - at)];
            let Some(start) = element.find("android:name=\"").map(|i| i + "android:name=\"".len()) else { continue };
            let value = &element[start..start + element[start..].find('"').unwrap_or(0)];
            // `.ui.Main` is under the manifest's package, `Main` right in it.
            let named = value == full || value == class || value.starts_with('.') && full.ends_with(value);
            if named {
                let (line, col) = super::nav::position(&text, at + start);
                out.push(Target { path: path.clone(), line, col, name: "AndroidManifest.xml".into(), label: "manifest · XML".into(), container: None });
            }
        }
    }
    out
}

/// What relates to `class`, declared in `path` (a Java or Kotlin file
/// reading `text`): its manifest entry, then its layouts and menus.
fn of_class(index: &ProjectIndex, root: &Path, path: &str, text: &str, class: &Symbol) -> Vec<Target> {
    let supers = supers(index, class);
    let mut out = Vec::new();
    if let Some((_, tag)) = DECLARED.iter().find(|(suffix, _)| is_a(&supers, suffix)) {
        out.extend(manifest_entries(index, root, &crate::domain::debugger::package_of(text), &class.name, tag));
    }
    if SHOWING.iter().any(|suffix| is_a(&supers, suffix)) {
        let start = crate::domain::rename::offset_of(text, class.line, 0).unwrap_or(0);
        let end = crate::domain::rename::offset_of(text, class.end_line + 1, 0).unwrap_or(text.len());
        for (kind, name) in references(text, start..end) {
            out.extend(resource_files(index, root, path, kind, &name).into_iter().map(|f| file_target(f, kind)));
        }
    }
    out
}

/// The related items of the class around `line` of `path`, else of an
/// outer one or the file's first.
pub fn of_source(index: &ProjectIndex, root: &Path, path: &str, text: &str, symbols: &[Symbol], line: u32) -> Vec<Target> {
    let mut classes: Vec<&Symbol> = symbols.iter().filter(|s| class_like(s)).collect();
    // Those around the caret, innermost first, then the others in order.
    classes.sort_by_key(|s| {
        let around = s.line <= line && line <= s.end_line;
        (!around, if around { s.end_line - s.line } else { s.line })
    });
    classes.into_iter().map(|c| of_class(index, root, path, text, c)).find(|found| !found.is_empty()).unwrap_or_default()
}

/// The gutter's markers in a Java or Kotlin file: each class with related
/// items, by its line.
pub fn marks(index: &ProjectIndex, root: &Path, path: &str, text: &str, symbols: &[Symbol]) -> Vec<(u32, String, Vec<Target>)> {
    symbols
        .iter()
        .filter(|s| class_like(s))
        .filter_map(|c| {
            let found = of_class(index, root, path, text, c);
            (!found.is_empty()).then(|| (c.line, c.name.clone(), found))
        })
        .collect()
}

/// The classes showing the layout or menu at `path` reading `text`: the one
/// `tools:context` names, else those setting or inflating it.
pub fn of_resource(index: &ProjectIndex, root: &Path, path: &str, text: &str) -> Vec<Target> {
    let Some((kind, name)) = resource_file(path) else { return Vec::new() };
    if let Some(start) = text.find("tools:context=\"").map(|i| i + "tools:context=\"".len()) {
        let value = &text[start..start + text[start..].find('"').unwrap_or(0)];
        let simple = value.rsplit('.').next().unwrap_or(value);
        let folder = format!("/{}.", value.trim_start_matches('.').replace('.', "/"));
        let mut declared: Vec<(&str, Lang, &Symbol)> = index.symbols_named(simple).filter(|(p, _, s)| class_like(s) && !ProjectIndex::is_external(p)).map(|(p, e, s)| (p, e.lang, s)).collect();
        if declared.iter().any(|(p, _, _)| format!("/{p}").contains(&folder)) {
            declared.retain(|(p, _, _)| format!("/{p}").contains(&folder));
        }
        if !declared.is_empty() {
            return declared.into_iter().map(|(p, lang, s)| symbol_target(p, lang, s)).collect();
        }
    }
    let mut command = crate::git::git_process();
    command.args(["grep", "-l", "-w", "-F", "--untracked", "--exclude-standard", "-e"]).arg(format!("R.{kind}.{name}"));
    if kind == "layout" {
        command.arg("-e").arg(binding_of_layout(name));
    }
    let files = command.args(["--", "*.kt", "*.java"]).current_dir(root).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut out = Vec::new();
    for file in files.lines() {
        let (Some(entry), Some(source)) = (index.file(file), index.read_text(file)) else { continue };
        // Another module's layout of the same name isn't this one.
        if !resource_files(index, root, file, kind, name).contains(&path) {
            continue;
        }
        for class in entry.symbols.iter().filter(|s| class_like(s)) {
            if !SHOWING.iter().any(|suffix| is_a(&supers(index, class), suffix)) {
                continue;
            }
            let start = crate::domain::rename::offset_of(&source, class.line, 0).unwrap_or(0);
            let end = crate::domain::rename::offset_of(&source, class.end_line + 1, 0).unwrap_or(source.len());
            if references(&source, start..end).iter().any(|(k, n)| *k == kind && n == name) {
                out.push(symbol_target(file, entry.lang, class));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTIVITY: &str = "package app.ui\n\nclass MainActivity : AppCompatActivity() {\n    private val binding by viewBinding(ActivityMainBinding::inflate)\n    override fun onCreate() {\n        // R.layout.commented\n        setContentView(R.layout.main)\n        list.adapter = ArrayAdapter(this, android.R.layout.simple_list_item_1)\n        menuInflater.inflate(R.menu.top, menu)\n    }\n}\n";
    const FRAGMENT: &str = "package app.ui\n\nclass HomeFragment : Fragment(R.layout.main)\n\nclass Helper {\n    fun id() = R.layout.main\n}\n";
    const MANIFEST: &str = "<manifest>\n  <application android:name=\".App\">\n    <activity android:name=\".ui.MainActivity\" />\n  </application>\n</manifest>\n";

    fn shown(targets: &[Target]) -> Vec<String> {
        targets.iter().map(|t| format!("{}:{} {}", t.path, t.line, t.name)).collect()
    }

    #[test]
    fn relates_classes_layouts_menus_and_the_manifest() {
        let layout = "<LinearLayout />\n";
        let (dir, index) = crate::index::nav::tests::project(&[
            ("src/main/java/app/ui/MainActivity.kt", ACTIVITY),
            ("src/main/java/app/ui/HomeFragment.kt", FRAGMENT),
            ("src/main/AndroidManifest.xml", MANIFEST),
            ("src/main/res/layout/main.xml", layout),
            ("src/main/res/layout-land/main.xml", layout),
            ("src/main/res/layout/activity_main.xml", "<FrameLayout xmlns:tools=\"t\" tools:context=\".ui.MainActivity\" />\n"),
            ("src/main/res/menu/top.xml", "<menu />\n"),
        ]);
        let path = "src/main/java/app/ui/MainActivity.kt";
        let symbols = &index.file(path).unwrap().symbols;
        assert_eq!(
            shown(&of_source(&index, &dir, path, ACTIVITY, symbols, 6)),
            [
                "src/main/AndroidManifest.xml:2 AndroidManifest.xml",
                "src/main/res/layout/activity_main.xml:0 activity_main.xml",
                "src/main/res/layout/main.xml:0 main.xml",
                "src/main/res/layout-land/main.xml:0 main.xml",
                "src/main/res/menu/top.xml:0 top.xml",
            ]
        );
        let back = |file: &str| shown(&of_resource(&index, &dir, file, &index.read_text(file).unwrap()));
        assert_eq!(back("src/main/res/layout/main.xml"), ["src/main/java/app/ui/HomeFragment.kt:2 HomeFragment", "src/main/java/app/ui/MainActivity.kt:2 MainActivity"]);
        // `tools:context` says which.
        assert_eq!(back("src/main/res/layout/activity_main.xml"), ["src/main/java/app/ui/MainActivity.kt:2 MainActivity"]);
        assert_eq!(back("src/main/res/menu/top.xml"), ["src/main/java/app/ui/MainActivity.kt:2 MainActivity"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn names_bindings_as_the_generator_does() {
        assert_eq!(binding_of_layout("activity_main"), "ActivityMainBinding");
        assert_eq!(layout_of_binding("ActivityMain"), "activity_main");
        assert_eq!(resource_file("app/src/main/res/layout-land/a.xml"), Some(("layout", "a")));
        assert_eq!(resource_file("app/src/main/res/values/a.xml"), None);
        assert_eq!(resource_file("layout/a.xml"), None);
    }
}
