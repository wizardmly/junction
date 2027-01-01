//! A project's files on disk in one number: another program changed them
//! (or ran Git) when it changes. Only reads what the file system keeps
//! about each file, never the contents.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// When a file or folder was last written, and a file's size; None when
/// there is none.
pub type Stamp = Option<(SystemTime, u64)>;

pub fn stamp(path: &Path) -> Stamp {
    let data = std::fs::metadata(path).ok()?;
    Some((data.modified().ok()?, if data.is_dir() { 0 } else { data.len() }))
}

/// The files and folders watched one by one, as they were last seen.
#[derive(Default)]
pub struct Watched {
    seen: HashMap<PathBuf, Stamp>,
    /// Gone at the last look: another program may be writing it anew.
    missing: HashSet<PathBuf>,
}

impl Watched {
    /// Which of `looked` differ from the last look, and whether each was
    /// seen before. One that went counts at the second look without it.
    /// What isn't looked at any more is forgotten.
    pub fn changes(&mut self, looked: Vec<(PathBuf, Stamp)>) -> Vec<(PathBuf, bool)> {
        let mut seen = HashMap::with_capacity(looked.len());
        let mut missing = HashSet::new();
        let mut changed = Vec::new();
        for (path, now) in looked {
            match self.seen.get(&path).copied() {
                Some(before) if before == now => {
                    seen.insert(path, now);
                }
                Some(before @ Some(_)) if now.is_none() && !self.missing.contains(&path) => {
                    missing.insert(path.clone());
                    seen.insert(path, before);
                }
                before => {
                    changed.push((path.clone(), before.is_some()));
                    seen.insert(path, now);
                }
            }
        }
        (self.seen, self.missing) = (seen, missing);
        changed
    }
}

/// How deep references nest (`refs/heads/feature/a/b`), at most.
const REFS_DEPTH: usize = 12;

/// The state of `files` (relative to `root`), of the folders they are in
/// (a new or deleted file there), and of the repositories at `git_dirs`.
pub fn fingerprint(root: &Path, files: &[String], git_dirs: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut folders: HashSet<&str> = HashSet::new();
    stat(root, &mut hasher);
    for file in files {
        stat(&root.join(file), &mut hasher);
        let mut at = file.as_str();
        while let Some((folder, _)) = at.rsplit_once('/') {
            if !folders.insert(folder) {
                break;
            }
            stat(&root.join(folder), &mut hasher);
            at = folder;
        }
    }
    for git_dir in git_dirs {
        for name in ["HEAD", "index", "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"] {
            stat(&git_dir.join(name), &mut hasher);
        }
        // A worktree's references are its main repository's.
        let common = std::fs::read_to_string(git_dir.join("commondir")).map_or_else(|_| git_dir.clone(), |dir| git_dir.join(dir.trim()));
        stat(&common.join("packed-refs"), &mut hasher);
        references(&common.join("refs"), 0, &mut hasher);
    }
    hasher.finish()
}

fn references(folder: &Path, depth: usize, hasher: &mut DefaultHasher) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        stat(&path, hasher);
        if depth < REFS_DEPTH && entry.file_type().is_ok_and(|t| t.is_dir()) {
            references(&path, depth + 1, hasher);
        }
    }
}

fn stat(path: &Path, hasher: &mut DefaultHasher) {
    path.hash(hasher);
    match std::fs::metadata(path) {
        Ok(data) => {
            let changed = data.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
            // A folder's size says nothing, and differs between systems.
            (changed, if data.is_dir() { 0 } else { data.len() }).hash(hasher);
        }
        Err(_) => 0u8.hash(hasher),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watched_file_that_goes_counts_the_second_time() {
        let at = |n: u64| Some((UNIX_EPOCH, n));
        let file = PathBuf::from("a");
        let mut watched = Watched::default();
        let mut look = |now: Stamp| watched.changes(vec![(file.clone(), now)]);
        assert_eq!(look(at(1)), [(file.clone(), false)]);
        assert_eq!(look(at(1)), []);
        assert_eq!(look(at(2)), [(file.clone(), true)]);
        // Written anew by deleting it first.
        assert_eq!(look(None), []);
        assert_eq!(look(at(3)), [(file.clone(), true)]);
        assert_eq!(look(None), []);
        assert_eq!(look(None), [(file.clone(), true)]);
        assert_eq!(look(None), []);
    }

    #[test]
    fn changes_with_the_files_and_the_repository() {
        let root = std::env::temp_dir().join(format!("junction-disk-state-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let git = root.join(".git");
        for folder in ["app/src", ".git/refs/heads/feature"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("app/src/A.kt"), "class A").unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main").unwrap();
        let files = ["app/src/A.kt".to_owned()];
        let state = || fingerprint(&root, &files, std::slice::from_ref(&git));
        let mut last = state();
        assert_eq!(state(), last, "nothing changed");
        let mut changed = |what: &str| {
            let now = state();
            assert_ne!(now, last, "{what}");
            last = now;
        };
        std::fs::write(root.join("app/src/A.kt"), "class A { }").unwrap();
        changed("a file written");
        std::fs::create_dir(root.join("app/src/ui")).unwrap();
        changed("a new folder");
        std::fs::write(git.join("refs/heads/feature/x"), "0").unwrap();
        changed("a new branch");
        std::fs::remove_file(root.join("app/src/A.kt")).unwrap();
        changed("a file deleted");
        std::fs::remove_dir_all(&root).ok();
    }
}
