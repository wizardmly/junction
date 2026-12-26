//! A project's files on disk in one number: another program changed them
//! (or ran Git) when it changes. Only reads what the file system keeps
//! about each file, never the contents.

use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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
