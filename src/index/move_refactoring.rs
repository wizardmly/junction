//! Refactor › Move of Java and Kotlin files and package folders, as Android
//! Studio's: which names change, what to search the usages of, and the
//! files' new texts.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

use super::lang::Lang;
use super::nav::Usage;
use super::package_rename::NAMESPACE;
use super::symbols::SymbolKind;
use crate::domain::imports::{ImportStyle, header};
use crate::domain::move_code::{add_imports, drop_imports, folder_package, qualified, requalify, requalify_relative, set_package};
use crate::domain::rename::offset_of;

/// A declaration whose uses decide which files need it imported.
pub struct Search {
    pub path: String,
    pub text: String,
    pub offset: usize,
    line: u32,
    /// What to import where it's used.
    import: String,
    /// An extension: its uses follow a receiver's dot.
    extension: bool,
    /// Only these files matter (moved files leaving its package).
    only: Option<BTreeSet<String>>,
}

#[derive(Default)]
pub struct Plan {
    /// Every file that moves: (from, to).
    pub moves: Vec<(String, String)>,
    pub searches: Vec<Search>,
    /// Moved code changing package, by old path: (old, new).
    packages: BTreeMap<String, (String, String)>,
    /// Qualified names, old → new.
    renames: BTreeMap<String, String>,
    /// Imports to add, by file (old path).
    needs: BTreeMap<String, BTreeSet<String>>,
    files: Vec<String>,
}

fn code(path: &str) -> Option<Lang> {
    match path.rsplit('.').next() {
        Some("kt") => Some(Lang::Kotlin),
        Some("java") => Some(Lang::Java),
        _ => None,
    }
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The top-level declarations of a file: (name, line, offset, is a
/// function or property, is an extension).
pub(super) fn top_level(lang: Lang, text: &str) -> Vec<(String, u32, usize, bool, bool)> {
    super::symbols::extract(lang, text)
        .into_iter()
        .filter(|s| s.container.is_none())
        .filter_map(|s| {
            let offset = offset_of(text, s.line, s.col)?;
            let callable = matches!(s.kind, SymbolKind::Function | SymbolKind::Method | SymbolKind::Property | SymbolKind::Constant | SymbolKind::Variable | SymbolKind::Field);
            let extension = callable && text[..offset].trim_end_matches('`').ends_with('.');
            Some((s.name, s.line, offset, callable, extension))
        })
        .collect()
}

/// A line of code (not an import, package statement or comment) naming
/// `name` on its own.
pub(super) fn mentions(text: &str, name: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    text.lines()
        .filter(|l| !["import ", "package ", "//", "*", "/*"].iter().any(|p| l.trim_start().starts_with(p)))
        .any(|l| l.match_indices(name).any(|(at, _)| !l[..at].ends_with(|c| ident(c) || c == '.') && !l[at + name.len()..].starts_with(ident)))
}

/// Each module's (folder, namespace).
pub fn namespaces(root: &Path, files: &[String]) -> Vec<(String, String)> {
    let Ok(namespace) = Regex::new(NAMESPACE) else { return Vec::new() };
    files
        .iter()
        .filter(|f| f.ends_with("build.gradle") || f.ends_with("build.gradle.kts"))
        .filter_map(|f| {
            let text = std::fs::read_to_string(root.join(f)).ok()?;
            Some((folder(f).to_owned(), namespace.captures(&text)?[1].to_owned()))
        })
        .collect()
}

pub(super) fn namespace_of<'a>(namespaces: &'a [(String, String)], path: &str) -> Option<&'a str> {
    let inside = |module: &str| module.is_empty() || path.strip_prefix(module).is_some_and(|r| r.starts_with('/'));
    namespaces.iter().filter(|(module, _)| inside(module)).max_by_key(|(module, _)| module.len()).map(|(_, n)| n.as_str())
}

/// Plans moving `moves` (files or folders, from → to).
pub fn plan(root: &Path, files: Vec<String>, moves: &[(String, String)]) -> Plan {
    let mut plan = Plan::default();
    for (from, to) in moves {
        if root.join(from).is_dir() {
            let inside = format!("{from}/");
            plan.moves.extend(files.iter().filter_map(|f| f.strip_prefix(&inside).map(|rest| (f.clone(), format!("{to}/{rest}")))));
        } else {
            plan.moves.push((from.clone(), to.clone()));
        }
    }
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap_or_default();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for (from, to) in &plan.moves {
        if code(from).is_none() || folder_package(folder(from)).is_none() {
            continue;
        }
        let Some(new) = folder_package(folder(to)) else { continue };
        let text = read(from);
        let old = header(&text).package;
        if old != new {
            plan.packages.insert(from.clone(), (old, new));
            texts.insert(from.clone(), text);
        }
    }
    let namespaces = namespaces(root, &files);
    // Where each old package's moved files go.
    let mut targets: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (from, (old, new)) in &plan.packages {
        let text = &texts[from];
        let lang = code(from).unwrap_or(Lang::Kotlin);
        targets.entry(old).or_default().insert(new);
        let declared = top_level(lang, text);
        for (name, line, offset, _, extension) in &declared {
            let (was, is) = (qualified(old, name), qualified(new, name));
            plan.searches.push(Search { path: from.clone(), text: text.clone(), offset: *offset, line: *line, import: is.clone(), extension: *extension, only: None });
            plan.renames.insert(was, is);
        }
        // Java sees a Kotlin file's functions and properties in its facade class.
        if lang == Lang::Kotlin && declared.iter().any(|d| d.3) {
            let jvm_name = text.split_once("@file:JvmName(\"").and_then(|(_, rest)| rest.split_once('"')).map(|(name, _)| name.to_owned());
            let stem = from.rsplit('/').next().and_then(|f| f.strip_suffix(".kt")).unwrap_or_default();
            let facade = jvm_name.unwrap_or_else(|| {
                let mut chars = stem.chars();
                chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>() + "Kt").unwrap_or_default()
            });
            plan.renames.insert(qualified(old, &facade), qualified(new, &facade));
            for java in files.iter().filter(|f| f.ends_with(".java")) {
                let source = read(java);
                if mentions(&source, &facade) {
                    plan.needs.entry(java.clone()).or_default().insert(qualified(new, &facade));
                }
            }
        }
        // `R` and `BuildConfig` need no import in the namespace's own package.
        if namespace_of(&namespaces, from) == Some(old.as_str()) {
            for generated in ["R", "BuildConfig"] {
                if mentions(text, generated) {
                    plan.needs.entry(from.clone()).or_default().insert(qualified(old, generated));
                }
            }
        }
    }
    // What the moved files use of the package they leave.
    for old in targets.keys().filter(|p| !p.is_empty()) {
        let leaving: BTreeSet<String> = plan.packages.iter().filter(|(_, (o, _))| o == old).map(|(f, _)| f.clone()).collect();
        for path in files.iter().filter(|f| !plan.packages.contains_key(*f) && folder_package(folder(f)).as_deref() == Some(*old)) {
            let Some(lang) = code(path) else { continue };
            let text = read(path);
            for (name, line, offset, _, extension) in top_level(lang, &text) {
                let using: BTreeSet<String> = leaving.iter().filter(|f| texts[*f].contains(&name)).cloned().collect();
                if !using.is_empty() {
                    plan.searches.push(Search { path: path.clone(), text: text.clone(), offset, line, import: qualified(old, &name), extension, only: Some(using) });
                }
            }
        }
    }
    // A package left empty: its `.*` imports follow.
    for (old, new) in &targets {
        let stays = files.iter().any(|f| code(f).is_some() && !plan.packages.contains_key(f) && folder_package(folder(f)).as_deref() == Some(*old));
        if let [only] = new.iter().collect::<Vec<_>>()[..]
            && !stays
            && !old.is_empty()
            && !only.is_empty()
        {
            plan.renames.insert(format!("{old}.*"), format!("{only}.*"));
        }
    }
    plan.files = files;
    plan
}

/// Requalifies `renames` (old → new qualified names) and adds the imports
/// of `needs` (by file) across `files`, their packages unchanged.
pub(super) fn rewrite(root: &Path, files: Vec<String>, renames: BTreeMap<String, String>, needs: BTreeMap<String, BTreeSet<String>>) -> Vec<(String, String, String)> {
    edits(root, Plan { files, renames, needs, ..Default::default() }, Vec::new())
}

/// The files' new texts, given each search's usages: (path before the
/// move, old text, new text).
pub fn edits(root: &Path, mut plan: Plan, usages: Vec<Vec<Usage>>) -> Vec<(String, String, String)> {
    let mut texts: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (search, found) in plan.searches.iter().zip(usages) {
        for u in found {
            if code(&u.path).is_none() || u.path == search.path && u.line == search.line {
                continue;
            }
            if search.only.as_ref().is_some_and(|only| !only.contains(&u.path)) {
                continue;
            }
            let Some(text) = texts.entry(u.path.clone()).or_insert_with(|| std::fs::read_to_string(root.join(&u.path)).ok()) else { continue };
            let line = text.lines().nth(u.line as usize).unwrap_or_default().trim_start();
            if ["import ", "package ", "//", "*", "/*"].iter().any(|p| line.starts_with(p)) {
                continue;
            }
            let qualified_use = offset_of(text, u.line, u.col).is_some_and(|at| text[..at].trim_end_matches('`').ends_with('.'));
            if qualified_use && !search.extension {
                continue;
            }
            plan.needs.entry(u.path.clone()).or_default().insert(search.import.clone());
        }
    }
    let namespaces = namespaces(root, &plan.files);
    let simple: BTreeSet<&str> = plan.renames.keys().filter_map(|q| q.rsplit('.').next()).filter(|n| *n != "*").collect();
    let new_names: BTreeSet<&str> = plan.renames.values().map(String::as_str).collect();
    let mut out = Vec::new();
    for path in &plan.files {
        let moved = plan.packages.get(path);
        let needs = plan.needs.get(path);
        if !["kt", "java", "kts", "gradle", "xml", "pro", "properties"].iter().any(|e| path.rsplit('.').next() == Some(*e)) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        if moved.is_none() && needs.is_none() && !simple.iter().any(|n| text.contains(n)) && !plan.renames.keys().any(|q| text.contains(q)) {
            continue;
        }
        let mut new = requalify(&text, &plan.renames);
        if path.ends_with(".xml")
            && let Some(namespace) = namespace_of(&namespaces, path)
        {
            new = requalify_relative(&new, namespace, &plan.renames, path.ends_with("AndroidManifest.xml"));
        }
        if let Some(lang) = code(path) {
            let package = match moved {
                Some((_, to)) => {
                    new = set_package(&new, lang == Lang::Kotlin, to);
                    to.clone()
                }
                None => header(&new).package,
            };
            // Imports of its own package are redundant now.
            new = drop_imports(&new, |q| q.rsplit_once('.').is_some_and(|(p, _)| p == package) && (moved.is_some() || new_names.contains(q)));
            if let Some(needs) = needs {
                let style = if lang == Lang::Kotlin { ImportStyle::Kotlin } else { ImportStyle::Java };
                new = add_imports(&new, style, &package, needs.iter().cloned());
            }
        }
        if new != text {
            out.push((path.clone(), text, new));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_and_writes_a_move() {
        let dir = std::env::temp_dir().join(format!("junction-move-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        let page = "app/src/main/java/a/app/Page.kt";
        let files = ["app/build.gradle.kts", page, "app/src/main/java/a/app/Near.kt", "app/src/main/java/a/app/home/Home.kt", "app/src/main/AndroidManifest.xml"];
        write(files[0], "android {\n    namespace = \"a.app\"\n}\n");
        write(page, "package a.app\n\nclass Page {\n    val n = Near()\n    val i = R.string.x\n}\n\nfun String.shout() = this\n");
        write(files[2], "package a.app\n\nclass Near {\n    val p = Page()\n    val s = \"\".shout()\n}\n");
        write(files[3], "package a.app.home\n\nimport a.app.Page\n\nval h = Page()\n");
        write(files[4], "<activity android:name=\".Page\" />\n");
        let plan = plan(&dir, files.map(String::from).into(), &[(page.into(), "app/src/main/java/a/app/home/Page.kt".into())]);
        let found: Vec<(&str, bool)> = plan.searches.iter().map(|s| (s.import.as_str(), s.extension)).collect();
        assert_eq!(found, [("a.app.home.Page", false), ("a.app.home.shout", true), ("a.app.Near", false)]);
        let at = |path: &str, line: u32, col: u32| Usage { path: path.into(), line, col, text: String::new(), group: String::new() };
        let usages = vec![vec![at(files[2], 3, 12), at(files[3], 4, 8)], vec![at(files[2], 4, 15)], vec![at(page, 3, 12), at(files[2], 2, 6)]];
        let edits = edits(&dir, plan, usages);
        let new = |path: &str| edits.iter().find(|e| e.0 == path).map(|e| e.2.as_str()).unwrap_or_default();
        assert_eq!(new(page), "package a.app.home\n\nimport a.app.Near\nimport a.app.R\n\nclass Page {\n    val n = Near()\n    val i = R.string.x\n}\n\nfun String.shout() = this\n");
        assert_eq!(new(files[2]), "package a.app\n\nimport a.app.home.Page\nimport a.app.home.shout\n\nclass Near {\n    val p = Page()\n    val s = \"\".shout()\n}\n");
        assert_eq!(new(files[3]), "package a.app.home\n\nval h = Page()\n");
        assert_eq!(new(files[4]), "<activity android:name=\".home.Page\" />\n");
        std::fs::remove_dir_all(dir).ok();
    }
}
