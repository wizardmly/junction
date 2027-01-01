//! Rename a symbol, as Android Studio's Rename refactoring: the checked
//! occurrences of the old name, file by file, become the new name, and a
//! class's file follows its class. Files go through a port.

use std::collections::BTreeMap;

use crate::domain::android_resources::{binding_class, check_file_name, file_resource};
use crate::domain::rename::{check_name, check_new_name, package_moves, renamed_file, renames_as_edits, spliced, Occurrence};
use crate::domain::rename_variables::{declared_with, suggest_name, Variable};

pub use crate::domain::project_files::ProjectFiles;

/// What a rename changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Renamed {
    /// Files whose text changed (under their old paths).
    pub changed: Vec<String>,
    pub replaced: usize,
    /// A class's file renamed along with it: (from, to).
    pub file: Option<(String, String)>,
    /// The files of the other classes renamed along (tests): (from, to).
    pub moved: Vec<(String, String)>,
    /// Each changed file's (path, text before, text after), for Undo.
    pub edits: Vec<(String, String, String)>,
    /// Files of `edits` the refactoring made (their text before is empty).
    pub created: Vec<String>,
    /// Files of `edits` it deleted (their text after is empty).
    pub deleted: Vec<String>,
}

impl Renamed {
    /// Every file renamed: the class's, then the others'.
    pub fn file_moves(&self) -> impl Iterator<Item = &(String, String)> {
        self.file.iter().chain(&self.moved)
    }

    /// Where a file the rename changed (by its old path) is now.
    fn now(&self, path: &str) -> String {
        self.file_moves().find(|(from, _)| from == path).map_or_else(|| path.to_owned(), |(_, to)| to.clone())
    }
}

/// Another name renamed along with the symbol: a variable named after
/// a renamed class, or a test class (IntelliJ's automatic renamers).
#[derive(Clone, Debug)]
pub struct Also {
    pub old: String,
    pub new: String,
    pub occurrences: Vec<Occurrence>,
    /// A class's declaring file, renamed with it when named after it.
    pub file: Option<String>,
    /// Code rewritten rather than renamed, at byte ranges of the files as
    /// they are: a property write that becomes a setter's call.
    pub edits: Vec<(String, std::ops::Range<usize>, String)>,
}

/// Renames `old` to `new` at the given occurrences, and `also` the other
/// names at theirs, in the same edit of each file. `declaration` is the
/// file declaring the symbol: when `rename_file` and it's named after
/// the old name, it's renamed too.
pub fn rename_with(files: &dyn ProjectFiles, occurrences: &[Occurrence], old: &str, new: &str, declaration: &str, rename_file: bool, also: &[Also]) -> Result<Renamed, String> {
    let extension = declaration.rsplit('.').next().unwrap_or_default();
    check_new_name(extension, new)?;
    for other in also.iter().filter(|a| !a.occurrences.is_empty()) {
        check_name(extension, &other.new)?;
    }
    if old == new && also.is_empty() {
        return Ok(Renamed::default());
    }
    // Files renamed along are checked before anything is written.
    for other in also {
        let Some((file, to)) = other.file.as_deref().and_then(|file| renamed_file(file, &other.old, &other.new).map(|to| (file, to))) else { continue };
        if file_resource(file).is_some() {
            check_file_name(&other.new)?;
        }
        if files.exists(&to) {
            return Err(format!("{to} already exists"));
        }
    }
    let mut by_file: BTreeMap<&str, Vec<(u32, u32, &str, &str)>> = BTreeMap::new();
    if old != new {
        for o in occurrences {
            by_file.entry(o.path.as_str()).or_default().push((o.line, o.col, old, new));
        }
    }
    for other in also {
        for o in &other.occurrences {
            by_file.entry(o.path.as_str()).or_default().push((o.line, o.col, other.old.as_str(), other.new.as_str()));
        }
    }
    let mut rewrites: BTreeMap<&str, Vec<(std::ops::Range<usize>, String)>> = BTreeMap::new();
    for (path, range, new) in also.iter().flat_map(|a| &a.edits) {
        rewrites.entry(path.as_str()).or_default().push((range.clone(), new.clone()));
        by_file.entry(path.as_str()).or_default();
    }
    let mut result = Renamed::default();
    for (path, renames) in by_file {
        let text = files.read(path)?;
        let mut edits = renames_as_edits(&text, path.ends_with(".kt") || path.ends_with(".kts"), &renames);
        // A rewrite goes before the plain rename of what it rewrites.
        let written: Vec<_> = rewrites.remove(path).unwrap_or_default().into_iter().filter(|(r, _)| text.get(r.clone()).is_some()).collect();
        edits.retain(|(r, _)| !written.iter().any(|(w, _)| r.start == w.start || r.start < w.end && w.start < r.end));
        edits.extend(written);
        edits.sort_by_key(|(r, _)| (r.start, r.end));
        let (new_text, count) = (spliced(&text, &edits), edits.len());
        if count > 0 {
            files.write(path, &new_text)?;
            result.changed.push(path.to_owned());
            result.replaced += count;
            result.edits.push((path.to_owned(), text, new_text));
        }
    }
    if rename_file && old != new {
        if let Some(to) = renamed_file(declaration, old, new) {
            files.rename(declaration, &to)?;
            result.file = Some((declaration.to_owned(), to));
        }
    }
    for other in also {
        if let Some(to) = other.file.as_deref().and_then(|file| renamed_file(file, &other.old, &other.new).map(|to| (file, to))) {
            if result.file_moves().any(|(from, _)| from == to.0) {
                continue;
            }
            files.rename(to.0, &to.1)?;
            result.moved.push((to.0.to_owned(), to.1));
        }
    }
    Ok(result)
}

/// Renames a package: its name in the files (`occurrences` of the last
/// segment) and then the folders of every source root holding it.
pub fn rename_package(files: &dyn ProjectFiles, occurrences: &[Occurrence], old: &str, new: &str, dir: &str) -> Result<Renamed, String> {
    check_name("java", new)?;
    let moves = package_moves(&files.list(), dir, new);
    if let Some((_, to)) = moves.iter().find(|(_, to)| files.exists(to)) {
        return Err(format!("{to} already exists"));
    }
    let mut renamed = rename_with(files, occurrences, old, new, dir, false, &[])?;
    for (from, to) in moves {
        files.rename(&from, &to)?;
        renamed.moved.push((from, to));
    }
    Ok(renamed)
}

/// Moves files (`moves`: from → to), writing the refactored texts first
/// (by the paths before the move).
pub fn move_files(files: &dyn ProjectFiles, moves: &[(String, String)], edits: Vec<(String, String, String)>) -> Result<Renamed, String> {
    if let Some((_, to)) = moves.iter().find(|(_, to)| files.exists(to)) {
        return Err(format!("{to} already exists"));
    }
    let mut moved = Renamed::default();
    for (path, before, after) in &edits {
        if files.read(path)? != *before {
            return Err(format!("{path} has changed; move it again"));
        }
        files.write(path, after)?;
        moved.changed.push(path.clone());
        moved.replaced += 1;
    }
    for (from, to) in moves {
        files.rename(from, to)?;
        moved.moved.push((from.clone(), to.clone()));
    }
    moved.edits = edits;
    Ok(moved)
}

/// Writes Move's declarations into their new file: the texts, the file it
/// makes and the one it empties and deletes.
pub fn move_declarations(files: &dyn ProjectFiles, edits: Vec<(String, String, String)>, created: Vec<String>, deleted: Vec<String>) -> Result<Renamed, String> {
    let renamed = Renamed { changed: edits.iter().map(|e| e.0.clone()).collect(), replaced: edits.len(), edits, created, deleted, ..Default::default() };
    redo(files, &renamed).map_err(|_| "Files have changed; move them again".to_owned())?;
    Ok(renamed)
}

/// The view binding class a renamed layout's code names
/// (`ContentMainBinding`), in the files that import from `databinding`.
pub fn binding_rename(files: &dyn ProjectFiles, old: &str, new: &str) -> Option<Also> {
    let (old, new) = (binding_class(old), binding_class(new));
    let mut edits = Vec::new();
    for path in files.list().into_iter().filter(|p| p.ends_with(".kt") || p.ends_with(".java")) {
        let Ok(text) = files.read(&path) else { continue };
        if !text.contains("databinding.") {
            continue;
        }
        let ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        for (at, _) in text.match_indices(&old) {
            if !text[..at].ends_with(ident) && !text[at + old.len()..].starts_with(ident) {
                edits.push((path.clone(), at..at + old.len(), new.clone()));
            }
        }
    }
    (!edits.is_empty()).then(|| Also { old, new, occurrences: Vec::new(), file: None, edits })
}

/// A variable a class rename offers to rename along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelatedVariable {
    pub path: String,
    pub variable: Variable,
    /// The name `NameSuggester` makes from the class's new name.
    pub new_name: String,
}

/// The variables and parameters a rename of the class `old` to `new`
/// offers to rename along (IntelliJ's `AutomaticVariableRenamer`, for
/// Kotlin and Java): those declared with the class at one of its
/// `occurrences` in code, named after it. By name, as IntelliJ's
/// `AutomaticRenamingDialog` lists them.
pub fn related_variables(files: &dyn ProjectFiles, occurrences: &[Occurrence], old: &str, new: &str) -> Vec<RelatedVariable> {
    let mut texts: BTreeMap<&str, Option<String>> = BTreeMap::new();
    let mut out: Vec<RelatedVariable> = Vec::new();
    for o in occurrences.iter().filter(|o| o.code) {
        let kotlin = o.path.ends_with(".kt") || o.path.ends_with(".kts");
        if !kotlin && !o.path.ends_with(".java") {
            continue;
        }
        let Some(text) = texts.entry(o.path.as_str()).or_insert_with(|| files.read(&o.path).ok()) else { continue };
        let Some(line) = text.lines().nth(o.line as usize) else { continue };
        let Some(variable) = declared_with(line, o.line, o.col, old, new, kotlin) else { continue };
        if out.iter().any(|r| r.path == o.path && r.variable.line == variable.line && r.variable.col == variable.col) {
            continue;
        }
        let new_name = suggest_name(&variable, old, new);
        if new_name != variable.name {
            out.push(RelatedVariable { path: o.path.clone(), variable, new_name });
        }
    }
    out.sort_by(|a, b| a.variable.name.cmp(&b.variable.name).then_with(|| a.path.cmp(&b.path)).then_with(|| a.variable.line.cmp(&b.variable.line)));
    out
}

/// Undoes a rename, as Ctrl+Z after Android Studio's refactoring: the
/// file goes back to its old name and every changed file to its old
/// text. Refuses, touching nothing, when a file changed since.
pub fn undo(files: &dyn ProjectFiles, renamed: &Renamed) -> Result<(), String> {
    for (path, _, after) in &renamed.edits {
        let current = renamed.now(path);
        let as_left = if renamed.deleted.contains(path) { !files.exists(&current) } else { files.read(&current)? == *after };
        if !as_left {
            return Err(format!("Cannot undo: {current} has changed since the rename"));
        }
    }
    for (from, to) in renamed.file_moves() {
        files.rename(to, from)?;
    }
    for (path, before, _) in &renamed.edits {
        if renamed.created.contains(path) {
            files.remove(path)?;
        } else {
            files.write(path, before)?;
        }
    }
    Ok(())
}

/// Undoes a rename made in the editor of `here` (where that file is now,
/// its new name when the rename renamed it): the other files as [`undo`],
/// then `here` back to `before`, its text before the rename there.
pub fn undo_in_place(files: &dyn ProjectFiles, renamed: &Renamed, here: &str, before: &str) -> Result<(), String> {
    undo(files, renamed)?;
    let back = match &renamed.file {
        Some((from, to)) if to == here => from.clone(),
        _ => here.to_owned(),
    };
    files.write(&back, before)
}

/// Redoes an undone rename, as Ctrl+Shift+Z after Android Studio undid
/// the refactoring: every changed file gets its renamed text back and the
/// file its new name. Refuses, touching nothing, when a file changed since
/// the undo.
pub fn redo(files: &dyn ProjectFiles, renamed: &Renamed) -> Result<(), String> {
    for (path, before, _) in &renamed.edits {
        let as_left = if renamed.created.contains(path) { !files.exists(path) } else { files.read(path)? == *before };
        if !as_left {
            return Err(format!("Cannot redo: {path} has changed since the undo"));
        }
    }
    for (path, _, after) in &renamed.edits {
        if renamed.deleted.contains(path) {
            files.remove(path)?;
        } else {
            files.write(path, after)?;
        }
    }
    for (from, to) in renamed.file_moves() {
        files.rename(from, to)?;
    }
    Ok(())
}

/// Redoes a rename made in the editor of `here` (where that file is now,
/// its old name when the rename renamed it): the other files as [`redo`],
/// then `here` from `before` to `after`, its text right after the rename.
pub fn redo_in_place(files: &dyn ProjectFiles, renamed: &Renamed, here: &str, before: &str, after: &str) -> Result<(), String> {
    if files.read(here)? != before {
        return Err(format!("Cannot redo: {here} has changed since the undo"));
    }
    // `here`'s own edit (variables renamed along in it) is in `after`.
    let others = Renamed { edits: renamed.edits.iter().filter(|(path, _, _)| path != here).cloned().collect(), ..renamed.clone() };
    redo(files, &others)?;
    let there = match &renamed.file {
        Some((from, to)) if from == here => to.clone(),
        _ => here.to_owned(),
    };
    files.write(&there, after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Files(RefCell<HashMap<String, String>>);

    impl ProjectFiles for Files {
        fn read(&self, path: &str) -> Result<String, String> {
            self.0.borrow().get(path).cloned().ok_or_else(|| format!("{path} not found"))
        }
        fn write(&self, path: &str, text: &str) -> Result<(), String> {
            self.0.borrow_mut().insert(path.into(), text.into());
            Ok(())
        }
        fn rename(&self, from: &str, to: &str) -> Result<(), String> {
            let mut files = self.0.borrow_mut();
            if files.contains_key(to) {
                return Err(format!("{to} exists"));
            }
            let text = files.remove(from).ok_or("missing")?;
            files.insert(to.into(), text);
            Ok(())
        }
        fn list(&self) -> Vec<String> {
            self.0.borrow().keys().cloned().collect()
        }
    }

    fn rename(files: &dyn ProjectFiles, occurrences: &[Occurrence], old: &str, new: &str, declaration: &str, rename_file: bool) -> Result<Renamed, String> {
        rename_with(files, occurrences, old, new, declaration, rename_file, &[])
    }

    fn at(path: &str, line: u32, col: u32) -> Occurrence {
        Occurrence { path: path.into(), line, col, text: String::new(), code: true, other: None }
    }

    #[test]
    fn renames_a_resources_files_and_its_binding_class() {
        let files = Files::default();
        files.write("res/layout/main_row.xml", "<a/>").unwrap();
        files.write("res/layout-land/main_row.xml", "<b/>").unwrap();
        files.write("res/layout/other.xml", "<c/>").unwrap();
        let code = "import app.databinding.MainRowBinding\nval a = R.layout.main_row\nfun f(b: MainRowBinding) = MainRowBindingX\n";
        files.write("A.kt", code).unwrap();
        files.write("B.kt", "class MainRowBinding\n").unwrap();
        let also = |new: &str| {
            let moved = |file: &str| Also { old: "main_row".into(), new: new.into(), occurrences: Vec::new(), file: Some(file.into()), edits: Vec::new() };
            let mut also = vec![moved("res/layout/main_row.xml"), moved("res/layout-land/main_row.xml")];
            also.extend(binding_rename(&files, "main_row", new));
            also
        };
        let refs = [at("A.kt", 1, 17)];
        // A name the build refuses, or one taken: nothing changes.
        for (new, error) in [("Row", "lowercase"), ("other", "already exists")] {
            let result = rename_with(&files, &refs, "main_row", new, "res/layout/main_row.xml", false, &also(new));
            assert!(result.unwrap_err().contains(error));
            assert_eq!(files.read("A.kt").unwrap(), code);
        }
        let renamed = rename_with(&files, &refs, "main_row", "list_item", "res/layout/main_row.xml", false, &also("list_item")).unwrap();
        assert_eq!(files.read("A.kt").unwrap(), "import app.databinding.ListItemBinding\nval a = R.layout.list_item\nfun f(b: ListItemBinding) = MainRowBindingX\n");
        assert_eq!(files.read("B.kt").unwrap(), "class MainRowBinding\n");
        assert_eq!(files.read("res/layout/list_item.xml").unwrap(), "<a/>");
        assert_eq!(files.read("res/layout-land/list_item.xml").unwrap(), "<b/>");
        assert_eq!(renamed.file_moves().count(), 2);
        undo(&files, &renamed).unwrap();
        assert_eq!(files.read("A.kt").unwrap(), code);
        assert_eq!(files.read("res/layout/main_row.xml").unwrap(), "<a/>");
    }

    #[test]
    fn renames_a_class_and_its_file() {
        let files = Files::default();
        files.write("a/Foo.kt", "class Foo {\n  fun make() = Foo()\n}\n").unwrap();
        files.write("a/Use.kt", "val f: Foo = Foo()\n").unwrap();
        let occurrences = [at("a/Foo.kt", 0, 6), at("a/Foo.kt", 1, 15), at("a/Use.kt", 0, 7), at("a/Use.kt", 0, 13)];
        let result = rename(&files, &occurrences, "Foo", "Bar", "a/Foo.kt", true).unwrap();
        assert_eq!(result.replaced, 4);
        assert_eq!(result.changed, ["a/Foo.kt", "a/Use.kt"]);
        assert_eq!(result.file, Some(("a/Foo.kt".into(), "a/Bar.kt".into())));
        assert_eq!(files.read("a/Bar.kt").unwrap(), "class Bar {\n  fun make() = Bar()\n}\n");
        assert_eq!(files.read("a/Use.kt").unwrap(), "val f: Bar = Bar()\n");
    }

    #[test]
    fn undoes_a_rename() {
        let files = Files::default();
        files.write("a/Foo.kt", "class Foo\n").unwrap();
        files.write("a/Use.kt", "val f = Foo()\n").unwrap();
        let result = rename(&files, &[at("a/Foo.kt", 0, 6), at("a/Use.kt", 0, 8)], "Foo", "Bar", "a/Foo.kt", true).unwrap();
        undo(&files, &result).unwrap();
        let mut list = files.list();
        list.sort();
        assert_eq!(list, ["a/Foo.kt", "a/Use.kt"]);
        assert_eq!(files.read("a/Foo.kt").unwrap(), "class Foo\n");
        assert_eq!(files.read("a/Use.kt").unwrap(), "val f = Foo()\n");
    }

    #[test]
    fn undoes_a_rename_made_in_the_editor() {
        let files = Files::default();
        // Renamed in the editor and saved; the rest follows.
        files.write("a/Foo.kt", "class Bar\n").unwrap();
        files.write("a/Use.kt", "val f = Foo()\n").unwrap();
        let result = rename(&files, &[at("a/Use.kt", 0, 8)], "Foo", "Bar", "a/Foo.kt", true).unwrap();
        assert_eq!(result.file, Some(("a/Foo.kt".into(), "a/Bar.kt".into())));
        undo_in_place(&files, &result, "a/Bar.kt", "class Foo\n").unwrap();
        let mut list = files.list();
        list.sort();
        assert_eq!(list, ["a/Foo.kt", "a/Use.kt"]);
        assert_eq!(files.read("a/Foo.kt").unwrap(), "class Foo\n");
        assert_eq!(files.read("a/Use.kt").unwrap(), "val f = Foo()\n");
        // Another file changed since: nothing is touched.
        let result = rename(&files, &[at("a/Use.kt", 0, 8)], "Foo", "Baz", "a/Foo.kt", false).unwrap();
        files.write("a/Use.kt", "val g = Baz()\n").unwrap();
        assert!(undo_in_place(&files, &result, "a/Foo.kt", "class Foo\n").is_err());
        assert_eq!(files.read("a/Use.kt").unwrap(), "val g = Baz()\n");
    }

    #[test]
    fn redoes_an_undone_rename() {
        let files = Files::default();
        files.write("a/Foo.kt", "class Bar\n").unwrap();
        files.write("a/Use.kt", "val f = Foo()\n").unwrap();
        let result = rename(&files, &[at("a/Use.kt", 0, 8)], "Foo", "Bar", "a/Foo.kt", true).unwrap();
        undo_in_place(&files, &result, "a/Bar.kt", "class Foo\n").unwrap();
        redo_in_place(&files, &result, "a/Foo.kt", "class Foo\n", "class Bar\n").unwrap();
        let mut list = files.list();
        list.sort();
        assert_eq!(list, ["a/Bar.kt", "a/Use.kt"]);
        assert_eq!(files.read("a/Bar.kt").unwrap(), "class Bar\n");
        assert_eq!(files.read("a/Use.kt").unwrap(), "val f = Bar()\n");
        // And undone once more.
        undo_in_place(&files, &result, "a/Bar.kt", "class Foo\n").unwrap();
        assert_eq!(files.read("a/Use.kt").unwrap(), "val f = Foo()\n");
        // A file changed since the undo: nothing is touched.
        files.write("a/Use.kt", "val g = Foo()\n").unwrap();
        assert_eq!(redo_in_place(&files, &result, "a/Foo.kt", "class Foo\n", "class Bar\n"), Err("Cannot redo: a/Use.kt has changed since the undo".into()));
        assert_eq!(files.read("a/Foo.kt").unwrap(), "class Foo\n");
        assert_eq!(files.read("a/Use.kt").unwrap(), "val g = Foo()\n");
        // Without a file rename (the Rename dialog's own edits).
        let files = Files::default();
        files.write("A.kt", "val x = 1\nval y = x\n").unwrap();
        let result = rename(&files, &[at("A.kt", 0, 4), at("A.kt", 1, 8)], "x", "z", "A.kt", false).unwrap();
        undo(&files, &result).unwrap();
        redo(&files, &result).unwrap();
        assert_eq!(files.read("A.kt").unwrap(), "val z = 1\nval y = z\n");
    }

    #[test]
    fn renames_variables_along_with_their_class() {
        let files = Files::default();
        files.write("a/Topic.kt", "class Topic\n").unwrap();
        files.write("a/Use.kt", "fun f(topic: Topic, topics: List<Topic>, t: Topic) = topic\n").unwrap();
        let class = [at("a/Topic.kt", 0, 6), at("a/Use.kt", 0, 13), at("a/Use.kt", 0, 33), at("a/Use.kt", 0, 44)];
        let related = related_variables(&files, &class, "Topic", "Subject");
        let names: Vec<_> = related.iter().map(|r| (r.variable.name.as_str(), r.new_name.as_str(), r.variable.col)).collect();
        assert_eq!(names, [("topic", "subject", 6), ("topics", "subjects", 20)]);
        let also = [Also { old: "topic".into(), new: "subject".into(), occurrences: vec![at("a/Use.kt", 0, 6), at("a/Use.kt", 0, 53)], file: None, edits: Vec::new() }];
        let result = rename_with(&files, &class, "Topic", "Subject", "a/Topic.kt", true, &also).unwrap();
        assert_eq!(files.read("a/Use.kt").unwrap(), "fun f(subject: Subject, topics: List<Subject>, t: Subject) = subject\n");
        assert_eq!(result.file, Some(("a/Topic.kt".into(), "a/Subject.kt".into())));
        // Undone in the editor of the class's file, then redone: the other
        // file's variables come and go with it.
        undo_in_place(&files, &result, "a/Subject.kt", "class Topic\n").unwrap();
        assert_eq!(files.read("a/Use.kt").unwrap(), "fun f(topic: Topic, topics: List<Topic>, t: Topic) = topic\n");
        redo_in_place(&files, &result, "a/Topic.kt", "class Topic\n", "class Subject\n").unwrap();
        assert_eq!(files.read("a/Use.kt").unwrap(), "fun f(subject: Subject, topics: List<Subject>, t: Subject) = subject\n");
    }

    #[test]
    fn redoes_a_rename_whose_variables_changed_its_own_file() {
        // Renamed in the editor of Use.kt (the class there already typed
        // and saved), its variable renamed along.
        let files = Files::default();
        files.write("Use.kt", "class Subject\nval topic: Subject = Subject()\n").unwrap();
        let also = [Also { old: "topic".into(), new: "subject".into(), occurrences: vec![at("Use.kt", 1, 4)], file: None, edits: Vec::new() }];
        let result = rename_with(&files, &[], "Topic", "Subject", "Use.kt", false, &also).unwrap();
        let after = files.read("Use.kt").unwrap();
        assert_eq!(after, "class Subject\nval subject: Subject = Subject()\n");
        let before = "class Topic\nval topic: Topic = Topic()\n";
        undo_in_place(&files, &result, "Use.kt", before).unwrap();
        assert_eq!(files.read("Use.kt").unwrap(), before);
        redo_in_place(&files, &result, "Use.kt", before, &after).unwrap();
        assert_eq!(files.read("Use.kt").unwrap(), after);
    }

    #[test]
    fn renames_a_test_class_and_its_file_along() {
        let files = Files::default();
        files.write("main/Topic.kt", "class Topic\n").unwrap();
        files.write("test/TopicTest.kt", "class TopicTest { val t = Topic() }\n").unwrap();
        files.write("test/Use.kt", "val x = TopicTest()\n").unwrap();
        let class = [at("main/Topic.kt", 0, 6), at("test/TopicTest.kt", 0, 26)];
        let test = Also { old: "TopicTest".into(), new: "SubjectTest".into(), occurrences: vec![at("test/TopicTest.kt", 0, 6), at("test/Use.kt", 0, 8)], file: Some("test/TopicTest.kt".into()), edits: Vec::new() };
        let result = rename_with(&files, &class, "Topic", "Subject", "main/Topic.kt", true, &[test]).unwrap();
        assert_eq!(result.moved, [("test/TopicTest.kt".to_string(), "test/SubjectTest.kt".to_string())]);
        assert_eq!(files.read("test/SubjectTest.kt").unwrap(), "class SubjectTest { val t = Subject() }\n");
        assert_eq!(files.read("test/Use.kt").unwrap(), "val x = SubjectTest()\n");
        undo(&files, &result).unwrap();
        let mut list = files.list();
        list.sort();
        assert_eq!(list, ["main/Topic.kt", "test/TopicTest.kt", "test/Use.kt"]);
        assert_eq!(files.read("test/TopicTest.kt").unwrap(), "class TopicTest { val t = Topic() }\n");
        redo(&files, &result).unwrap();
        assert_eq!(files.read("test/SubjectTest.kt").unwrap(), "class SubjectTest { val t = Subject() }\n");
        assert_eq!(files.read("main/Subject.kt").unwrap(), "class Subject\n");
    }

    #[test]
    fn undo_refuses_after_later_edits() {
        let files = Files::default();
        files.write("A.kt", "val x = 1\nval y = x\n").unwrap();
        let result = rename(&files, &[at("A.kt", 0, 4), at("A.kt", 1, 8)], "x", "z", "A.kt", false).unwrap();
        files.write("A.kt", "val z = 2\nval y = z\n").unwrap();
        assert_eq!(undo(&files, &result), Err("Cannot undo: A.kt has changed since the rename".into()));
        assert_eq!(files.read("A.kt").unwrap(), "val z = 2\nval y = z\n");
    }

    #[test]
    fn refuses_bad_names() {
        let files = Files::default();
        files.write("A.kt", "val x = 1").unwrap();
        assert_eq!(rename(&files, &[at("A.kt", 0, 4)], "x", "a`b", "A.kt", false), Err("'a`b' is not a valid identifier".into()));
        assert_eq!(files.read("A.kt").unwrap(), "val x = 1");
        // A keyword is a name in Kotlin's backticks, not in Java.
        files.write("B.java", "int x = 1;").unwrap();
        assert_eq!(rename(&files, &[at("B.java", 0, 4)], "x", "int", "B.java", false), Err("'int' is not a valid identifier".into()));
        rename(&files, &[at("A.kt", 0, 4)], "x", "val", "A.kt", false).unwrap();
        assert_eq!(files.read("A.kt").unwrap(), "val `val` = 1");
        // Unchanged name: nothing to do.
        assert_eq!(rename(&files, &[at("A.kt", 0, 4)], "x", "x", "A.kt", false), Ok(Renamed::default()));
    }
}
