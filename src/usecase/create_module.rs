//! New Module: reads what the project has, then writes the module and the
//! changes to the project's own scripts and version catalog.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::domain::new_module::{self, NewModule, Project, CATALOG_PATH};
use crate::domain::new_project::ProjectWriter;
use crate::domain::project_files::ProjectFiles;

/// The first of these the project has, with its text.
fn first(files: &dyn ProjectFiles, names: &[&str]) -> Option<(String, String)> {
    names.iter().find_map(|name| Some(((*name).to_owned(), files.read(name).ok()?)))
}

/// The application module's build script: `app`'s, else the first included
/// module's that applies the plugin.
fn app_build(files: &dyn ProjectFiles, settings: &str) -> Option<String> {
    static INCLUDED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"["']:([\w.\-:]+)["']"#).unwrap());
    let dirs = std::iter::once("app".to_owned()).chain(INCLUDED.captures_iter(settings).map(|c| c[1].replace(':', "/")));
    dirs.filter_map(|dir| first(files, &[&format!("{dir}/build.gradle.kts"), &format!("{dir}/build.gradle")]))
        .map(|(_, text)| text)
        .find(|text| ["com.android.application", "android.application", "androidApplication"].iter().any(|id| text.contains(id)))
}

pub fn read_project(files: &dyn ProjectFiles) -> Result<Project, String> {
    let settings = first(files, &["settings.gradle.kts", "settings.gradle"]).ok_or("This project has no Gradle settings script")?;
    Ok(Project {
        root_build: first(files, &["build.gradle.kts", "build.gradle"]),
        catalog: files.read(CATALOG_PATH).ok(),
        app_build: app_build(files, &settings.1),
        settings,
    })
}

/// Why Finish can't go on, the folder on disk included.
pub fn problem(writer: &dyn ProjectWriter, root: &Path, project: &Project, module: &NewModule) -> Option<String> {
    new_module::error(module, &project.settings.1).or_else(|| {
        let dir = new_module::module_dir(&module.name);
        (!writer.is_free(&root.join(&dir))).then(|| format!("'{dir}' already exists and is not empty"))
    })
}

/// Creates the module; the files written, relative to the project.
pub fn create(files: &dyn ProjectFiles, writer: &dyn ProjectWriter, root: &Path, module: &NewModule) -> Result<Vec<String>, String> {
    // Read again: the scripts may have changed since the dialog opened.
    let project = read_project(files)?;
    if let Some(problem) = problem(writer, root, &project, module) {
        return Err(problem);
    }
    let mut written = Vec::new();
    for file in new_module::files(module, &project) {
        writer.write(&root.join(&file.path), &file.text)?;
        written.push(file.path);
    }
    Ok(written)
}
