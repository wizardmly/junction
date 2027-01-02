//! Patches and the Shelf. IntelliJ writes plain unified diffs (not mail
//! patches), and shelves changes as patch files it can re-apply later.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context as _, Result, bail};

use super::Repository;
use super::log::{FileChange, parse_name_status};

/// The tree git uses for "no parent".
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// A throwaway index, so building trees never touches the user's staging area.
pub(crate) struct TempIndex {
    path: PathBuf,
}

impl TempIndex {
    pub(crate) fn new(repository: &Repository) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self { path: repository.git_dir().join(format!("junction-index-{}-{n}", std::process::id())) }
    }

    pub(crate) fn env(&self) -> [(&str, &str); 1] {
        [("GIT_INDEX_FILE", self.path.to_str().unwrap_or_default())]
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        std::fs::remove_file(&self.path).ok();
    }
}

fn head(repository: &Repository) -> Option<String> {
    repository.run(["rev-parse", "--verify", "-q", "HEAD"]).ok().map(|s| s.trim().to_owned())
}

/// A tree holding HEAD plus the working-tree state of `paths` (new files
/// included, deleted files removed).
pub fn working_tree(repository: &Repository, paths: &[String]) -> Result<String> {
    let index = TempIndex::new(repository);
    let env = index.env();
    match head(repository) {
        Some(head) => repository.run_with_env(["read-tree", head.as_str()], &env)?,
        None => repository.run_with_env(["read-tree", "--empty"], &env)?,
    };
    let mut args = vec!["add".to_owned(), "-A".to_owned(), "--".to_owned()];
    args.extend(paths.iter().cloned());
    repository.run_with_env(&args, &env)?;
    Ok(repository.run_with_env(["write-tree"], &env)?.trim().to_owned())
}

/// Create Patch… for commits: the combined change from `old` to `new`.
pub fn between(repository: &Repository, old: &str, new: &str, reverse: bool) -> Result<String> {
    let mut args = vec!["diff", "--binary", "--full-index", "--no-color", "--no-ext-diff"];
    if reverse {
        args.push("-R");
    }
    args.extend([old, new]);
    repository.run(args)
}

/// Create Patch… from a comparison: `paths` between `old` and `new`, or the working tree.
pub fn files_between(repository: &Repository, old: &str, new: Option<&str>, paths: &[String], reverse: bool) -> Result<String> {
    let mut args: Vec<&str> = vec!["diff", "--binary", "--full-index", "--no-color", "--no-ext-diff"];
    if reverse {
        args.push("-R");
    }
    args.push(old);
    args.extend(new);
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    repository.run(args)
}

/// The tree's parent for "Create Patch" over the oldest of several commits.
pub fn parent_of(repository: &Repository, commit: &str) -> String {
    repository
        .run(["rev-parse", "--verify", "-q", &format!("{commit}^")])
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|_| EMPTY_TREE.to_owned())
}

/// Create Patch… / Copy as Patch for local changes, unversioned files included.
pub fn local_changes(repository: &Repository, paths: &[String], reverse: bool) -> Result<String> {
    let paths = super::status::with_rename_sources(repository, paths);
    let tree = working_tree(repository, &paths)?;
    let base = head(repository).unwrap_or_else(|| EMPTY_TREE.to_owned());
    between(repository, &base, &tree, reverse)
}

/// Files a patch touches, for the Apply Patch preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchFile {
    pub path: String,
    pub added: Option<usize>,
    pub removed: Option<usize>,
}

pub fn files(repository: &Repository, patch: &str) -> Result<Vec<PatchFile>> {
    let output = repository.run_with_input(["apply", "--numstat", "-z", "-"], Some(patch))?;
    Ok(parse_numstat(&output))
}

fn parse_numstat(output: &str) -> Vec<PatchFile> {
    let mut files = Vec::new();
    let mut parts = output.split('\0');
    while let Some(record) = parts.next() {
        let mut fields = record.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (fields.next(), fields.next(), fields.next()) else { continue };
        // Renames leave the path empty and follow with old and new paths.
        let path = if path.is_empty() {
            parts.next();
            parts.next().unwrap_or_default().to_owned()
        } else {
            path.to_owned()
        };
        files.push(PatchFile { path, added: added.parse().ok(), removed: removed.parse().ok() });
    }
    files
}

/// Applies a patch to the working tree. A patch that no longer applies
/// cleanly falls back to a three-way merge, leaving conflicts to resolve.
pub fn apply(repository: &Repository, patch: &str, to_index: bool) -> Result<ApplyOutcome> {
    let mut args = vec!["apply", "--whitespace=nowarn"];
    if to_index {
        args.push("--index");
    }
    args.push("-");
    if repository.run_with_input(&args, Some(patch)).is_ok() {
        return Ok(ApplyOutcome::Clean);
    }
    match repository.run_with_input(["apply", "--3way", "--whitespace=nowarn", "-"], Some(patch)) {
        Ok(_) => Ok(ApplyOutcome::Merged),
        Err(error) if error.to_string().contains("with conflicts") => Ok(ApplyOutcome::Conflicts),
        Err(error) => Err(error),
    }
}

/// Apply Patch: like `apply`, and the files the patch creates are added to
/// Git, as IntelliJ adds them to VCS. Returns the added paths too.
pub fn apply_adding_new(repository: &Repository, patch: &str, paths: &[String]) -> Result<(ApplyOutcome, Vec<String>)> {
    let untracked = |repository: &Repository| -> Vec<String> {
        let mut args = vec!["ls-files", "--others", "--exclude-standard", "-z", "--"];
        args.extend(paths.iter().map(String::as_str));
        repository.run(args).map(|out| out.split('\0').filter(|p| !p.is_empty()).map(str::to_owned).collect()).unwrap_or_default()
    };
    let before = if paths.is_empty() { Vec::new() } else { untracked(repository) };
    let outcome = apply(repository, patch, false)?;
    let created: Vec<String> = if paths.is_empty() { Vec::new() } else { untracked(repository).into_iter().filter(|p| !before.contains(p)).collect() };
    if !created.is_empty() {
        let mut args = vec!["add", "--"];
        args.extend(created.iter().map(String::as_str));
        repository.run(args)?;
    }
    Ok((outcome, created))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyOutcome {
    Clean,
    Merged,
    Conflicts,
}

/// Puts `paths` back to HEAD, deleting files HEAD doesn't have.
pub fn rollback(repository: &Repository, paths: &[String]) -> Result<()> {
    rollback_with(repository, paths, true)
}

/// The Rollback Changes dialog: files HEAD doesn't have are unstaged, and
/// deleted only with "Delete local copies of added files".
pub fn rollback_with(repository: &Repository, paths: &[String], delete_added: bool) -> Result<()> {
    let head = head(repository);
    let mut tracked = Vec::new();
    for path in &super::status::with_rename_sources(repository, paths) {
        let in_head = head
            .as_ref()
            .is_some_and(|h| repository.run(["cat-file", "-e", &format!("{h}:{path}")]).is_ok());
        if in_head {
            tracked.push(path.clone());
        } else {
            repository.run(["rm", "--cached", "-q", "--ignore-unmatch", "--", path])?;
            let file = repository.root().join(path);
            if delete_added && file.is_file() {
                std::fs::remove_file(&file).with_context(|| format!("failed to delete {path}"))?;
            }
        }
    }
    if !tracked.is_empty() {
        let mut args = vec!["restore".to_owned(), "--staged".into(), "--worktree".into(), "--source=HEAD".into(), "--".into()];
        args.extend(tracked);
        repository.run(&args)?;
    }
    Ok(())
}

// ---- Shelf ----

/// One shelved changelist. Kept as `<git dir>/junction/shelf/<id>/` with
/// `shelved.patch` (the IntelliJ-compatible patch) and `info`, plus
/// `refs/junction/shelf/<id>` so the base and shelved trees survive gc.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    pub id: String,
    pub name: String,
    pub time: i64,
    pub base: String,
    pub commit: String,
    pub deleted: bool,
}

impl Shelf {
    pub fn patch_path(&self, repository: &Repository) -> PathBuf {
        shelf_dir(repository).join(&self.id).join("shelved.patch")
    }
}

fn shelf_dir(repository: &Repository) -> PathBuf {
    repository.git_dir().join("junction").join("shelf")
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

fn write_info(dir: &Path, shelf: &Shelf) -> Result<()> {
    let info = format!(
        "name={}\ntime={}\nbase={}\ncommit={}\ndeleted={}\n",
        shelf.name.replace('\n', " "),
        shelf.time,
        shelf.base,
        shelf.commit,
        shelf.deleted
    );
    std::fs::write(dir.join("info"), info)?;
    Ok(())
}

fn read_info(id: &str, text: &str) -> Shelf {
    let mut shelf = Shelf {
        id: id.to_owned(),
        name: String::new(),
        time: 0,
        base: String::new(),
        commit: String::new(),
        deleted: false,
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        match key {
            "name" => shelf.name = value.to_owned(),
            "time" => shelf.time = value.parse().unwrap_or_default(),
            "base" => shelf.base = value.to_owned(),
            "commit" => shelf.commit = value.to_owned(),
            "deleted" => shelf.deleted = value == "true",
            _ => {}
        }
    }
    shelf
}

/// Shelved changelists, newest first.
pub fn shelves(repository: &Repository) -> Vec<Shelf> {
    let Ok(entries) = std::fs::read_dir(shelf_dir(repository)) else { return Vec::new() };
    let mut shelves: Vec<Shelf> = entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(entry.path().join("info")).ok()?;
            Some(read_info(&id, &text))
        })
        .collect();
    shelves.sort_by(|a, b| b.time.cmp(&a.time).then(b.id.cmp(&a.id)));
    shelves
}

/// Shelve Changes: saves `paths` to a new shelf and, unless `keep`, rolls them back.
pub fn shelve(repository: &Repository, paths: &[String], name: &str, keep: bool) -> Result<Shelf> {
    if paths.is_empty() {
        bail!("No changes to shelve");
    }
    let paths = &super::status::with_rename_sources(repository, paths);
    let base = head(repository).context("Cannot shelve before the first commit")?;
    // Files added to Git (and both sides of renames), so Unshelve restores them as added.
    let status = super::status::WorkingTreeStatus::load(repository)?;
    let added: Vec<&str> = status
        .entries
        .iter()
        .filter(|e| paths.contains(&e.path) && matches!(e.index, 'A' | 'R' | 'C'))
        .flat_map(|e| std::iter::once(e.path.as_str()).chain(e.old_path.as_deref()))
        .collect();
    let tree = working_tree(repository, paths)?;
    let commit = repository
        .run_with_input(["commit-tree", tree.as_str(), "-p", base.as_str()], Some(name))?
        .trim()
        .to_owned();
    let patch = between(repository, &base, &commit, false)?;
    let time = now();
    let mut id = format!("{time}");
    let root = shelf_dir(repository);
    let mut n = 1;
    while root.join(&id).exists() {
        id = format!("{time}-{n}");
        n += 1;
    }
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("shelved.patch"), &patch)?;
    if !added.is_empty() {
        std::fs::write(dir.join("added"), added.join("\0"))?;
    }
    let shelf = Shelf { id: id.clone(), name: name.to_owned(), time, base, commit, deleted: false };
    write_info(&dir, &shelf)?;
    repository.run(["update-ref", &format!("refs/junction/shelf/{id}"), &shelf.commit])?;
    if !keep {
        rollback(repository, paths)?;
    }
    Ok(shelf)
}

/// Files in a shelf, as the Shelf tab's change tree shows them.
pub fn shelf_files(repository: &Repository, shelf: &Shelf) -> Result<Vec<FileChange>> {
    if !shelf.commit.is_empty() && repository.run(["cat-file", "-e", &shelf.commit]).is_ok() {
        let output = repository.run(["diff", "--name-status", "-z", "-M", &shelf.base, &shelf.commit])?;
        return Ok(parse_name_status(&output));
    }
    // A shelf imported from a bare patch: list what the patch touches.
    let patch = std::fs::read_to_string(shelf.patch_path(repository))?;
    Ok(files(repository, &patch)?
        .into_iter()
        .map(|f| FileChange { kind: super::FileChangeKind::Modified, path: f.path, old_path: None })
        .collect())
}

/// Unshelve: applies the shelf (optionally only `paths`) and, unless
/// `keep`, moves it to Recently Deleted.
pub fn unshelve(repository: &Repository, shelf: &Shelf, paths: Option<&[String]>, keep: bool) -> Result<ApplyOutcome> {
    let patch = match paths {
        Some(paths) if !shelf.commit.is_empty() => {
            let mut args = vec!["diff", "--binary", "--full-index", shelf.base.as_str(), shelf.commit.as_str(), "--"];
            args.extend(paths.iter().map(String::as_str));
            repository.run(args)?
        }
        _ => std::fs::read_to_string(shelf.patch_path(repository))?,
    };
    let outcome = apply(repository, &patch, false)?;
    // Files that were added when shelved come back added, as in IntelliJ.
    let added = std::fs::read_to_string(shelf_dir(repository).join(&shelf.id).join("added")).unwrap_or_default();
    for path in added.split('\0').filter(|p| !p.is_empty()) {
        if paths.is_none_or(|paths| paths.iter().any(|p| p == path)) {
            repository.run(["add", "-A", "--", path]).ok();
        }
    }
    if !keep && paths.is_none() {
        set_deleted(repository, shelf, true)?;
    }
    Ok(outcome)
}

/// Unshelve and Remove for some of a shelf's files: takes `paths` (and
/// the old sides of their renames) out of it, as IntelliJ's
/// `UnshelveChangesAndRemoveAction`; a shelf left empty moves to Recently
/// Deleted. Returns the updated shelf.
pub fn remove_from_shelf(repository: &Repository, shelf: &Shelf, paths: &[String]) -> Result<Shelf> {
    if shelf.commit.is_empty() {
        bail!("Cannot remove files from an imported patch");
    }
    let mut reset: Vec<String> = paths.to_vec();
    for f in shelf_files(repository, shelf)? {
        if let Some(old) = f.old_path.filter(|_| paths.contains(&f.path)) {
            reset.push(old);
        }
    }
    let index = TempIndex::new(repository);
    let env = index.env();
    repository.run_with_env(["read-tree", shelf.commit.as_str()], &env)?;
    let mut args = vec!["reset".to_owned(), "-q".to_owned(), shelf.base.clone(), "--".to_owned()];
    args.extend(reset.iter().cloned());
    repository.run_with_env(&args, &env)?;
    let tree = repository.run_with_env(["write-tree"], &env)?.trim().to_owned();
    let base_tree = repository.run(["rev-parse", &format!("{}^{{tree}}", shelf.base)])?.trim().to_owned();
    if tree == base_tree {
        set_deleted(repository, shelf, true)?;
        return Ok(Shelf { deleted: true, ..shelf.clone() });
    }
    let commit = repository.run_with_input(["commit-tree", tree.as_str(), "-p", shelf.base.as_str()], Some(&shelf.name))?.trim().to_owned();
    let dir = shelf_dir(repository).join(&shelf.id);
    std::fs::write(dir.join("shelved.patch"), between(repository, &shelf.base, &commit, false)?)?;
    let added = std::fs::read_to_string(dir.join("added")).unwrap_or_default();
    let kept: Vec<&str> = added.split('\0').filter(|p| !p.is_empty() && !reset.iter().any(|r| r == p)).collect();
    if kept.is_empty() {
        std::fs::remove_file(dir.join("added")).ok();
    } else {
        std::fs::write(dir.join("added"), kept.join("\0"))?;
    }
    let updated = Shelf { commit, ..shelf.clone() };
    write_info(&dir, &updated)?;
    repository.run(["update-ref", &format!("refs/junction/shelf/{}", shelf.id), &updated.commit])?;
    Ok(updated)
}

/// Delete moves a shelf to Recently Deleted; deleting it there removes it.
pub fn delete_shelf(repository: &Repository, shelf: &Shelf) -> Result<()> {
    if !shelf.deleted {
        return set_deleted(repository, shelf, true);
    }
    std::fs::remove_dir_all(shelf_dir(repository).join(&shelf.id))?;
    repository.run(["update-ref", "-d", &format!("refs/junction/shelf/{}", shelf.id)]).ok();
    Ok(())
}

pub fn set_deleted(repository: &Repository, shelf: &Shelf, deleted: bool) -> Result<()> {
    let shelf = Shelf { deleted, ..shelf.clone() };
    write_info(&shelf_dir(repository).join(&shelf.id), &shelf)
}

pub fn rename_shelf(repository: &Repository, shelf: &Shelf, name: &str) -> Result<()> {
    let shelf = Shelf { name: name.to_owned(), ..shelf.clone() };
    write_info(&shelf_dir(repository).join(&shelf.id), &shelf)
}

/// Import Patches…: copies a patch file into the shelf.
pub fn import_patch(repository: &Repository, name: &str, patch: &str) -> Result<Shelf> {
    files(repository, patch)?;
    let time = now();
    let id = format!("{time}-import");
    let dir = shelf_dir(repository).join(&id);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("shelved.patch"), patch)?;
    let shelf = Shelf {
        id,
        name: name.to_owned(),
        time,
        base: String::new(),
        commit: String::new(),
        deleted: false,
    };
    write_info(&dir, &shelf)?;
    Ok(shelf)
}

/// Rewrites the file paths of a patch's headers (`diff --git`, `---`,
/// `+++`, rename / copy lines) with `map`; `/dev/null` stays.
pub fn rewrite_paths(patch: &str, map: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(patch.len());
    let mut in_header = false;
    for line in patch.split_inclusive('\n') {
        let (body, end) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        if let Some(rest) = body.strip_prefix("diff --git a/") {
            in_header = true;
            if let Some((a, b)) = rest.split_once(" b/") {
                out.push_str(&format!("diff --git a/{} b/{}{end}", map(a), map(b)));
                continue;
            }
        } else if body.starts_with("@@") {
            in_header = false;
        } else if in_header {
            let mut done = false;
            for lead in ["--- a/", "+++ b/", "rename from ", "rename to ", "copy from ", "copy to "] {
                if let Some(path) = body.strip_prefix(lead) {
                    out.push_str(&format!("{lead}{}{end}", map(path)));
                    done = true;
                    break;
                }
            }
            if done {
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// A root's patch as the project's: its paths get the root's folder in front.
pub fn with_prefix(patch: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return patch.to_owned();
    }
    rewrite_paths(patch, |p| format!("{prefix}/{p}"))
}

/// Splits a project patch by root: `route` gives a project path's root and
/// its path there; each root gets its files' sections with those paths.
/// Files no root holds are left out.
pub fn split_by_root(patch: &str, route: impl Fn(&str) -> Option<(usize, String)>) -> Vec<(usize, String, Vec<String>)> {
    let mut sections: Vec<String> = Vec::new();
    for line in patch.split_inclusive('\n') {
        if line.starts_with("diff --git ") || sections.is_empty() {
            sections.push(String::new());
        }
        sections.last_mut().unwrap().push_str(line);
    }
    let mut groups: Vec<(usize, String, Vec<String>)> = Vec::new();
    for section in sections {
        let Some(rest) = section.lines().next().and_then(|l| l.strip_prefix("diff --git a/")) else { continue };
        let Some((_, path)) = rest.split_once(" b/") else { continue };
        let Some((root, own)) = route(path) else { continue };
        let strip = path.strip_suffix(own.as_str()).unwrap_or("").to_owned();
        let text = rewrite_paths(&section, |p| p.strip_prefix(strip.as_str()).unwrap_or(p).to_owned());
        match groups.iter_mut().find(|(r, _, _)| *r == root) {
            Some((_, t, paths)) => {
                t.push_str(&text);
                paths.push(own);
            }
            None => groups.push((root, text, vec![own])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::GitConsole;

    fn repo() -> (tempdir::Dir, Repository) {
        let dir = tempdir::Dir::new();
        let git = |args: &[&str]| {
            std::process::Command::new("git").current_dir(&dir.0).args(args).output().unwrap();
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.email", "t@t"]);
        git(&["config", "core.autocrlf", "false"]);
        git(&["config", "user.name", "T"]);
        std::fs::write(dir.0.join("a.txt"), "one\ntwo\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "init"]);
        let repository = Repository::discover(&dir.0, GitConsole::default()).unwrap();
        (dir, repository)
    }

    mod tempdir {
        pub struct Dir(pub std::path::PathBuf);
        impl Dir {
            pub fn new() -> Self {
                use std::sync::atomic::{AtomicUsize, Ordering};
                static N: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir()
                    .join(format!("junction-patch-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
                std::fs::create_dir_all(&path).unwrap();
                Self(path)
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                std::fs::remove_dir_all(&self.0).ok();
            }
        }
    }

    #[test]
    fn shelve_and_unshelve_round_trip() {
        let (dir, repository) = repo();
        std::fs::write(dir.0.join("a.txt"), "one\nTWO\n").unwrap();
        std::fs::write(dir.0.join("new.txt"), "fresh\n").unwrap();
        let paths = vec!["a.txt".to_owned(), "new.txt".to_owned()];

        let patch = local_changes(&repository, &paths, false).unwrap();
        assert!(patch.contains("+TWO") && patch.contains("+fresh"));
        // The user's index is untouched.
        assert_eq!(repository.run(["diff", "--cached", "--name-only"]).unwrap(), "");

        let shelf = shelve(&repository, &paths, "work", false).unwrap();
        assert_eq!(std::fs::read_to_string(dir.0.join("a.txt")).unwrap(), "one\ntwo\n");
        assert!(!dir.0.join("new.txt").exists());
        let names: Vec<_> = shelf_files(&repository, &shelf).unwrap().into_iter().map(|f| f.path).collect();
        assert_eq!(names, ["a.txt", "new.txt"]);

        assert_eq!(unshelve(&repository, &shelf, None, false).unwrap(), ApplyOutcome::Clean);
        assert_eq!(std::fs::read_to_string(dir.0.join("new.txt")).unwrap(), "fresh\n");
        assert!(shelves(&repository)[0].deleted);
    }

    #[test]
    fn unshelve_and_remove_takes_files_out_of_the_shelf() {
        let (dir, repository) = repo();
        std::fs::write(dir.0.join("a.txt"), "one\nTWO\n").unwrap();
        std::fs::write(dir.0.join("b.txt"), "bee\n").unwrap();
        git(&dir, &["add", "b.txt"]);
        let shelf = shelve(&repository, &["a.txt".to_owned(), "b.txt".to_owned()], "work", false).unwrap();

        let only_a = vec!["a.txt".to_owned()];
        assert_eq!(unshelve(&repository, &shelf, Some(&only_a), true).unwrap(), ApplyOutcome::Clean);
        let shelf = remove_from_shelf(&repository, &shelf, &only_a).unwrap();
        assert_eq!(std::fs::read_to_string(dir.0.join("a.txt")).unwrap(), "one\nTWO\n");
        assert!(!shelf.deleted);
        let names: Vec<_> = shelf_files(&repository, &shelf).unwrap().into_iter().map(|f| f.path).collect();
        assert_eq!(names, ["b.txt"]);
        assert_eq!(shelves(&repository)[0].commit, shelf.commit);
        assert!(!std::fs::read_to_string(shelf.patch_path(&repository)).unwrap().contains("TWO"));

        // Taking the last file out empties the shelf into Recently Deleted.
        let shelf = remove_from_shelf(&repository, &shelf, &["b.txt".to_owned()]).unwrap();
        assert!(shelf.deleted && shelves(&repository)[0].deleted);
    }

    #[test]
    fn lists_patch_files() {
        let (dir, repository) = repo();
        std::fs::write(dir.0.join("a.txt"), "one\n").unwrap();
        let patch = local_changes(&repository, &["a.txt".to_owned()], false).unwrap();
        let files = files(&repository, &patch).unwrap();
        assert_eq!(files, [PatchFile { path: "a.txt".into(), added: Some(0), removed: Some(1) }]);
    }

    fn git(dir: &tempdir::Dir, args: &[&str]) {
        std::process::Command::new("git").current_dir(&dir.0).args(args).output().unwrap();
    }

    fn porcelain(repository: &Repository) -> String {
        repository.run(["status", "--porcelain"]).unwrap()
    }

    #[test]
    fn commits_a_rename_with_its_old_path() {
        let (dir, repository) = repo();
        git(&dir, &["mv", "a.txt", "b.txt"]);
        let request = crate::git::status::CommitRequest { message: "move".into(), paths: vec!["b.txt".into()], ..Default::default() };
        crate::git::status::commit(&repository, &request).unwrap();
        assert_eq!(porcelain(&repository), "");
        let stat = repository.run(["show", "-M", "--name-status", "--format=", "HEAD"]).unwrap();
        assert!(stat.starts_with("R100\ta.txt\tb.txt"), "{stat}");
    }

    #[test]
    fn unstages_and_rolls_back_both_sides_of_a_rename() {
        let (dir, repository) = repo();
        git(&dir, &["mv", "a.txt", "b.txt"]);
        crate::git::status::unstage(&repository, &["b.txt".to_owned()]).unwrap();
        assert_eq!(repository.run(["diff", "--cached", "--name-only"]).unwrap(), "");
        git(&dir, &["add", "-A"]);
        rollback(&repository, &["b.txt".to_owned()]).unwrap();
        assert_eq!(porcelain(&repository), "");
        assert!(dir.0.join("a.txt").exists() && !dir.0.join("b.txt").exists());
    }

    #[test]
    fn apply_patch_adds_the_files_it_creates() {
        let (dir, repository) = repo();
        std::fs::write(dir.0.join("new.txt"), "fresh\n").unwrap();
        std::fs::write(dir.0.join("a.txt"), "one\nmore\n").unwrap();
        std::fs::write(dir.0.join("stray.txt"), "untracked\n").unwrap();
        let paths = vec!["a.txt".to_owned(), "new.txt".to_owned()];
        let patch = local_changes(&repository, &paths, false).unwrap();
        git(&dir, &["checkout", "--", "a.txt"]);
        std::fs::remove_file(dir.0.join("new.txt")).unwrap();
        let (outcome, added) = apply_adding_new(&repository, &patch, &paths).unwrap();
        assert_eq!((outcome, added), (ApplyOutcome::Clean, vec!["new.txt".to_owned()]));
        assert_eq!(porcelain(&repository), " M a.txt\nA  new.txt\n?? stray.txt\n");
    }

    #[test]
    fn shelves_renames_and_restores_added_files() {
        let (dir, repository) = repo();
        git(&dir, &["mv", "a.txt", "b.txt"]);
        std::fs::write(dir.0.join("new.txt"), "fresh\n").unwrap();
        git(&dir, &["add", "new.txt"]);
        let shelf = shelve(&repository, &["b.txt".to_owned(), "new.txt".to_owned()], "work", false).unwrap();
        assert_eq!(porcelain(&repository), "");
        unshelve(&repository, &shelf, None, false).unwrap();
        assert_eq!(porcelain(&repository), "R  a.txt -> b.txt\nA  new.txt\n");
    }

    fn local_branch(name: &str) -> crate::git::RefName {
        crate::git::RefName {
            kind: crate::git::RefKind::LocalBranch,
            name: name.into(),
            full_name: format!("refs/heads/{name}"),
            target: String::new(),
            upstream: None,
            ahead: 0,
            behind: 0,
        }
    }

    #[test]
    fn checkout_reports_local_changes_and_smart_checkout_restores_them() {
        use crate::git::status::{CheckoutMode, CheckoutOutcome, checkout_with, overwritten_files};
        let (dir, repository) = repo();
        git(&dir, &["checkout", "-q", "-b", "other"]);
        std::fs::write(dir.0.join("a.txt"), "one\nOTHER\n").unwrap();
        git(&dir, &["commit", "-qam", "other"]);
        git(&dir, &["checkout", "-q", "main"]);
        std::fs::write(dir.0.join("a.txt"), "one\nLOCAL\n").unwrap();

        let error = checkout_with(&repository, &local_branch("other"), CheckoutMode::Plain).unwrap_err().to_string();
        assert_eq!(overwritten_files(&error), Some(vec!["a.txt".to_owned()]));

        // The stash comes back with a conflict: checked out, reported, stash kept.
        let outcome = checkout_with(&repository, &local_branch("other"), CheckoutMode::Smart).unwrap();
        assert_eq!(outcome, CheckoutOutcome::RestoredWithConflicts);
        assert_eq!(repository.run(["symbolic-ref", "--short", "HEAD"]).unwrap().trim(), "other");
        assert!(porcelain(&repository).starts_with("UU a.txt"));

        git(&dir, &["reset", "-q", "--hard"]);
        git(&dir, &["checkout", "-q", "main"]);
        std::fs::write(dir.0.join("a.txt"), "one\nLOCAL\n").unwrap();
        checkout_with(&repository, &local_branch("other"), CheckoutMode::Force).unwrap();
        assert_eq!(std::fs::read_to_string(dir.0.join("a.txt")).unwrap(), "one\nOTHER\n");
    }

    #[test]
    fn patches_move_between_project_and_root_paths() {
        let patch = "diff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-x\n+y\n\
diff --git a/old.txt b/new.txt\nsimilarity index 90%\nrename from old.txt\nrename to new.txt\n\
diff --git a/n.txt b/n.txt\nnew file mode 100644\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1 @@\n+--- a/not-a-header\n";
        let project = with_prefix(patch, "libs/core");
        assert!(project.contains("diff --git a/libs/core/src/a.rs b/libs/core/src/a.rs\n"));
        assert!(project.contains("rename to libs/core/new.txt\n"));
        assert!(project.contains("--- /dev/null\n+++ b/libs/core/n.txt\n"));
        assert!(project.contains("+--- a/not-a-header\n"));
        let other = "diff --git a/README b/README\n--- a/README\n+++ b/README\n@@ -1 +1 @@\n-a\n+b\n";
        let both = format!("{project}{other}");
        let groups = split_by_root(&both, |p| match p.strip_prefix("libs/core/") {
            Some(rest) => Some((1, rest.to_owned())),
            None => Some((0, p.to_owned())),
        });
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, 1);
        assert_eq!(groups[0].1, patch);
        assert_eq!(groups[0].2, vec!["src/a.rs", "new.txt", "n.txt"]);
        assert_eq!(groups[1], (0, other.to_owned(), vec!["README".to_owned()]));
    }
}
