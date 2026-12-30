//! Refactor › Rename on an Android resource (`R.string.title`,
//! `@drawable/ic`, a values declaration or the resource's file): every
//! folder's declaration, its files and every reference, as Android Studio
//! renames them. Renaming only one side would leave the other naming
//! nothing.

use std::path::Path;

use regex::Regex;

use super::nav::position;
use super::service::RenameTarget;
use super::text_search::{SearchContext, TextQuery};
use crate::domain::android_resources::{Declaration, ResourceRef, file_resource, usage_pattern, values_folder};
use crate::domain::rename::Occurrence;

/// The `R` classes renamed here. Styles and attributes are written other
/// ways too (`Theme.App`). An id's view binding fields (`binding.titleText`)
/// are renamed along by the caller.
const KINDS: [&str; 20] = ["string", "color", "dimen", "bool", "integer", "fraction", "array", "plurals", "drawable", "mipmap", "layout", "menu", "raw", "xml", "anim", "animator", "font", "navigation", "transition", "id"];

pub(super) fn target(root: &Path, r: &ResourceRef, declarations: &[Declaration]) -> Result<RenameTarget, String> {
    let unsupported = || format!("Cannot perform refactoring.\nRenaming {} resources isn't supported yet.", r.kind);
    if !KINDS.contains(&&*r.kind) {
        return Err(unsupported());
    }
    let mut occurrences = Vec::new();
    let occurrence = |path: &str, text: &str, at: usize| {
        let (line, col) = position(text, at);
        let line_text = text.lines().nth(line as usize).unwrap_or_default().trim().to_owned();
        Occurrence { path: path.to_owned(), line, col, text: line_text, code: true, other: None }
    };
    // A file is renamed with the references; it has no name to edit.
    for d in declarations.iter().filter(|d| file_resource(&d.path).is_none()) {
        let text = values_folder(&d.path).and_then(|_| std::fs::read_to_string(root.join(&*d.path)).ok()).ok_or_else(unsupported)?;
        // The declaration's column counts characters.
        let start: usize = text.split_inclusive('\n').take(d.line as usize).map(str::len).sum();
        let line = text[start..].lines().next().unwrap_or_default();
        let at = line.char_indices().nth(d.col as usize).map(|(i, _)| start + i).filter(|&at| text[at..].starts_with(&*r.name));
        // Written with dots (`a.b` is `R.string.a_b`): the references differ.
        let at = at.ok_or_else(|| format!("Cannot perform refactoring.\nRenaming '{}', written with '.' or '-', isn't supported yet.", r.name))?;
        occurrences.push(occurrence(&d.path, &text, at));
    }
    let mut pattern = usage_pattern(r);
    if &*r.kind == "id" {
        // A ConstraintLayout group lists ids by name.
        pattern = format!(r#"{pattern}|constraint_referenced_ids\s*=\s*"[^"]*\b{}\b"#, regex::escape(&r.name));
    }
    let query = TextQuery { text: pattern.clone(), case_sensitive: true, whole_words: false, regex: true, mask: None, context: SearchContext::Anywhere };
    let re = Regex::new(&pattern).map_err(|e| e.to_string())?;
    let files = super::store::list_files(root);
    let limit = 5000;
    let found = super::text_search::search(root, &files, &query, &re, limit, &std::sync::atomic::AtomicBool::new(false));
    if found.matches.len() >= limit {
        return Err(format!("Cannot perform refactoring.\n'{}' has too many usages.", r.name));
    }
    let mut paths: Vec<&str> = found.matches.iter().map(|m| m.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        for m in re.find_iter(&text) {
            // The name ends the match (`R.string.x`, `@string/x`).
            if let Some(at) = m.as_str().rfind(&*r.name) {
                occurrences.push(occurrence(path, &text, m.start() + at));
            }
        }
    }
    occurrences.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
    occurrences.dedup_by(|a, b| (&a.path, a.line, a.col) == (&b.path, b.line, b.col));
    // An id is declared in layouts, which aren't named after it.
    let declaration = declarations.first().filter(|_| &*r.kind != "id").map(|d| d.path.to_string()).unwrap_or_default();
    Ok(RenameTarget { name: r.name.to_string(), kind: format!("{} resource", r.kind), declaration, occurrences })
}

/// What renaming a resource of `kind` to `new`, which `taken` declares,
/// collides with. A layout may use the ids of others, so an id collides only
/// in a file that declares the old one (`own`) too.
pub(super) fn conflicts<'a>(kind: &str, new: &str, own: impl Iterator<Item = &'a Declaration>, mut taken: impl Iterator<Item = &'a Declaration>) -> Vec<String> {
    let found = if kind == "id" {
        let own: Vec<&str> = own.map(|d| &*d.path).collect();
        taken.find(|d| own.contains(&&*d.path))
    } else {
        taken.next()
    };
    let Some(found) = found else { return Vec::new() };
    let mut what = kind.to_owned();
    what[..1].make_ascii_uppercase();
    let file = found.path.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/");
    let what = if kind == "id" { "Id".to_owned() } else { format!("{what} resource") };
    vec![format!("{what} '{new}' is already declared in {file}")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(path: &str, name: &str, line: u32, col: u32) -> Declaration {
        Declaration { resource: ResourceRef::new("string", name), path: path.into(), folder: "values".into(), line, col, value: None }
    }

    #[test]
    fn renames_every_declaration_and_reference() {
        let dir = std::env::temp_dir().join(format!("junction-resource-rename-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        write("app/src/main/res/values/strings.xml", "<resources>\n    <string name=\"title\">T</string>\n    <string name=\"title_long\">L</string>\n</resources>\n");
        write("app/src/main/res/values-de/strings.xml", "<resources>\n  <string name=\"title\">Ü</string>\n</resources>\n");
        write("app/src/main/res/layout/a.xml", "<TextView android:text=\"@string/title\" android:hint=\"@string/title_long\" />\n");
        write("app/src/main/java/A.kt", "val a = listOf(R.string.title, R.string.title, R.string.title_long, R.color.title)\n");
        let declarations = [declared("app/src/main/res/values/strings.xml", "title", 1, 18), declared("app/src/main/res/values-de/strings.xml", "title", 1, 16)];
        let found = target(&dir, &ResourceRef::new("string", "title"), &declarations).unwrap();
        let at: Vec<(&str, u32, u32)> = found.occurrences.iter().map(|o| (o.path.rsplit("main/").next().unwrap(), o.line, o.col)).collect();
        assert_eq!(at, [("java/A.kt", 0, 24), ("java/A.kt", 0, 40), ("res/layout/a.xml", 0, 32), ("res/values-de/strings.xml", 1, 16), ("res/values/strings.xml", 1, 18)]);
        assert_eq!((found.kind.as_str(), found.name.as_str()), ("string resource", "title"));
        // Other kinds, and a name written with dots, aren't renamed by halves.
        assert!(target(&dir, &ResourceRef::new("style", "title"), &declarations).is_err());
        write("app/src/main/res/values/dotted.xml", "<resources>\n    <string name=\"a.b\">T</string>\n</resources>\n");
        assert!(target(&dir, &ResourceRef::new("string", "a.b"), &[declared("app/src/main/res/values/dotted.xml", "a.b", 1, 18)]).is_err());
        // An id: its `@+id` declarations, references and code.
        write("app/src/main/res/layout/c.xml", "<a android:id=\"@+id/go_on\" />\n<b android:labelFor=\"@id/go_on\" app:constraint_referenced_ids=\"back, go_on\" />\n");
        write("app/src/main/java/C.kt", "val v = findViewById<View>(R.id.go_on)\n");
        let found = target(&dir, &ResourceRef::new("id", "go_on"), &[declared("app/src/main/res/layout/c.xml", "go_on", 0, 20)]).unwrap();
        let at: Vec<(&str, u32, u32)> = found.occurrences.iter().map(|o| (o.path.rsplit("main/").next().unwrap(), o.line, o.col)).collect();
        assert_eq!(at, [("java/C.kt", 0, 32), ("res/layout/c.xml", 0, 20), ("res/layout/c.xml", 1, 25), ("res/layout/c.xml", 1, 69)]);
        assert_eq!(found.declaration, "");
        // A file resource: its references; the files aren't edited.
        write("app/src/main/res/layout/b.xml", "<ImageView android:src=\"@drawable/ic\" tools:x=\"@drawable/ic_two\" />\n");
        write("app/src/main/java/B.kt", "val icon = R.drawable.ic\n");
        let file = Declaration { resource: ResourceRef::new("drawable", "ic"), path: "app/src/main/res/drawable/ic.xml".into(), folder: "drawable".into(), line: 0, col: 0, value: None };
        let found = target(&dir, &ResourceRef::new("drawable", "ic"), &[file]).unwrap();
        let at: Vec<(&str, u32)> = found.occurrences.iter().map(|o| (o.path.rsplit("main/").next().unwrap(), o.col)).collect();
        assert_eq!(at, [("java/B.kt", 22), ("res/layout/b.xml", 34)]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_name_taken_by_another_resource_conflicts() {
        let strings = [declared("app/src/main/res/values/strings.xml", "b", 1, 0)];
        assert_eq!(conflicts("string", "b", std::iter::empty(), strings.iter()), ["String resource 'b' is already declared in values/strings.xml"]);
        assert!(conflicts("string", "c", std::iter::empty(), std::iter::empty()).is_empty());
        let (one, two) = (declared("res/layout/a.xml", "x", 1, 0), declared("res/layout/b.xml", "y", 1, 0));
        // Another layout's id may be taken; the same layout's may not.
        assert!(conflicts("id", "y", [&one].into_iter(), [&two].into_iter()).is_empty());
        assert_eq!(conflicts("id", "x", [&one].into_iter(), [&one].into_iter()), ["Id 'x' is already declared in layout/a.xml"]);
    }
}
