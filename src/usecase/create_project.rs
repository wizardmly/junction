//! New Project: writes a template's files and the Gradle wrapper.

use std::path::Path;

use crate::domain::new_project::{self, NewProject, ProjectWriter};

/// Why Finish can't go on, the folder on disk included.
pub fn problem(writer: &dyn ProjectWriter, project: &NewProject) -> Option<String> {
    new_project::error(project).or_else(|| (!writer.is_free(&project.location)).then(|| format!("'{}' already exists and is not empty", project.location.display())))
}

/// Creates the project; the file to show in it, relative to its folder.
/// `sdk` goes to `local.properties`.
pub fn create(writer: &dyn ProjectWriter, project: &NewProject, sdk: Option<&Path>) -> Result<Option<String>, String> {
    if let Some(problem) = problem(writer, project) {
        return Err(problem);
    }
    let dir = &project.location;
    for file in new_project::files(project) {
        writer.write(&dir.join(&file.path), &file.text)?;
    }
    if let Some(sdk) = sdk {
        writer.write(&dir.join("local.properties"), &new_project::local_properties(sdk))?;
    }
    writer.write_wrapper(dir)?;
    Ok(new_project::first_file(project))
}
