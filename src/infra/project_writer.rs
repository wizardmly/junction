//! Writes a new project to disk, with the Gradle wrapper built into the IDE.

use std::path::Path;

use crate::domain::new_project::ProjectWriter;

/// The wrapper's files, from `assets/gradle-wrapper` (see its README).
const WRAPPER: &[(&str, &[u8])] = &[
    ("gradlew", include_bytes!("../../assets/gradle-wrapper/gradlew")),
    ("gradlew.bat", include_bytes!("../../assets/gradle-wrapper/gradlew.bat")),
    ("gradle/wrapper/gradle-wrapper.jar", include_bytes!("../../assets/gradle-wrapper/gradle-wrapper.jar")),
    ("gradle/wrapper/gradle-wrapper.properties", include_bytes!("../../assets/gradle-wrapper/gradle-wrapper.properties")),
];

pub struct DiskProjectWriter;

fn put(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Cannot create '{}': {e}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    std::fs::write(path, bytes).map_err(failed)
}

impl ProjectWriter for DiskProjectWriter {
    fn is_free(&self, dir: &Path) -> bool {
        match std::fs::read_dir(dir) {
            Ok(mut entries) => entries.next().is_none(),
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        }
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        put(path, text.as_bytes())
    }

    fn write_wrapper(&self, dir: &Path) -> Result<(), String> {
        for (name, bytes) in WRAPPER {
            put(&dir.join(name), bytes)?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let script = dir.join("gradlew");
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).map_err(|e| format!("Cannot make '{}' executable: {e}", script.display()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::new_project::{default_package, NewProject, Template};
    use crate::usecase::create_project::{create, problem};

    #[test]
    fn creates_a_project_with_its_wrapper() {
        let root = std::env::temp_dir().join(format!("junction-new-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let project = NewProject { template: Template::EmptyActivity, name: "Demo".into(), package: default_package("Demo"), location: root.join("Demo"), min_sdk: 26 };
        let first = create(&DiskProjectWriter, &project, Some(Path::new("/opt/sdk"))).unwrap().unwrap();
        let dir = &project.location;
        assert!(dir.join(first).is_file());
        assert!(dir.join("local.properties").is_file());
        assert!(std::fs::read(dir.join("gradle/wrapper/gradle-wrapper.jar")).unwrap().starts_with(b"PK"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(dir.join("gradlew")).unwrap().permissions().mode() & 0o111, 0o111);
        }
        // The second time the folder is taken.
        assert!(problem(&DiskProjectWriter, &project).is_some_and(|p| p.contains("not empty")));
        assert!(create(&DiskProjectWriter, &project, None).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
