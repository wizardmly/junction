//! Refactor › Move (F6) of Kotlin top-level declarations into another
//! file, as Android Studio's `K2MoveDeclarationsRefactoringProcessor`: the
//! declarations go with their comments and annotations, both files'
//! imports follow, uses elsewhere are re-imported, and uses of what stays
//! private on the other side are conflicts.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use regex::Regex;
use tree_sitter::Node;

use super::extract_method::children;
use super::lang::Lang;
use super::move_refactoring::{mentions, namespace_of, namespaces, rewrite, top_level};
use super::nav::Usage;
use super::symbols;
use crate::domain::imports::{ImportStyle, header, import_edit};
use crate::domain::move_code::{add_imports, drop_imports, folder_package, qualified, requalify};
use crate::domain::rename::offset_of;

/// A top-level declaration of a Kotlin file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    /// "Class", "Function", "Property"…
    pub kind: &'static str,
    /// The name's offset.
    pub offset: usize,
    /// Its whole lines, with the comments and annotations above it.
    pub range: Range<usize>,
    pub private: bool,
    line: u32,
    extension: bool,
}

impl Declaration {
    /// "fun greet", "class Page".
    pub fn label(&self) -> String {
        let keyword = match self.kind {
            "Function" => "fun",
            "Property" => "val",
            "Interface" => "interface",
            "Object" => "object",
            "Type alias" => "typealias",
            _ => "class",
        };
        format!("{keyword} {}", self.name)
    }

    /// "Function 'greet'", as a conflict names it.
    fn described(&self) -> String {
        format!("{} '{}'", self.kind, self.name)
    }

    /// Seen by Java in the file's facade class.
    fn callable(&self) -> bool {
        matches!(self.kind, "Function" | "Property")
    }
}

/// The file `name` in `package`'s folder: beside `source` when that is its
/// package, else under the source root `source` is in.
pub fn target_file(source: &str, source_package: &str, package: &str, name: &str) -> String {
    let dir = folder(source);
    let parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    let old: Vec<&str> = source_package.split('.').filter(|p| !p.is_empty()).collect();
    let mut out: Vec<&str> = if package == source_package {
        parts
    } else {
        let root = if !old.is_empty() && parts.ends_with(&old) {
            parts.len() - old.len()
        } else {
            parts.iter().rposition(|p| *p == "java" || *p == "kotlin").map_or(parts.len(), |i| i + 1)
        };
        parts[..root].iter().copied().chain(package.split('.').filter(|p| !p.is_empty())).collect()
    };
    out.push(name);
    out.join("/")
}

/// The root node holding `offset`, with the comments above it and a
/// property's accessors below it.
fn node_range(root: Node, text: &str, offset: usize) -> Option<Range<usize>> {
    let nodes = children(root);
    let at = nodes.iter().position(|n| n.start_byte() <= offset && offset < n.end_byte())?;
    if nodes[at].is_error() {
        return None;
    }
    let (mut first, mut last) = (at, at);
    let attached = |before: &Node, after: &Node| text[before.end_byte()..after.start_byte()].matches('\n').count() <= 1;
    while first > 0 && (nodes[first - 1].kind().contains("comment") || nodes[first - 1].kind().contains("annotation")) && attached(&nodes[first - 1], &nodes[first]) {
        // Not the end of the declaration above's line.
        let line = text[..nodes[first - 1].start_byte()].rsplit('\n').next().unwrap_or_default();
        if !line.trim().is_empty() {
            break;
        }
        first -= 1;
    }
    while last + 1 < nodes.len() && matches!(nodes[last + 1].kind(), "getter" | "setter") {
        last += 1;
    }
    Some(nodes[first].start_byte()..nodes[last].end_byte())
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
}

/// The file's top-level declarations, in the order they're written.
pub fn declarations(text: &str) -> Vec<Declaration> {
    let tree = symbols::parse(Lang::Kotlin, text);
    let keyword = Regex::new(r"\b(class|interface|object|fun|val|var|typealias)\b").ok();
    let private = Regex::new(r"\bprivate\b").ok();
    let mut out: Vec<Declaration> = symbols::extract(Lang::Kotlin, text)
        .into_iter()
        .filter(|s| s.container.is_none())
        .filter_map(|s| {
            let offset = offset_of(text, s.line, s.col)?;
            let lines = line_start(text, offset)..line_end(text, offset_of(text, s.end_line, 0).unwrap_or(offset).max(offset));
            let range = tree
                .as_ref()
                .and_then(|t| node_range(t.root_node(), text, offset))
                // A broken parse swallows what follows: the lines then.
                .filter(|r| text[..r.end].matches('\n').count() <= s.end_line as usize + 2)
                .map_or(lines.clone(), |r| line_start(text, r.start)..line_end(text, r.end.saturating_sub(1).max(r.start)));
            let head = &text[range.start..offset];
            let word = keyword.as_ref().and_then(|k| k.find_iter(head).last()).map_or("", |m| m.as_str());
            let kind = match word {
                "fun" if head.trim_end().ends_with("fun interface") => "Interface",
                "fun" => "Function",
                "val" | "var" => "Property",
                "interface" => "Interface",
                "object" => "Object",
                "typealias" => "Type alias",
                "class" => "Class",
                _ => return None,
            };
            let extension = matches!(kind, "Function" | "Property") && text[..offset].trim_end_matches('`').ends_with('.');
            let private = private.as_ref().is_some_and(|p| p.is_match(head.rsplit('\n').next().unwrap_or_default()));
            Some(Declaration { name: s.name, kind, offset, range, private, line: s.line, extension })
        })
        .collect();
    out.sort_by_key(|d| d.offset);
    out.dedup_by_key(|d| d.offset);
    out
}

/// The declaration the caret at `offset` is on or in.
pub fn declaration_at(declarations: &[Declaration], offset: usize) -> Option<usize> {
    declarations.iter().position(|d| d.range.contains(&offset))
}

/// What F6 asks for.
#[derive(Clone)]
pub struct Request {
    pub path: String,
    pub text: String,
    /// The moved ones, by their place in [`declarations`].
    pub picked: Vec<usize>,
    /// The file they go to, project-relative.
    pub target: String,
    /// Its package.
    pub package: String,
}

/// A declaration whose uses decide an import or a conflict.
pub struct Search {
    pub path: String,
    pub text: String,
    pub offset: usize,
    declaration: Declaration,
    moved: bool,
}

/// The move's changes.
#[derive(Default, Debug)]
pub struct Moved {
    /// (path, text before, text after); a new file's "before" is empty, a
    /// deleted one's "after".
    pub edits: Vec<(String, String, String)>,
    pub created: Vec<String>,
    pub deleted: Vec<String>,
    /// "Problems Detected".
    pub conflicts: Vec<String>,
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The text of the moved declarations, a blank line between them.
fn moved_text(request: &Request, all: &[Declaration]) -> String {
    let blocks: Vec<&str> = request.picked.iter().filter_map(|i| all.get(*i)).map(|d| request.text[d.range.clone()].trim_end()).collect();
    blocks.join("\n\n") + "\n"
}

/// The searches [`edits`] needs: the file's declarations, and those of the
/// package's other files the moved code names.
pub fn searches(root: &Path, files: &[String], request: &Request) -> Vec<Search> {
    let all = declarations(&request.text);
    let old = header(&request.text).package;
    let moved = moved_text(request, &all);
    let mut out: Vec<Search> = all
        .iter()
        .enumerate()
        .map(|(i, d)| Search { path: request.path.clone(), text: request.text.clone(), offset: d.offset, declaration: d.clone(), moved: request.picked.contains(&i) })
        // A staying one matters when the moved code names it.
        .filter(|s| s.moved || mentions(&moved, &s.declaration.name) || moved.contains(&format!(".{}", s.declaration.name)))
        .collect();
    if old != request.package {
        for path in files.iter().filter(|f| **f != request.path && (f.ends_with(".kt") || f.ends_with(".java")) && folder_package(folder(f)).as_deref() == Some(&old)) {
            let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
            let lang = if path.ends_with(".java") { Lang::Java } else { Lang::Kotlin };
            for (name, line, offset, callable, extension) in top_level(lang, &text) {
                if moved.contains(&name) {
                    let declaration = Declaration { name, kind: if callable { "Function" } else { "Class" }, offset, range: 0..0, private: false, line, extension };
                    out.push(Search { path: path.clone(), text: text.clone(), offset, declaration, moved: false });
                }
            }
        }
    }
    out
}

/// The import lines of `text`, with the name each one brings in ("*" for a
/// wildcard) and what it imports.
fn import_lines(text: &str) -> Vec<(&str, String, String)> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("import ")?.trim_end_matches(';').replace('`', "");
            let (qualified, alias) = rest.split_once(" as ").map_or((rest.trim().to_owned(), None), |(q, a)| (q.trim().to_owned(), Some(a.trim().to_owned())));
            let name = alias.unwrap_or_else(|| qualified.rsplit('.').next().unwrap_or_default().to_owned());
            Some((line.trim(), name, qualified))
        })
        .collect()
}

/// Whether the code (not the imports) of `text` names `name`, after a dot
/// too (an extension's use).
fn names(text: &str, name: &str) -> bool {
    mentions(text, name) || text.lines().filter(|l| !l.trim_start().starts_with("import ")).any(|l| l.contains(&format!(".{name}")))
}

/// The file without the declarations: no more than one blank line where
/// they were.
fn without(text: &str, ranges: &[Range<usize>]) -> String {
    let mut out = text.to_owned();
    let mut ranges: Vec<&Range<usize>> = ranges.iter().collect();
    ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
    for range in ranges {
        let mut end = range.end;
        while out[end..].starts_with('\n') {
            end += 1;
        }
        out.replace_range(range.start..end, "");
    }
    format!("{}\n", out.trim_end())
}

/// The name Java calls a Kotlin file's functions and properties by.
fn facade(path: &str, text: &str) -> String {
    if let Some(name) = text.split_once("@file:JvmName(\"").and_then(|(_, rest)| rest.split_once('"')) {
        return name.0.to_owned();
    }
    let stem = path.rsplit('/').next().and_then(|f| f.strip_suffix(".kt")).unwrap_or_default();
    let mut chars = stem.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>() + "Kt").unwrap_or_default()
}

/// The move, given the usages of each of [`searches`]' declarations.
pub fn edits(root: &Path, files: Vec<String>, request: &Request, searches: &[Search], usages: Vec<Vec<Usage>>) -> Moved {
    let mut out = Moved::default();
    let all = declarations(&request.text);
    let picked: Vec<&Declaration> = request.picked.iter().filter_map(|i| all.get(*i)).collect();
    let (old, new) = (header(&request.text).package, request.package.clone());
    let source = &request.path;
    let existing = std::fs::read_to_string(root.join(&request.target)).ok();
    let moved_line = |line: u32| {
        let at = offset_of(&request.text, line, 0)?;
        picked.iter().find(|d| d.range.contains(&at)).copied()
    };

    let mut renames = BTreeMap::new();
    let mut needs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // What the moved code and the staying code need imported.
    let (mut to_target, mut to_source) = (BTreeSet::new(), BTreeSet::new());
    let mut conflicts = BTreeSet::new();
    for (search, found) in searches.iter().zip(usages) {
        let declaration = &search.declaration;
        let name = &declaration.name;
        if search.moved && old != new {
            renames.insert(qualified(&old, name), qualified(&new, name));
        }
        for u in found {
            if !(u.path.ends_with(".kt") || u.path.ends_with(".java")) || u.path == search.path && u.line == declaration.line {
                continue;
            }
            let read;
            let text = if u.path == *source {
                &request.text
            } else {
                read = std::fs::read_to_string(root.join(&u.path)).unwrap_or_default();
                &read
            };
            let line = text.lines().nth(u.line as usize).unwrap_or_default().trim_start();
            if ["import ", "package ", "//", "*", "/*"].iter().any(|p| line.starts_with(p)) {
                continue;
            }
            let dotted = offset_of(text, u.line, u.col).is_some_and(|at| text[..at].trim_end_matches('`').ends_with('.'));
            if dotted && !declaration.extension {
                continue;
            }
            let within = (u.path == *source).then(|| moved_line(u.line)).flatten();
            let stays = (u.path == *source && within.is_none()).then(|| all.iter().find(|d| offset_of(&request.text, u.line, 0).is_some_and(|at| d.range.contains(&at)))).flatten();
            if search.moved {
                match (within, u.path == *source) {
                    (Some(_), _) => {}
                    (None, true) => {
                        if declaration.private && *source != request.target {
                            let user = stays.map_or_else(|| source.clone(), |d| d.described());
                            conflicts.insert(format!("{user} uses private {} which will be inaccessible after move", declaration.described()));
                        }
                        if old != new {
                            to_source.insert(qualified(&new, name));
                        }
                    }
                    (None, false) if u.path != request.target => {
                        if old != new && header(text).package != new {
                            needs.entry(u.path.clone()).or_default().insert(qualified(&new, name));
                        }
                    }
                    (None, false) => {}
                }
            } else if let Some(user) = within {
                if declaration.private {
                    conflicts.insert(format!("{} uses private {} which will be inaccessible after move", user.described(), declaration.described()));
                } else if old != new {
                    to_target.insert(qualified(&old, name));
                }
            }
        }
    }

    // The target: the declarations at its end, with what they import.
    let moved = moved_text(request, &all);
    let mut target = match &existing {
        Some(text) => format!("{}\n\n{moved}", text.trim_end()),
        None if new.is_empty() => moved.clone(),
        None => format!("package {new}\n\n{moved}"),
    };
    target = requalify(&target, &renames);
    for (line, name, imported) in import_lines(&request.text) {
        if name != "*" && !names(&moved, &name) {
            continue;
        }
        let seen = header(&target);
        let package = imported.rsplit_once('.').map_or("", |(p, _)| p);
        let has = if name == "*" { seen.wildcards.iter().any(|w| w == package) } else { seen.imports.iter().any(|(n, _)| *n == name) };
        if has || package == new && !line.contains(" as ") {
            continue;
        }
        // As written: an alias keeps its `as`.
        let (at, added) = import_edit(ImportStyle::Kotlin, &target, &imported);
        target.insert_str(at, &added.replacen(&format!("import {imported}"), line, 1));
    }
    // `R` and `BuildConfig` need no import in the namespace's own package.
    let namespaces = namespaces(root, &files);
    if old != new && namespace_of(&namespaces, source) == Some(old.as_str()) {
        to_target.extend(["R", "BuildConfig"].into_iter().filter(|g| mentions(&moved, g)).map(|g| qualified(&old, g)));
    }
    target = add_imports(&target, ImportStyle::Kotlin, &new, to_target);
    // What it imported of the moved ones is its own now.
    target = drop_imports(&target, |q| renames.values().any(|v| v == q));

    // The source: without them, and without the imports only they used.
    let ranges: Vec<Range<usize>> = picked.iter().map(|d| d.range.clone()).collect();
    let mut rest = without(&request.text, &ranges);
    let unused: BTreeSet<String> = import_lines(&request.text).into_iter().filter(|(_, name, _)| name != "*" && names(&moved, name) && !names(&rest, name)).map(|(_, _, q)| q).collect();
    rest = drop_imports(&rest, |q| unused.contains(q));
    rest = requalify(&rest, &renames);
    rest = add_imports(&rest, ImportStyle::Kotlin, &old, to_source);

    // A name the target has already.
    if let Some(text) = &existing {
        let there = declarations(text);
        for d in &picked {
            if there.iter().any(|t| t.name == d.name && (t.kind != "Function" || d.kind != "Function" || signature(text, t) == signature(&request.text, d))) {
                conflicts.insert(format!("Following declarations would clash: to move {} and destination {}", d.label(), d.label()));
            }
        }
    }

    // Java calls the moved functions through the file's facade class.
    let callables: Vec<&str> = picked.iter().filter(|d| d.callable()).map(|d| d.name.as_str()).collect();
    let (was, is) = (facade(source, &request.text), facade(&request.target, existing.as_deref().unwrap_or_default()));
    let members: Vec<String> = callables
        .iter()
        .flat_map(|n| {
            let mut chars = n.chars();
            let capital = chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default();
            [n.to_string(), format!("get{capital}"), format!("set{capital}")]
        })
        .collect();
    for member in &members {
        renames.insert(format!("{}.{member}", qualified(&old, &was)), format!("{}.{member}", qualified(&new, &is)));
    }

    let others: Vec<String> = files.iter().filter(|f| **f != *source && **f != request.target).cloned().collect();
    let mut rewritten = rewrite(root, others.clone(), renames, needs);
    if !members.is_empty() && (was != is || old != new) {
        if let Ok(call) = Regex::new(&format!(r"\b{}\.({})\b", regex::escape(&was), members.iter().map(|m| regex::escape(m)).collect::<Vec<_>>().join("|"))) {
            for path in others.iter().filter(|f| f.ends_with(".java")) {
                let at = rewritten.iter().position(|e| e.0 == *path);
                let (before, text) = match at {
                    Some(i) => (rewritten[i].1.clone(), rewritten[i].2.clone()),
                    None => match std::fs::read_to_string(root.join(path)) {
                        Ok(text) => (text.clone(), text),
                        Err(_) => continue,
                    },
                };
                if !call.is_match(&text) {
                    continue;
                }
                let text = call.replace_all(&text, |c: &regex::Captures| format!("{is}.{}", &c[1])).into_owned();
                let text = add_imports(&text, ImportStyle::Java, &header(&text).package, [qualified(&new, &is)]);
                match at {
                    Some(i) => rewritten[i].2 = text,
                    None => rewritten.push((path.clone(), before, text)),
                }
            }
        }
    }

    match &existing {
        Some(text) => out.edits.push((request.target.clone(), text.clone(), target)),
        None => {
            out.created.push(request.target.clone());
            out.edits.push((request.target.clone(), String::new(), target));
        }
    }
    // A file left with no declarations goes, as IntelliJ's move does.
    if super::safe_delete::only_header(&rest) {
        out.deleted.push(source.clone());
        out.edits.push((source.clone(), request.text.clone(), String::new()));
    } else {
        out.edits.push((source.clone(), request.text.clone(), rest));
    }
    out.edits.extend(rewritten);
    out.conflicts = conflicts.into_iter().collect();
    out
}

/// A function's parameter list, to tell overloads apart.
fn signature(text: &str, declaration: &Declaration) -> String {
    let from = &text[declaration.offset..];
    let open = from.find('(').unwrap_or(0);
    let mut depth = 0;
    for (i, c) in from[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return from[open..open + i].chars().filter(|c| !c.is_whitespace()).collect();
                }
            }
            _ => {}
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "package a.app\n\nimport a.util.Log\nimport a.util.trim as clean\n\n/** The page. */\n@Deprecated(\n    \"x\",\n)\nclass Page {\n    val n = Near()\n}\n\n// Greets.\nfun greet(name: String) = Log.d(name.clean(), shout)\n\nval size: Int\n    get() = 1\n\nprivate const val shout = \"!\"\n";

    #[test]
    fn reads_the_top_level_declarations_with_what_is_above_them() {
        let all = declarations(PAGE);
        assert_eq!(all.iter().map(|d| (d.label(), d.private)).collect::<Vec<_>>(), [("class Page".to_owned(), false), ("fun greet".to_owned(), false), ("val size".to_owned(), false), ("val shout".to_owned(), true)]);
        assert!(PAGE[all[0].range.clone()].starts_with("/** The page. */\n@Deprecated("));
        assert!(PAGE[all[0].range.clone()].ends_with("}\n"));
        assert_eq!(&PAGE[all[1].range.clone()], "// Greets.\nfun greet(name: String) = Log.d(name.clean(), shout)\n");
        assert_eq!(&PAGE[all[2].range.clone()], "val size: Int\n    get() = 1\n");
        assert_eq!(declaration_at(&all, PAGE.find("Near").unwrap()), Some(0));
        assert_eq!(declaration_at(&all, PAGE.find("import").unwrap()), None);
    }

    #[test]
    fn the_new_file_goes_to_its_package_in_the_same_source_root() {
        let source = "app/src/main/java/a/app/Page.kt";
        assert_eq!(target_file(source, "a.app", "a.app", "G.kt"), "app/src/main/java/a/app/G.kt");
        assert_eq!(target_file(source, "a.app", "a.ui.home", "G.kt"), "app/src/main/java/a/ui/home/G.kt");
        // The folders don't follow the package.
        assert_eq!(target_file("app/src/main/kotlin/Page.kt", "a.app", "b", "G.kt"), "app/src/main/kotlin/b/G.kt");
        assert_eq!(target_file("Page.kt", "", "", "G.kt"), "G.kt");
    }

    fn project(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("junction-move-declarations-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        for (path, text) in files {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        dir
    }

    fn at(path: &str, text: &str, needle: &str) -> Usage {
        let offset = text.find(needle).unwrap();
        let line = text[..offset].matches('\n').count() as u32;
        let col = (offset - line_start(text, offset)) as u32;
        Usage { path: path.into(), line, col, text: String::new(), group: String::new() }
    }

    #[test]
    fn moves_a_function_to_a_new_file_in_another_package() {
        let page = "app/src/main/java/a/app/Page.kt";
        let near = "app/src/main/java/a/app/Near.kt";
        let call = "app/src/main/java/a/app/Call.java";
        let text = "package a.app\n\nimport a.util.Log\n\nclass Page {\n    fun f() = greet(Near())\n}\n\nfun greet(n: Near) = Log.d(n, Page())\n";
        let near_text = "package a.app\n\nclass Near {\n    val g = greet(this)\n}\n";
        let call_text = "package a.app;\n\nclass Call {\n    void f() { PageKt.greet(null); }\n}\n";
        let dir = project("new", &[(page, text), (near, near_text), (call, call_text)]);
        let files: Vec<String> = vec![page.into(), near.into(), call.into()];
        let target = "app/src/main/java/a/app/hi/Greet.kt";
        let request = Request { path: page.into(), text: text.into(), picked: vec![1], target: target.into(), package: "a.app.hi".into() };
        let found = searches(&dir, &files, &request);
        // greet, Page (used by it) and Near of the package it leaves.
        assert_eq!(found.iter().map(|s| s.declaration.name.as_str()).collect::<Vec<_>>(), ["Page", "greet", "Near"]);
        let usages = vec![
            vec![at(page, text, "Page())")],
            vec![at(page, text, "greet(Near"), at(near, near_text, "greet"), at(call, call_text, "greet")],
            vec![at(page, text, "Near) ="), at(page, text, "Near())")],
        ];
        let moved = edits(&dir, files, &request, &found, usages);
        assert!(moved.conflicts.is_empty(), "{:?}", moved.conflicts);
        assert_eq!(moved.created, [target]);
        let new = |path: &str| moved.edits.iter().find(|e| e.0 == path).map(|e| e.2.as_str()).unwrap_or_default();
        assert_eq!(new(target), "package a.app.hi\n\nimport a.app.Near\nimport a.app.Page\nimport a.util.Log\n\nfun greet(n: Near) = Log.d(n, Page())\n");
        assert_eq!(new(page), "package a.app\n\nimport a.app.hi.greet\n\nclass Page {\n    fun f() = greet(Near())\n}\n");
        assert_eq!(new(near), "package a.app\n\nimport a.app.hi.greet\n\nclass Near {\n    val g = greet(this)\n}\n");
        assert_eq!(new(call), "package a.app;\n\nimport a.app.hi.GreetKt;\n\nclass Call {\n    void f() { GreetKt.greet(null); }\n}\n");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn private_uses_and_clashes_are_conflicts() {
        let page = "src/a/Page.kt";
        let other = "src/a/Other.kt";
        let text = "package a\n\nfun show() = secret()\n\nprivate fun secret() = 1\n";
        let there = "package a\n\nfun show() = 2\n";
        let dir = project("conflicts", &[(page, text), (other, there)]);
        let files: Vec<String> = vec![page.into(), other.into()];
        let request = Request { path: page.into(), text: text.into(), picked: vec![0], target: other.into(), package: "a".into() };
        let found = searches(&dir, &files, &request);
        let usages = vec![vec![], vec![at(page, text, "secret()")]];
        let moved = edits(&dir, files.clone(), &request, &found, usages);
        assert_eq!(moved.conflicts, ["Following declarations would clash: to move fun show and destination fun show", "Function 'show' uses private Function 'secret' which will be inaccessible after move"]);
        // Everything moved: the emptied file goes.
        let request = Request { picked: vec![0, 1], target: "src/a/New.kt".into(), ..request };
        let found = searches(&dir, &files, &request);
        let moved = edits(&dir, files, &request, &found, vec![vec![], vec![]]);
        assert_eq!(moved.deleted, [page]);
        assert!(moved.conflicts.is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
