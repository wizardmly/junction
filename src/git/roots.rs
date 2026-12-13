//! VCS roots of a project (Settings › Version Control › Directory
//! Mappings): the project's repository, its initialized submodules, nested
//! repositories found under it, and roots the user added or removed.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::Repository;

/// Folders never scanned for nested repositories.
pub const SKIP: [&str; 8] = [".git", "node_modules", "target", "build", ".gradle", ".idea", "Pods", ".dart_tool"];
const MAX_DEPTH: usize = 3;

/// The project's Directory Mappings, kept in `<gitdir>/junction/roots` as
/// `+path` (registered) and `-path` (ignored, not offered again) lines,
/// paths relative to the project, and `auto=0` when "Enable automatic
/// mapping detection" is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mappings {
    pub added: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    /// IntelliJ's "Enable automatic mapping detection": nested repositories
    /// become roots by themselves; off, they're offered in a balloon.
    pub auto: bool,
}

impl Default for Mappings {
    fn default() -> Self {
        Mappings { added: Vec::new(), removed: Vec::new(), auto: true }
    }
}

/// Where a project's mappings live: in its repository, or (a folder that
/// only holds repositories) in Junction's config folder, keyed by its path.
pub(crate) fn mappings_file(project: &Path) -> Option<PathBuf> {
    match Repository::discover(project, Default::default()) {
        Ok(repository) if repository.root() == project => Some(repository.git_dir().join("junction").join("roots")),
        _ => {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            project.hash(&mut hasher);
            let name = project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Some(crate::settings::config_dir()?.join("folder-roots").join(format!("{name}-{:016x}", hasher.finish())))
        }
    }
}

fn load_mappings(file: Option<&Path>) -> Mappings {
    let text = file.and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let mut mappings = Mappings::default();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix('+') {
            mappings.added.push(PathBuf::from(p));
        } else if let Some(p) = line.strip_prefix('-') {
            mappings.removed.push(PathBuf::from(p));
        } else if line == "auto=0" {
            mappings.auto = false;
        }
    }
    mappings
}

fn save_mappings(file: Option<&Path>, mappings: &Mappings) -> Result<()> {
    let path = file.ok_or_else(|| anyhow::anyhow!("No folder to keep the mappings in"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = String::new();
    for p in &mappings.added {
        text.push_str(&format!("+{}\n", p.display()));
    }
    for p in &mappings.removed {
        text.push_str(&format!("-{}\n", p.display()));
    }
    if !mappings.auto {
        text.push_str("auto=0\n");
    }
    std::fs::write(path, text)?;
    Ok(())
}

/// Nested repositories under `root` (not `root` itself), shallowest first.
fn scan_nested(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut queue = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = queue.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut children: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !SKIP.contains(&e.file_name().to_string_lossy().as_ref()))
            .map(|e| e.path())
            .collect();
        children.sort();
        for child in children {
            if child.join(".git").exists() {
                found.push(child.clone());
            }
            if depth + 1 < MAX_DEPTH {
                queue.push((child, depth + 1));
            }
        }
    }
    found.sort_by(|a, b| a.components().count().cmp(&b.components().count()).then_with(|| a.cmp(b)));
    found
}

impl Mappings {
    /// Project first, then automatically detected roots, then explicit mappings.
    fn resolve(&self, project: &Path, nested: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut roots = Vec::new();
        let mut invalid = Vec::new();
        if project.join(".git").exists() {
            roots.push(project.to_path_buf());
        }
        if self.auto {
            for path in nested {
                if !self.removed.iter().any(|r| project.join(r) == *path) {
                    roots.push(path.clone());
                }
            }
        }
        for added in &self.added {
            let path = if added.is_absolute() { added.clone() } else { project.join(added) };
            if !path.join(".git").exists() {
                invalid.push(path);
            } else if !roots.contains(&path) {
                roots.push(path);
            }
        }
        (roots, invalid)
    }

    fn detected(&self, project: &Path) -> Vec<PathBuf> {
        let nested = if self.auto { scan_nested(project) } else { Vec::new() };
        self.resolve(project, &nested).0
    }
}

/// Callers that only need registered roots can skip walking the project
/// when automatic detection is off.
pub fn detect(project: &Path) -> Vec<PathBuf> {
    load_mappings(mappings_file(project).as_deref()).detected(project)
}

/// One mapping lookup and directory walk per scan. The settings dialog and
/// index include ignored repositories among the unmapped roots.
pub struct Scan {
    pub file: Option<PathBuf>,
    pub mappings: Mappings,
    pub roots: Vec<PathBuf>,
    pub invalid: Vec<PathBuf>,
    pub unmapped: Vec<PathBuf>,
}

pub fn scan(project: &Path) -> Scan {
    let file = mappings_file(project);
    let mappings = load_mappings(file.as_deref());
    let mut nested = scan_nested(project);
    let (roots, invalid) = mappings.resolve(project, &nested);
    let registered: std::collections::HashSet<_> = roots.iter().collect();
    nested.retain(|p| !registered.contains(p));
    Scan { file, mappings, roots, invalid, unmapped: nested }
}

/// Only offer new repositories when automatic detection is off. Ignored
/// roots stay available in Settings without triggering another balloon.
pub fn for_reload(project: &Path) -> (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) {
    let Scan { roots, invalid, mut unmapped, mappings, .. } = scan(project);
    if mappings.auto {
        unmapped.clear();
    } else {
        unmapped.retain(|p| !mappings.removed.iter().any(|r| project.join(r) == *p));
    }
    (roots, unmapped, invalid)
}

/// Turns "Enable automatic mapping detection" on or off.
pub fn set_auto(project: &Path, auto: bool) -> Result<()> {
    // Turning detection off keeps the roots it found, as explicit mappings
    // (IntelliJ's mappings stay; only new repositories are no longer added).
    let file = mappings_file(project);
    let mut mappings = load_mappings(file.as_deref());
    let detected = if auto { Vec::new() } else { mappings.detected(project) };
    for root in detected.into_iter().filter(|r| r != project) {
        let relative = root.strip_prefix(project).map(PathBuf::from).unwrap_or(root);
        if !mappings.added.contains(&relative) {
            mappings.added.push(relative);
        }
    }
    mappings.auto = auto;
    save_mappings(file.as_deref(), &mappings)
}

/// Registers roots (Add Roots), or stops offering them (Ignore).
pub fn register(project: &Path, roots: &[PathBuf], add: bool) -> Result<()> {
    let file = mappings_file(project);
    let mut mappings = load_mappings(file.as_deref());
    for root in roots {
        let relative = root.strip_prefix(project).map(PathBuf::from).unwrap_or_else(|_| root.clone());
        mappings.added.retain(|p| *p != relative);
        mappings.removed.retain(|p| *p != relative);
        if add { mappings.added.push(relative) } else { mappings.removed.push(relative) }
    }
    save_mappings(file.as_deref(), &mappings)
}

/// The short label IntelliJ shows for a root: its path relative to the
/// project, or the folder name for the project itself.
pub fn label(project: &Path, root: &Path) -> String {
    if root == project {
        return project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| root.display().to_string());
    }
    root.strip_prefix(project).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| root.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_nested_repositories_and_applies_mappings() {
        let dir = std::env::temp_dir().join(format!("junction-test-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["", "libs/a", "libs/b", "node_modules/x", "deep/one/two/three"] {
            let p = dir.join(sub);
            std::fs::create_dir_all(&p).unwrap();
            std::process::Command::new("git").args(["init", "-q"]).current_dir(&p).output().unwrap();
        }
        let nested = scan_nested(&dir);
        assert_eq!(nested, vec![dir.join("libs/a"), dir.join("libs/b")]);

        let repo = Repository::discover(&dir, crate::git::GitConsole::default()).unwrap();
        let file = mappings_file(repo.root());
        let mappings = Mappings { added: vec![PathBuf::from("deep/one/two/three"), PathBuf::from("gone")], removed: vec![PathBuf::from("libs/b")], auto: true };
        save_mappings(file.as_deref(), &mappings).unwrap();
        // Automatic detection: nested repositories are roots unless removed.
        let (paths, offered, invalid) = for_reload(repo.root());
        assert_eq!(paths, vec![repo.root().to_path_buf(), repo.root().join("libs/a"), repo.root().join("deep/one/two/three")]);
        assert!(offered.is_empty());
        assert_eq!(invalid, vec![repo.root().join("gone")]);
        let settings = scan(repo.root());
        assert_eq!(settings.roots, paths);
        assert_eq!(settings.invalid, invalid);
        assert_eq!(settings.unmapped, vec![repo.root().join("libs/b")]);
        assert!(settings.mappings.auto);
        // Off: the roots found so far stay mapped; new ones are offered and
        // used once registered.
        set_auto(repo.root(), false).unwrap();
        assert_eq!(detect(repo.root()), vec![repo.root().to_path_buf(), repo.root().join("deep/one/two/three"), repo.root().join("libs/a")]);
        assert!(for_reload(repo.root()).1.is_empty());
        let c = repo.root().join("libs/c");
        std::fs::create_dir_all(&c).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&c).output().unwrap();
        let settings = scan(repo.root());
        assert!(!settings.mappings.auto);
        assert_eq!(settings.unmapped, vec![repo.root().join("libs/b"), c.clone()]);
        let (paths, offered, invalid) = for_reload(repo.root());
        assert_eq!(paths, settings.roots);
        assert_eq!(offered, vec![c.clone()]);
        assert_eq!(invalid, vec![repo.root().join("gone")]);
        register(repo.root(), &[c.clone()], true).unwrap();
        let roots = detect(repo.root());
        assert_eq!(roots, vec![repo.root().to_path_buf(), repo.root().join("deep/one/two/three"), repo.root().join("libs/a"), c]);
        assert!(for_reload(repo.root()).1.is_empty());
        assert_eq!(label(repo.root(), &roots[2]), "libs/a");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_of_repositories_has_only_the_nested_roots() {
        let dir = std::env::temp_dir().join(format!("junction-test-folder-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["app", "lib", "docs/site"] {
            let p = dir.join(sub);
            std::fs::create_dir_all(&p).unwrap();
            std::process::Command::new("git").args(["init", "-q"]).current_dir(&p).output().unwrap();
        }
        std::fs::create_dir_all(dir.join("plain")).unwrap();
        assert_eq!(detect(&dir), vec![dir.join("app"), dir.join("lib"), dir.join("docs/site")]);
        register(&dir, &[dir.join("lib")], false).unwrap();
        assert_eq!(detect(&dir), vec![dir.join("app"), dir.join("docs/site")]);
        assert!(for_reload(&dir).1.is_empty());
        assert_eq!(scan(&dir).unmapped, vec![dir.join("lib")]);
        let _ = std::fs::remove_file(mappings_file(&dir).unwrap());
        assert_eq!(label(&dir, &dir.join("docs/site")), "docs/site");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
