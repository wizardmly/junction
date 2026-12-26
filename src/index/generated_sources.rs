//! The sources a build generates — `BuildConfig`, Wire and protobuf
//! messages, SafeArgs directions, Dagger / Hilt / Room classes. Android
//! Studio takes them from `build/generated/` as source roots; `build/` is
//! git-ignored, so they are indexed like a library's: read-only.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::libraries::Library;

/// Per module.
const MAX_FILES: usize = 20_000;

/// Generated folders whose classes are navigated another way (binding
/// classes go to their layout) or aren't sources.
const SKIP: &[&str] = &["data_binding_base_class_source_out", "data_binding_trigger", "dataBinding", "viewBinding"];

/// Where a module of the project (a folder with a build file) keeps them.
fn roots(root: &Path, files: &[String]) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for file in files {
        let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
        let generated = match name {
            "build.gradle" | "build.gradle.kts" => "build/generated",
            "pom.xml" => "target/generated-sources",
            _ => continue,
        };
        let path = root.join(dir).join(generated);
        if path.is_dir() {
            out.push((format!(":{}", dir.replace('/', ":")), path));
        }
    }
    out
}

/// The folders under `dir`, itself first, that can hold sources.
fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![dir.to_path_buf()];
    let mut next = 0;
    while next < out.len() && out.len() < MAX_FILES {
        let Ok(entries) = std::fs::read_dir(&out[next]) else {
            next += 1;
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) && !SKIP.contains(&entry.file_name().to_string_lossy().as_ref()) {
                out.push(entry.path());
            }
        }
        next += 1;
    }
    out
}

/// Changes when a build adds or removes generated files.
pub fn stamp(root: &Path, files: &[String]) -> String {
    let mut out = String::new();
    for (_, generated) in roots(root, files) {
        let mut all = folders(&generated);
        all.sort();
        for folder in all {
            if let Some((_, mtime)) = super::store::stat(&folder) {
                out.push_str(&format!("{}:{mtime};", folder.display()));
            }
        }
    }
    out
}

/// One generated source, and how good a copy of its class it is.
struct Source {
    path: PathBuf,
    /// Of a debug variant and not of its tests, then the newest.
    rank: (bool, SystemTime),
}

fn rank(generated: &Path, path: &Path) -> (bool, SystemTime) {
    let under = path.strip_prefix(generated).unwrap_or(path).to_string_lossy().replace('\\', "/");
    let debug = under.split('/').any(|part| part == "debug" || part.ends_with("Debug"));
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    (debug, modified)
}

/// The `package` a source declares.
fn package(path: &Path) -> String {
    use std::io::Read as _;
    let mut head = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        file.take(8 * 1024).read_to_end(&mut head).ok();
    }
    String::from_utf8_lossy(&head)
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("package "))
        .map(|name| name.trim().trim_end_matches(';').trim_end().to_owned())
        .unwrap_or_default()
}

/// Each module's generated sources; of a class several variants generate,
/// one copy. Files already in the project (`build/` not ignored) are left out.
pub fn discover(root: &Path, files: &[String]) -> Vec<Library> {
    let own: HashSet<&str> = files.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for (module, generated) in roots(root, files) {
        let mut classes: HashMap<(String, String), Source> = HashMap::new();
        for folder in folders(&generated) {
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !(name.ends_with(".java") || name.ends_with(".kt")) || classes.len() >= MAX_FILES {
                    continue;
                }
                let path = entry.path();
                let relative = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                if own.contains(relative.as_str()) {
                    continue;
                }
                let source = Source { rank: rank(&generated, &path), path };
                match classes.entry((package(&source.path), name)) {
                    std::collections::hash_map::Entry::Occupied(mut kept) if kept.get().rank < source.rank => {
                        kept.insert(source);
                    }
                    std::collections::hash_map::Entry::Occupied(_) => {}
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(source);
                    }
                }
            }
        }
        if classes.is_empty() {
            continue;
        }
        out.push(Library {
            name: format!("Generated sources of {module}"),
            group: GROUP,
            root: generated,
            root_label: None,
            location: None,
            only: Some(classes.into_values().map(|s| s.path).collect()),
            exclude: Vec::new(),
            aar: None,
        });
    }
    out
}

/// The [`Library::group`] of generated sources.
pub const GROUP: &str = "Generated";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_copy_of_each_generated_class() {
        let dir = std::env::temp_dir().join(format!("junction-generated-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |file: &str, text: &str| {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("app/build.gradle.kts", "");
        let config = "/** Generated. */\npackage com.x;\npublic final class BuildConfig {}\n";
        write("app/build/generated/source/buildConfig/release/com/x/BuildConfig.java", config);
        write("app/build/generated/source/buildConfig/debug/com/x/BuildConfig.java", config);
        write("app/build/generated/ksp/debug/kotlin/com/y/BuildConfig.kt", "package com.y\n");
        write("app/build/generated/data_binding_base_class_source_out/debug/out/com/x/databinding/MainBinding.java", "package com.x.databinding;\n");
        let files = vec!["app/build.gradle.kts".to_owned()];

        let found = discover(&dir, &files);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Generated sources of :app");
        let mut kept: Vec<String> = found[0].only.iter().flatten().map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
        kept.sort();
        assert_eq!(kept, ["app/build/generated/ksp/debug/kotlin/com/y/BuildConfig.kt", "app/build/generated/source/buildConfig/debug/com/x/BuildConfig.java"]);

        let before = stamp(&dir, &files);
        std::thread::sleep(std::time::Duration::from_millis(20));
        write("app/build/generated/source/buildConfig/debug/com/x/Other.java", "package com.x;\n");
        assert_ne!(before, stamp(&dir, &files));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
