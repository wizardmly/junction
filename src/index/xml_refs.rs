//! Class names written in Android XML (see [`crate::domain::xml_classes`]):
//! the classes they mean, and where a class is written there.

use std::collections::HashMap;
use std::path::Path;

use super::nav::{Target, Usage, position, symbol_target};
use super::store::ProjectIndex;
use super::symbols::{Symbol, SymbolKind};
use crate::domain::xml_classes;

/// The group Find Usages lists them in.
const GROUP: &str = "Usages in XML";

/// The classes a name written in the XML file at `path` can mean, as
/// (file, symbol). A relative one (`.Main`) is under the module's namespace,
/// so classes of its own module go first.
fn declarations<'a>(index: &'a ProjectIndex, path: &str, written: &str, packages: &mut HashMap<&'a str, String>) -> Vec<(&'a str, &'a Symbol)> {
    let name = written.replace('$', ".");
    let relative = name.starts_with('.') || !name.contains('.');
    let name = name.trim_start_matches('.');
    let simple = name.rsplit('.').next().unwrap_or(name);
    let ending = format!(".{name}");
    let mut found: Vec<(&str, &Symbol)> = index
        .symbols_named(simple)
        .filter(|(p, _, s)| matches!(s.kind, SymbolKind::Class | SymbolKind::Interface) && (p.ends_with(".kt") || p.ends_with(".java")))
        .filter(|(p, _, s)| {
            let package = packages.entry(p).or_insert_with(|| index.read_text(p).map(|t| crate::domain::debugger::package_of(&t)).unwrap_or_default());
            let qualified = [package.as_str(), s.container.as_deref().unwrap_or(""), &s.name].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(".");
            qualified == name || relative && qualified.ends_with(&ending)
        })
        .map(|(p, _, s)| (p, s))
        .collect();
    let module = path.split_once("/src/").map(|(module, _)| format!("{module}/"));
    if let Some(module) = module.filter(|m| found.iter().any(|(p, _)| p.starts_with(m.as_str()))) {
        if relative {
            found.retain(|(p, _)| p.starts_with(&module));
        }
    }
    found
}

/// Whether `written`, a class name in the XML file at `path`, means a
/// class the index has.
pub fn resolves(index: &ProjectIndex, path: &str, written: &str) -> bool {
    !declarations(index, path, written, &mut HashMap::new()).is_empty()
}

/// Go to Declaration on the class name at `offset` of an XML file; none
/// when there is no class name there.
pub fn targets(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Option<Vec<Target>> {
    let written = &text[xml_classes::at(path, text, offset)?];
    let found = declarations(index, path, written, &mut HashMap::new());
    Some(found.into_iter().filter_map(|(p, s)| Some(symbol_target(p, index.file(p)?.lang, s))).collect())
}

/// Where the XML files write the class `name` declared on `line` of
/// `declaration`, alone or as the outer class of another: at its own name.
/// `open` holds the editors' texts.
pub fn usages(index: &ProjectIndex, root: &Path, declaration: &str, line: u32, name: &str, open: &HashMap<String, String>) -> Vec<Usage> {
    let stdout = super::word_search::search(root, &[name], false, super::word_search::Print::Files, &["xml"]);
    let mut files: Vec<&str> = stdout.lines().filter(|p| !open.contains_key(*p)).chain(open.keys().map(String::as_str)).filter(|p| xml_classes::reads(p)).collect();
    files.sort_unstable();
    let mut packages = HashMap::new();
    let mut out = Vec::new();
    for path in files {
        let Some(text) = open.get(path).cloned().or_else(|| std::fs::read_to_string(root.join(path)).ok()) else { continue };
        for range in xml_classes::class_names(path, &text) {
            let written = &text[range.clone()];
            let mut from = 0;
            for segment in written.split(['.', '$']) {
                let at = from;
                from += segment.len() + 1;
                if segment != name {
                    continue;
                }
                let named = declarations(index, path, &written[..at + segment.len()], &mut packages);
                if named.iter().any(|(p, s)| *p == declaration && s.line == line) {
                    let (line, col) = position(&text, range.start + at);
                    let shown = text.lines().nth(line as usize).unwrap_or_default().trim().to_owned();
                    out.push(Usage { path: path.to_owned(), line, col, text: shown, group: GROUP.into() });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    #[test]
    fn xml_names_go_to_their_class_and_are_its_usages() {
        let app = "package com.example.ui\n\nclass MainActivity\n";
        let lib = "package com.other\n\nclass MainActivity\n";
        let view = "package com.example.ui;\npublic class Panel {\n  public static class Row {}\n}\n";
        let manifest = "<manifest>\n  <application>\n    <activity android:name=\".ui.MainActivity\"/>\n  </application>\n</manifest>\n";
        let layout = "<com.example.ui.Panel tools:context=\"com.example.ui.MainActivity\">\n  <view class=\"com.example.ui.Panel$Row\"/>\n</com.example.ui.Panel>\n";
        let (dir, index) = project(&[
            ("app/src/main/java/com/example/ui/MainActivity.kt", app),
            ("app/src/main/java/com/example/ui/Panel.java", view),
            ("lib/src/main/java/com/other/MainActivity.kt", lib),
            ("app/src/main/AndroidManifest.xml", manifest),
            ("app/src/main/res/layout/main.xml", layout),
        ]);
        let to = |path: &str, text: &str, on: &str| targets(&index, path, text, text.find(on).unwrap()).unwrap().into_iter().map(|t| (t.path.rsplit('/').next().unwrap().to_owned(), t.line)).collect::<Vec<_>>();
        assert_eq!(to("app/src/main/AndroidManifest.xml", manifest, "MainActivity"), [("MainActivity.kt".to_owned(), 2)]);
        assert_eq!(to("app/src/main/res/layout/main.xml", layout, "Panel$Row"), [("Panel.java".to_owned(), 2)]);
        assert!(targets(&index, "app/src/main/AndroidManifest.xml", manifest, 0).is_none());

        let found = |declaration: &str, line, name| usages(&index, &dir, declaration, line, name, &HashMap::new()).into_iter().map(|u| (u.path.rsplit('/').next().unwrap().to_owned(), u.line, u.col)).collect::<Vec<_>>();
        let activity = found("app/src/main/java/com/example/ui/MainActivity.kt", 2, "MainActivity");
        assert_eq!(activity, [("AndroidManifest.xml".to_owned(), 2, 32), ("main.xml".to_owned(), 0, 52)]);
        // The outer class in a nested one's name too.
        assert_eq!(found("app/src/main/java/com/example/ui/Panel.java", 1, "Panel").len(), 3);
        assert!(found("lib/src/main/java/com/other/MainActivity.kt", 2, "MainActivity").is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
