//! The project's files on disk, for refactorings: a renamed file moves
//! with `git mv` when tracked, so Git sees a rename.

use std::path::PathBuf;

use crate::git::Repository;
use crate::domain::line_edit::{crlf_of, with_separators};
use crate::domain::project_files::ProjectFiles;

/// Removes the folder and those under it that hold no file.
pub fn remove_empty_folders(folder: &std::path::Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            remove_empty_folders(&entry.path());
        }
    }
    let _ = std::fs::remove_dir(folder);
}

#[derive(Clone)]
pub struct DiskFiles {
    pub root: PathBuf,
    pub repository: Option<Repository>,
}

impl ProjectFiles for DiskFiles {
    fn read(&self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(self.root.join(path)).map_err(|e| format!("{path}: {e}"))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let file = self.root.join(path);
        // A refactoring may write into a new package's folder.
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
        }
        // A file with CRLF line breaks keeps them, whatever was inserted.
        let crlf = std::fs::read_to_string(&file).is_ok_and(|old| crlf_of(&old) == Some(true));
        std::fs::write(file, with_separators(text, crlf).as_bytes()).map_err(|e| format!("{path}: {e}"))
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        std::fs::remove_file(self.root.join(path)).map_err(|e| format!("{path}: {e}"))
    }

    fn exists(&self, path: &str) -> bool {
        self.root.join(path).exists()
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        let (source, dest) = (self.root.join(from), self.root.join(to));
        if dest.exists() {
            return Err(format!("{to} already exists"));
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{to}: {e}"))?;
        }
        crate::git::ops::rename_path(self.repository.as_ref(), from, &source, &dest);
        if !dest.exists() {
            return Err(format!("Cannot rename {from}"));
        }
        // Folders a move left empty go with it.
        for folder in source.ancestors().skip(1).take_while(|f| *f != self.root) {
            if std::fs::remove_dir(folder).is_err() {
                break;
            }
        }
        Ok(())
    }

    fn list(&self) -> Vec<String> {
        crate::index::store::list_files(&self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_keeps_a_files_crlf() {
        let root = std::env::temp_dir().join(format!("junction-crlf-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("A.kt"), "a\r\nb\r\n").unwrap();
        let files = DiskFiles { root: root.clone(), repository: None };
        files.write("A.kt", "a\nimport x\r\nb\r\n").unwrap();
        assert_eq!(std::fs::read_to_string(root.join("A.kt")).unwrap(), "a\r\nimport x\r\nb\r\n");
        std::fs::remove_dir_all(root).unwrap();
    }
}
