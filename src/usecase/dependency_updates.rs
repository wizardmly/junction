//! The newer-version check on a Gradle file (Android Studio's
//! GradleDependency / NewerVersionAvailable lint): each pinned dependency
//! or plugin version with a newer release gets a warning, and Alt+Enter
//! offers "Change to …".

use std::collections::HashMap;

use crate::domain::dependency_versions::{self as versions, VersionSite, VersionSource};
use crate::domain::diagnostics::{Fix, Origin, Pos, Problem, Severity};
use crate::domain::version_catalog::{self as catalog, Catalog};

#[cfg(test)]
pub fn sites(path: &str, text: &str) -> Vec<VersionSite> {
    sites_with(path, text, &[])
}

/// The sites to check in a file: a catalog's pinned versions, or a build
/// script's, or a `buildSrc` file's dependency strings and the version
/// constants that the buildSrc files (this one and `others`' texts) build
/// dependency strings from. Other files have none.
pub fn sites_with(path: &str, text: &str, others: &[String]) -> Vec<VersionSite> {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    if let Some(name) = catalog::name_of(file_name) {
        return versions::catalog_sites(&Catalog::parse(name, path, text));
    }
    if catalog::is_build_script(path) {
        return versions::script_sites(text);
    }
    // `buildSrc` constants (`const val coreKtx = "g:a:v"`) are dependency
    // strings too.
    if is_build_source(path) {
        let mut found: Vec<VersionSite> = versions::script_sites(text).into_iter().filter(|s| !s.plugin).collect();
        let all: Vec<&str> = std::iter::once(text).chain(others.iter().map(String::as_str)).collect();
        found.extend(versions::constant_sites(text, &all));
        found.sort_by_key(|s| s.range.start);
        return found;
    }
    Vec::new()
}

/// Whether `path` is a file [`sites_with`] finds versions in, so a caller
/// can skip reading the text of any other.
pub fn has_sites(path: &str) -> bool {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    catalog::name_of(file_name).is_some() || catalog::is_build_script(path) || is_build_source(path)
}

fn is_build_source(path: &str) -> bool {
    (path.starts_with("buildSrc/") || path.contains("/buildSrc/")) && (path.ends_with(".kt") || path.ends_with(".java"))
}

/// The versions each module (and whether it's a plugin) has, looked up
/// once each.
pub type Known = HashMap<(String, bool), Option<Vec<String>>>;

/// Looks the modules up; the lookups may go to the network, so all at
/// once, a few at a time.
pub fn look_up(source: &(dyn VersionSource + Sync), mut modules: Vec<(String, bool)>) -> Known {
    modules.sort();
    modules.dedup();
    std::thread::scope(|scope| {
        let chunk = modules.len().div_ceil(8).max(1);
        let workers: Vec<_> = modules.chunks(chunk).map(|part| scope.spawn(move || part.iter().map(|(m, p)| ((m.clone(), *p), source.versions(m, *p))).collect::<Vec<_>>())).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    })
}

/// Warnings for the sites with a newer version. Looks each module up once.
pub fn check(source: &(dyn VersionSource + Sync), text: &str, sites: &[VersionSite]) -> Vec<Problem> {
    let known = look_up(source, sites.iter().map(|s| (s.module.clone(), s.plugin)).collect());
    let mut out = Vec::new();
    for site in sites {
        let available = known.get(&(site.module.clone(), site.plugin)).cloned().flatten();
        let Some(newest) = available.as_deref().and_then(|a| versions::newer(&site.version, a)) else { continue };
        out.push(Problem {
            start: Pos::of(text, site.range.start),
            end: Pos::of(text, site.range.end),
            severity: Severity::Warning,
            message: versions::message(site, &newest),
            origin: Origin::Inspection,
            fix: Some(Fix { title: format!("Change to {newest}"), replacement: newest }),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dependency_files_have_sites() {
        for path in ["gradle/libs.versions.toml", "app/build.gradle.kts", "build.gradle", "buildSrc/src/main/kotlin/Deps.kt"] {
            assert!(has_sites(path), "{path}");
        }
        for path in ["app/src/main/java/App.kt", "app/src/main/res/values/strings.xml", "notbuildSrc.kt"] {
            assert!(!has_sites(path), "{path}");
        }
    }

    struct Fake;
    impl VersionSource for Fake {
        fn versions(&self, module: &str, _: bool) -> Option<Vec<String>> {
            (module == "androidx.core:core-ktx").then(|| vec!["1.10.1".into(), "1.13.1".into(), "1.15.0-alpha01".into()])
        }
    }

    #[test]
    fn warns_with_a_fix() {
        let text = "dependencies {\n    implementation(\"androidx.core:core-ktx:1.10.1\")\n    implementation(\"x.y:z:1.0\")\n}\n";
        let sites = sites("app/build.gradle.kts", text);
        assert_eq!(sites.len(), 2);
        let problems = check(&Fake, text, &sites);
        assert_eq!(problems.len(), 1);
        let p = &problems[0];
        assert_eq!(p.message, "A newer version of androidx.core:core-ktx than 1.10.1 is available: 1.13.1");
        assert_eq!((p.start, p.end), (Pos::new(1, 43), Pos::new(1, 49)));
        assert_eq!(p.fix.as_ref().unwrap().title, "Change to 1.13.1");
        assert!(super::sites("src/Main.kt", text).is_empty());
        // buildSrc constants.
        let deps = "object Deps {\n    const val coreKtx = \"androidx.core:core-ktx:1.10.1\"\n}\n";
        let sites = super::sites("buildSrc/src/main/kotlin/Deps.kt", deps);
        assert_eq!(check(&Fake, deps, &sites).len(), 1);
        assert_eq!(super::sites("lib/buildSrc/src/main/java/Deps.java", deps).len(), 1);
        // A version constant a dependency string is built from, here or in
        // another buildSrc file.
        let versions = "object Versions {\n    const val core = \"1.10.1\"\n    val other = \"2.0\"\n}\n";
        let deps = "object Deps {\n    const val coreKtx = \"androidx.core:core-ktx:${Versions.core}\"\n}\n";
        let sites = super::sites_with("buildSrc/src/main/kotlin/Versions.kt", versions, &[deps.to_owned()]);
        assert_eq!(sites.len(), 1);
        assert_eq!((sites[0].module.as_str(), &versions[sites[0].range.clone()]), ("androidx.core:core-ktx", "1.10.1"));
        assert_eq!(check(&Fake, versions, &sites)[0].fix.as_ref().unwrap().replacement, "1.13.1");
        let same = "val coreVersion = \"1.10.1\"\nval core = \"androidx.core:core-ktx:$coreVersion\"\n";
        assert_eq!(super::sites("buildSrc/src/main/kotlin/Deps.kt", same).len(), 1);
        let java = "class Versions {\n    public static final String core = \"1.10.1\";\n}\n";
        assert_eq!(super::sites_with("buildSrc/src/main/java/Versions.java", java, &[deps.to_owned()]).len(), 1);
        // Not in buildSrc: nothing.
        assert!(super::sites_with("app/src/main/kotlin/V.kt", versions, &[deps.to_owned()]).is_empty());
    }
}
