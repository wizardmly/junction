//! Refactor › Rename on a source package's folder, as Android Studio
//! renames a package: its name's last segment wherever the whole name is
//! written (package statements, imports, qualified references, class names
//! in XML, the build file's namespace).

use std::path::Path;

use regex::Regex;

use super::nav::position;
use super::service::RenameTarget;
use super::text_search::{SearchContext, TextQuery};
use crate::domain::rename::{Occurrence, package_of};

pub(super) const NAMESPACE: &str = r#"\bnamespace\s*=?\s*["']([\w.]+)["']"#;

pub(super) fn target(root: &Path, files: &[String], dir: &str) -> Result<RenameTarget, String> {
    let (source_root, package) = package_of(dir).ok_or("Cannot perform refactoring.\nNot a package.")?;
    let (parent, name) = package.rsplit_once('.').map_or(("", package.as_str()), |(p, n)| (p, n));
    let mut occurrences = Vec::new();
    let mut found = |path: &str, text: &str, at: usize| {
        let (line, col) = position(text, at);
        let line_text = text.lines().nth(line as usize).unwrap_or_default().trim().to_owned();
        // The application id is the app's identity in stores, not its package.
        if !line_text.starts_with("applicationId") {
            occurrences.push(Occurrence { path: path.to_owned(), line, col, text: line_text, code: true, other: None });
        }
    };
    let pattern = format!(r"\b{}\b", regex::escape(&package));
    let re = Regex::new(&pattern).map_err(|e| e.to_string())?;
    let query = TextQuery { text: pattern, case_sensitive: true, whole_words: false, regex: true, mask: None, context: SearchContext::Anywhere };
    let hits = super::text_search::search(root, files, &query, &re, 20000, &std::sync::atomic::AtomicBool::new(false));
    if hits.matches.len() >= 20000 {
        return Err(format!("Cannot perform refactoring.\n'{package}' has too many usages."));
    }
    let mut paths: Vec<&str> = hits.matches.iter().map(|m| m.path.as_str()).filter(|p| names_packages(p)).collect();
    paths.sort_unstable();
    paths.dedup();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        for m in re.find_iter(&text) {
            // Not the tail of a longer name (`x.com.example`).
            if !text[..m.start()].ends_with('.') {
                found(path, &text, m.end() - name.len());
            }
        }
    }
    // A manifest names classes relative to its module's namespace (`.profile.Page`).
    let namespace = Regex::new(NAMESPACE).map_err(|e| e.to_string())?;
    for build in files.iter().filter(|f| f.ends_with("build.gradle") || f.ends_with("build.gradle.kts")) {
        let Ok(text) = std::fs::read_to_string(root.join(build)) else { continue };
        let Some(namespace) = namespace.captures(&text).map(|c| c[1].to_owned()) else { continue };
        let Some(relative) = parent.strip_prefix(namespace.as_str()).map(|r| format!("{r}.{name}")).or_else(|| (parent == namespace).then(|| format!(".{name}"))) else { continue };
        if !relative.starts_with('.') {
            continue;
        }
        let module = build.rsplit_once('/').map_or("", |(dir, _)| dir);
        let written = Regex::new(&format!(r#"="{}["./]"#, regex::escape(&relative))).map_err(|e| e.to_string())?;
        for path in files.iter().filter(|f| f.ends_with(".xml") && (module.is_empty() || f.starts_with(&format!("{module}/")))) {
            let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
            for m in written.find_iter(&text) {
                found(path, &text, m.end() - 1 - name.len());
            }
        }
    }
    occurrences.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
    occurrences.dedup_by(|a, b| (&a.path, a.line, a.col) == (&b.path, b.line, b.col));
    Ok(RenameTarget { name: name.to_owned(), kind: "package".into(), declaration: format!("{source_root}/{}", package.replace('.', "/")), occurrences })
}

/// Files that write package names as references.
fn names_packages(path: &str) -> bool {
    [".kt", ".java", ".kts", ".gradle", ".xml", ".pro", ".properties"].iter().any(|ext| path.ends_with(ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_packages_name_wherever_it_is_written() {
        let dir = std::env::temp_dir().join(format!("junction-package-rename-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        write("app/build.gradle.kts", "android {\n    namespace = \"a.app\"\n    applicationId = \"a.app.ui\"\n}\n");
        write("app/src/main/java/a/app/ui/Page.kt", "package a.app.ui\n\nclass Page\n");
        write("app/src/main/java/a/app/Main.kt", "package a.app\n\nimport a.app.ui.Page\nimport a.app.uix.Other\nval p = a.app.ui.Page()\nval q = x.a.app.ui.Page()\n");
        write("app/src/main/AndroidManifest.xml", "<activity android:name=\".ui.Page\" android:label=\".uix\" />\n<activity android:name=\"a.app.ui.Page\"/>\n");
        let files: Vec<String> = ["app/build.gradle.kts", "app/src/main/java/a/app/ui/Page.kt", "app/src/main/java/a/app/Main.kt", "app/src/main/AndroidManifest.xml"].map(String::from).into();
        let found = target(&dir, &files, "app/src/main/java/a/app/ui").unwrap();
        let at: Vec<(&str, u32, u32)> = found.occurrences.iter().map(|o| (o.path.rsplit('/').next().unwrap(), o.line, o.col)).collect();
        assert_eq!(at, [("AndroidManifest.xml", 0, 25), ("AndroidManifest.xml", 1, 30), ("Main.kt", 2, 13), ("Main.kt", 4, 14), ("Page.kt", 0, 14)]);
        assert_eq!((found.kind.as_str(), found.name.as_str()), ("package", "ui"));
        assert!(target(&dir, &files, "app/src/main/java").is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
