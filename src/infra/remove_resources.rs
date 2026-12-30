//! The disk side of Remove Unused Resources: what the libraries declare,
//! and taking the chosen resources out of the project (and putting them
//! back, for Undo).

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::domain::android_resources::{file_resource, parse_values, values_folder, Declaration};
use crate::domain::unused_resources::remove_entries;

/// The resources the libraries' AARs declare, under paths outside the
/// project: what the project has of the same name overrides them.
pub fn library_declarations(aars: &[PathBuf]) -> Vec<Declaration> {
    let mut out = Vec::new();
    for aar in aars {
        let Some(mut zip) = std::fs::File::open(aar).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else { continue };
        let names: Vec<String> = zip.file_names().filter(|n| n.starts_with("res/")).map(str::to_owned).collect();
        for name in names {
            let path: std::sync::Arc<str> = format!("{}/{name}", aar.display()).into();
            let folder: std::sync::Arc<str> = name.split('/').nth(1).unwrap_or_default().into();
            let declaration = |resource| Declaration { resource, path: path.clone(), folder: folder.clone(), line: 0, col: 0, value: None };
            if values_folder(&path).is_some() {
                let mut text = String::new();
                if zip.by_name(&name).is_ok_and(|mut f| f.read_to_string(&mut text).is_ok()) {
                    out.extend(parse_values(&text).into_iter().map(|(resource, ..)| declaration(resource)));
                }
            } else if let Some((resource, _)) = file_resource(&path) {
                out.push(declaration(resource));
            }
        }
    }
    out
}

/// What a removal changed, for Undo.
pub struct Removed {
    /// Each file's path, its bytes before, and after (None: deleted).
    files: Vec<(String, Vec<u8>, Option<Vec<u8>>)>,
}

impl Removed {
    pub fn paths(&self) -> Vec<String> {
        self.files.iter().map(|f| f.0.clone()).collect()
    }
}

/// Removes what is at each `(path, line, col)`: a values file's entry, or
/// the resource file itself. A values file left empty goes too. Nothing is
/// written unless everything can be read.
pub fn remove(root: &Path, places: &[(String, u32, u32)]) -> Result<Removed, String> {
    let mut by_file: BTreeMap<&str, Vec<(u32, u32)>> = BTreeMap::new();
    for (path, line, col) in places {
        by_file.entry(path).or_default().push((*line, *col));
    }
    let mut files = Vec::new();
    for (path, at) in by_file {
        let before = std::fs::read(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        let after = if values_folder(path).is_some() {
            let text = String::from_utf8(before.clone()).map_err(|_| format!("{path}: not UTF-8"))?;
            remove_entries(&text, &at).map(String::into_bytes)
        } else {
            None
        };
        files.push((path.to_owned(), before, after));
    }
    for (path, _, after) in &files {
        let full = root.join(path);
        match after {
            Some(bytes) => std::fs::write(full, bytes),
            None => std::fs::remove_file(full),
        }
        .map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(Removed { files })
}

/// Puts everything back, unless a file has changed since.
pub fn undo(root: &Path, removed: &Removed) -> Result<(), String> {
    for (path, _, after) in &removed.files {
        if std::fs::read(root.join(path)).ok() != *after {
            return Err(format!("Cannot undo: {path} has changed since"));
        }
    }
    for (path, before, _) in &removed.files {
        let full = root.join(path);
        // The last file of a folder can have taken the folder along.
        if let Some(folder) = full.parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{path}: {e}"))?;
        }
        std::fs::write(full, before).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_and_puts_back() {
        let dir = std::env::temp_dir().join(format!("junction-unused-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("res/values")).unwrap();
        std::fs::create_dir_all(dir.join("res/drawable")).unwrap();
        let strings = "<resources>\n    <string name=\"a\">a</string>\n    <string name=\"b\">b</string>\n</resources>\n";
        std::fs::write(dir.join("res/values/strings.xml"), strings).unwrap();
        std::fs::write(dir.join("res/drawable/x.png"), [0x89, 0x50]).unwrap();
        let removed = remove(&dir, &[("res/values/strings.xml".into(), 1, 18), ("res/drawable/x.png".into(), 0, 0)]).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("res/values/strings.xml")).unwrap(), "<resources>\n    <string name=\"b\">b</string>\n</resources>\n");
        assert!(!dir.join("res/drawable/x.png").exists());
        undo(&dir, &removed).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("res/values/strings.xml")).unwrap(), strings);
        assert_eq!(std::fs::read(dir.join("res/drawable/x.png")).unwrap(), [0x89, 0x50]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
