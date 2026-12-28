//! The project's Gradle modules and source sets, as Android Studio's
//! project model sees them for resolving names: a file sees its own
//! module and the modules it depends on (`project(":core")`,
//! `projects.core`), and within a module `main` doesn't see `test` or
//! `androidTest`, while tests see `main` (and `testFixtures`). Other
//! modules' tests are never visible.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

/// A folder with a Gradle build file and the modules it depends on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Module {
    /// Project-relative, `/`-separated; "" for the root.
    dir: String,
    /// Indices into the graph's modules.
    deps: Vec<usize>,
    /// An Android module's build types and product flavors (with their
    /// dimension): the names its variant source sets are made of.
    build_types: Vec<String>,
    flavors: Vec<(String, String)>,
    /// The variant picked in Build Variants; else the default one.
    picked: Option<String>,
    /// Whether the build file mentions Compose (a build feature, a plugin,
    /// a dependency or a convention plugin named for it).
    compose: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ModuleGraph {
    modules: Vec<Module>,
}

/// The group of a build type among a variant's parts; a flavor's is its
/// dimension.
const BUILD_TYPE: &str = "#build-type";

/// What a source set holds, for which other sets see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SetKind {
    Production,
    Test,
    AndroidTest,
    Fixtures,
}

fn set_kind(set: &str) -> SetKind {
    if set == "testFixtures" || set.starts_with("testFixtures") {
        SetKind::Fixtures
    } else if set.starts_with("androidTest") || set.starts_with("androidInstrumentedTest") {
        SetKind::AndroidTest
    } else if set.starts_with("test") || set.ends_with("Test") {
        SetKind::Test
    } else {
        SetKind::Production
    }
}

/// The modules a build file names: `project(":core:data")` → `core/data`,
/// and the type-safe accessors `projects.core.data` (as written, matched
/// against folder names later).
pub fn module_dependencies(text: &str) -> Vec<String> {
    static PROJECT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"project\(\s*(?:path\s*[:=]\s*)?["'](:[\w:.-]+)["']"#).unwrap());
    PROJECT.captures_iter(text).map(|c| c[1].trim_start_matches(':').replace(':', "/")).collect()
}

fn accessor_dependencies(text: &str) -> Vec<String> {
    static ACCESSOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bprojects((?:\.\w+)+)").unwrap());
    ACCESSOR.captures_iter(text).map(|c| c[1].trim_start_matches('.').replace('.', "/")).collect()
}

/// A plugin id as compared: `libs.plugins.my.android.library`'s accessor,
/// `"my.android.library"` and `my-android-library` are one.
fn plugin_key(id: &str) -> String {
    id.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The plugins a script or a plugin's class applies: `id("x")`,
/// `alias(libs.plugins.x)`, `apply(plugin = "x")`, `` `x` ``.
fn applied_plugins(text: &str) -> Vec<String> {
    static APPLIED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)(?:\bid\s*\(?|\bapply\s*\(\s*(?:plugin\s*=\s*)?|\bapply\s+plugin\s*:\s*)\s*["']([\w.-]+)["']|(?:\balias\s*\(|\bapply\s*\(\s*(?:plugin\s*=\s*)?)\s*libs\.plugins\.([\w.]+?)(?:\.get\(\)\.pluginId)?\s*\)|^\s*`([\w.-]+)`\s*$"#).unwrap()
    });
    APPLIED.captures_iter(text).filter_map(|c| c.iter().skip(1).flatten().next().map(|m| plugin_key(m.as_str()))).collect()
}

/// What the project's own convention plugins give a module that applies
/// one: the modules it makes it depend on, and the plugins it applies in
/// turn, by [`plugin_key`].
fn convention_plugins(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> HashMap<String, (Vec<String>, Vec<String>)> {
    // `register("x") { id = …; implementationClass = "XPlugin" }`.
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bid\s*=\s*(?:["']([\w.-]+)["']|libs\.plugins\.([\w.]+?)\.get\(\))"#).unwrap());
    static CLASS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bimplementationClass\s*=\s*["']([\w.]+)["']"#).unwrap());
    let mut found = HashMap::new();
    let mut add = |id: &str, source: &str| {
        let deps: Vec<String> = module_dependencies(source).into_iter().chain(accessor_dependencies(source)).collect();
        found.insert(plugin_key(id), (deps, applied_plugins(source)));
    };
    for file in files {
        let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
        // A precompiled script plugin: its name is its id.
        if let Some(id) = name.strip_suffix(".gradle.kts").filter(|id| !matches!(*id, "build" | "settings" | "init") && file.contains("src/main/")) {
            if let Some(source) = read(file) {
                let package = source.lines().find_map(|l| l.trim().strip_prefix("package ")).map(|p| format!("{p}.")).unwrap_or_default();
                add(&format!("{package}{id}"), &source);
            }
        } else if matches!(name, "build.gradle" | "build.gradle.kts") {
            let Some(script) = read(file).filter(|t| t.contains("implementationClass")) else { continue };
            for class in CLASS.captures_iter(&script) {
                // The id is in the same block.
                let at = class.get(0).map_or(0, |m| m.start());
                let start = script[..at].rfind('{').unwrap_or(0);
                let end = script[at..].find('}').map_or(script.len(), |e| at + e);
                let Some(id) = ID.captures(&script[start..end]).and_then(|c| c.get(1).or_else(|| c.get(2))) else { continue };
                let simple = class[1].rsplit('.').next().unwrap_or(&class[1]);
                let named = |f: &&String| f.starts_with(dir) && [".kt", ".java"].iter().any(|extension| f.strip_suffix(extension).is_some_and(|f| f == simple || f.ends_with(&format!("/{simple}"))));
                if let Some(source) = files.iter().find(named).and_then(|f| read(f)) {
                    add(id.as_str(), &source);
                }
            }
        }
    }
    found
}

/// The modules the plugins a build file applies make it depend on.
fn plugin_dependencies(script: &str, plugins: &HashMap<String, (Vec<String>, Vec<String>)>) -> Vec<String> {
    let mut pending = applied_plugins(script);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    while let Some(id) = pending.pop() {
        let Some((deps, applied)) = plugins.get(&id) else { continue };
        if seen.insert(id) {
            out.extend(deps.iter().cloned());
            pending.extend(applied.iter().cloned());
        }
    }
    out
}

/// An Android module's build types (debug and release, and the ones its
/// build file adds) and product flavors with their dimension; None when
/// the build file isn't an Android module's.
fn variant_parts_of(script: &str, kotlin: bool) -> Option<(Vec<String>, Vec<(String, String)>)> {
    let (types, flavors) = super::project_structure::variants(script, &[], kotlin);
    if types.is_empty() && flavors.is_empty() && !script.contains("com.android.") && !script.contains("android {") {
        return None;
    }
    let mut names = vec!["debug".to_owned(), "release".to_owned()];
    names.extend(types.into_iter().map(|t| t.name).filter(|n| n != "debug" && n != "release"));
    let flavors = flavors
        .into_iter()
        .map(|f| {
            let dimension = f.properties.iter().find(|p| p.label == "Dimension").map(|p| p.value.trim_matches(['"', '\'']).to_owned()).unwrap_or_default();
            (f.name, dimension)
        })
        .collect();
    Some((names, flavors))
}

/// The build variants an Android module's build file makes, as Gradle
/// names them (`freeDebug`: a flavor of each dimension, then the build
/// type), sorted; for Build Variants before the project is synced.
pub fn variant_names(script: &str, kotlin: bool) -> Vec<String> {
    let Some((types, flavors)) = variant_parts_of(script, kotlin) else { return Vec::new() };
    let capitalized = |s: &str| {
        let mut chars = s.chars();
        chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
    };
    // Dimensions in the order they first show up.
    let mut dimensions: Vec<&str> = Vec::new();
    for (_, d) in &flavors {
        if !dimensions.contains(&d.as_str()) {
            dimensions.push(d);
        }
    }
    let mut prefixes = vec![String::new()];
    for d in dimensions {
        let names: Vec<&str> = flavors.iter().filter(|(_, fd)| fd == d).map(|(f, _)| f.as_str()).collect();
        prefixes = prefixes.iter().flat_map(|p| names.iter().map(move |f| if p.is_empty() { f.to_string() } else { format!("{p}{}", capitalized(f)) })).collect();
    }
    let mut out: Vec<String> = prefixes.iter().flat_map(|p| types.iter().map(move |t| if p.is_empty() { t.clone() } else { format!("{p}{}", capitalized(t)) })).collect();
    out.sort();
    out
}

/// A folder or accessor name compared loosely: `core-data`, `coreData` and
/// `core_data` are one.
fn loose(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric() || *c == '/').flat_map(char::to_lowercase).collect()
}

impl ModuleGraph {
    /// The Gradle modules among the project's `files`, with their build
    /// files read by `read` (project-relative paths).
    pub fn build(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Self {
        let mut builds: Vec<(String, String)> = files
            .iter()
            .filter_map(|f| {
                let (dir, name) = f.rsplit_once('/').unwrap_or(("", f));
                matches!(name, "build.gradle" | "build.gradle.kts").then(|| (dir.to_owned(), f.clone()))
            })
            .collect();
        builds.sort();
        builds.dedup_by(|a, b| a.0 == b.0);
        let mut modules: Vec<Module> = builds.iter().map(|(dir, _)| Module { dir: dir.clone(), ..Default::default() }).collect();
        // The folder names as compared, worked out once: every dependency of
        // every module looks them up.
        let mut by_dir: HashMap<String, usize> = HashMap::new();
        let mut by_last: HashMap<String, usize> = HashMap::new();
        for (i, m) in modules.iter().enumerate() {
            let dir = loose(&m.dir);
            if !m.dir.is_empty() {
                by_last.entry(dir.rsplit('/').next().unwrap_or(&dir).to_owned()).or_insert(i);
            }
            by_dir.entry(dir).or_insert(i);
        }
        // Where Gradle builds start: a project path is relative to its own.
        let roots: HashSet<&str> = files
            .iter()
            .filter_map(|f| {
                let (dir, name) = f.rsplit_once('/').unwrap_or(("", f));
                matches!(name, "settings.gradle" | "settings.gradle.kts").then_some(dir)
            })
            .collect();
        let plugins = convention_plugins(files, read);
        for (i, (dir, file)) in builds.iter().enumerate() {
            let Some(text) = read(file) else { continue };
            modules[i].compose = text.contains("compose");
            let mut root = dir.as_str();
            while !root.is_empty() && !roots.contains(root) {
                root = root.rsplit_once('/').map_or("", |(parent, _)| parent);
            }
            if let Some((types, flavors)) = variant_parts_of(&text, file.ends_with(".kts")) {
                modules[i].build_types = types;
                modules[i].flavors = flavors;
            }
            let named = module_dependencies(&text).into_iter().chain(accessor_dependencies(&text)).chain(plugin_dependencies(&text, &plugins));
            let mut deps = Vec::new();
            for name in named {
                let wanted = loose(&name);
                // The folder the path names in this build (else anywhere),
                // else one ending in it (a module moved with `projectDir`,
                // or under a parent folder).
                let in_build = (!root.is_empty()).then(|| by_dir.get(&format!("{}/{wanted}", loose(root)))).flatten();
                let found = in_build.or_else(|| by_dir.get(&wanted)).or_else(|| by_last.get(wanted.rsplit('/').next().unwrap_or(&wanted))).copied();
                if let Some(j) = found.filter(|j| *j != i && !deps.contains(j)) {
                    deps.push(j);
                }
            }
            modules[i].deps = deps;
        }
        ModuleGraph { modules }
    }

    /// Makes `variant` the one module `dir` builds (project-relative), as
    /// picked in Build Variants.
    pub fn pick(&mut self, dir: &str, variant: &str) {
        if let Some(m) = self.modules.iter_mut().find(|m| m.dir == dir) {
            m.picked = Some(variant.to_owned());
        }
    }

    /// The build types and flavors a variant source set's name is made of
    /// (`freeDebug` → free, debug), each with its group: [`BUILD_TYPE`],
    /// else the flavor's dimension. None for any other set (`main`,
    /// `test`, `commonMain`…).
    fn variant_parts(&self, module: usize, set: &str) -> Option<Vec<(String, String)>> {
        let m = &self.modules[module];
        if m.build_types.is_empty() {
            return None;
        }
        let names: Vec<(&str, &str)> = m.build_types.iter().map(|t| (t.as_str(), BUILD_TYPE)).chain(m.flavors.iter().map(|(f, d)| (f.as_str(), d.as_str()))).collect();
        fn split(rest: &str, first: bool, names: &[(&str, &str)], out: &mut Vec<(String, String)>) -> bool {
            if rest.is_empty() {
                return !out.is_empty();
            }
            for (name, group) in names {
                let mut word = name.to_string();
                if !first {
                    let mut chars = word.chars();
                    word = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
                }
                if let Some(next) = rest.strip_prefix(word.as_str()) {
                    out.push((name.to_string(), group.to_string()));
                    if split(next, false, names, out) {
                        return true;
                    }
                    out.pop();
                }
            }
            false
        }
        let mut out = Vec::new();
        split(set, true, &names, &mut out).then_some(out)
    }

    /// The build type and flavors of the variant a module builds: the
    /// picked one, else Android Studio's default (debug, and each
    /// dimension's first flavor by name).
    fn active_parts(&self, module: usize) -> Vec<(String, String)> {
        let m = &self.modules[module];
        // A variant named before the module was synced may leave out
        // flavors ("debug"): those dimensions take their default.
        let mut parts = m.picked.as_deref().and_then(|v| self.variant_parts(module, v)).unwrap_or_default();
        if !parts.iter().any(|(_, g)| g == BUILD_TYPE) {
            parts.push(("debug".to_owned(), BUILD_TYPE.to_owned()));
        }
        let mut flavors = m.flavors.clone();
        flavors.sort();
        for (name, dimension) in flavors {
            if !parts.iter().any(|(_, d)| *d == dimension) {
                parts.push((name, dimension));
            }
        }
        parts
    }

    /// Whether code in `from_set` (of module `a`) sees the variant source
    /// set `to_set` of module `b`: one of the variant it builds, or for
    /// code in a variant set itself, one of the variants that set is in
    /// (`release` code sees `release` and the active flavors, not `debug`).
    fn variant_visible(&self, a: usize, from_set: &str, b: usize, to_set: &str) -> bool {
        let Some(to) = self.variant_parts(b, to_set) else { return true };
        let from = if a == b { self.variant_parts(a, from_set).unwrap_or_default() } else { Vec::new() };
        let active = self.active_parts(b);
        to.iter().all(|(name, group)| {
            if from.iter().any(|(n, _)| n == name) {
                return true;
            }
            // Another of the same build type or dimension as `from`'s.
            if from.iter().any(|(_, g)| g == group) {
                return false;
            }
            active.iter().any(|(n, _)| n == name)
        })
    }

    /// The innermost module holding `path`.
    fn module_of(&self, path: &str) -> Option<usize> {
        self.modules
            .iter()
            .enumerate()
            // Asked for every candidate of every name: nothing is allocated.
            .filter(|(_, m)| m.dir.is_empty() || path.strip_prefix(m.dir.as_str()).is_some_and(|rest| rest.starts_with('/')))
            .max_by_key(|(_, m)| m.dir.len())
            .map(|(i, _)| i)
    }

    /// Whether the module a file is in builds with Compose.
    pub fn uses_compose(&self, path: &str) -> bool {
        self.module_of(path).is_some_and(|m| self.modules[m].compose)
    }

    /// The source set of a file under `<module>/src/<set>/`.
    fn source_set<'p>(&self, module: usize, path: &'p str) -> Option<&'p str> {
        let dir = &self.modules[module].dir;
        let rest = if dir.is_empty() { path } else { &path[dir.len() + 1..] };
        let rest = rest.strip_prefix("src/")?;
        let (set, inner) = rest.split_once('/')?;
        (!inner.is_empty()).then_some(set)
    }

    /// The source sets the variant module `dir` (project-relative) builds
    /// adds to main, highest priority first, as the Gradle plugin orders
    /// them: the variant (`freeDebug`), its build type, its flavors. Empty
    /// for a module that isn't Android's.
    pub fn variant_source_sets(&self, dir: &str) -> Vec<String> {
        let Some(m) = self.modules.iter().position(|m| m.dir == dir) else { return Vec::new() };
        if self.modules[m].build_types.is_empty() {
            return Vec::new();
        }
        let parts = self.active_parts(m);
        let build_type = parts.iter().find(|(_, g)| g == BUILD_TYPE).map(|(n, _)| n.clone()).unwrap_or_else(|| "debug".into());
        let flavors: Vec<&String> = parts.iter().filter(|(_, g)| g != BUILD_TYPE).map(|(n, _)| n).collect();
        let capitalized = |s: &str| {
            let mut chars = s.chars();
            chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
        };
        let mut out = Vec::new();
        if !flavors.is_empty() {
            let mut name = flavors[0].clone();
            for f in &flavors[1..] {
                name.push_str(&capitalized(f));
            }
            if flavors.len() > 1 {
                out.push(format!("{name}{}", capitalized(&build_type)));
                out.push(build_type.clone());
                out.push(name);
            } else {
                out.push(format!("{name}{}", capitalized(&build_type)));
                out.push(build_type.clone());
            }
            out.extend(flavors.iter().map(|f| f.to_string()));
            out.dedup();
        } else {
            out.push(build_type);
        }
        out
    }

    /// Whether `path` (project-relative) isn't in another variant's
    /// source set than the one its module builds (`src/release/` while
    /// debug is picked): what the Android view shows.
    pub fn in_active_variant(&self, path: &str) -> bool {
        let Some(m) = self.module_of(path) else { return true };
        let Some(set) = self.source_set(m, path) else { return true };
        // A variant's tests: `testFree`, `androidTestDebug`.
        let tests = ["androidTest", "test"].iter().find_map(|t| set.strip_prefix(t)).filter(|rest| !rest.is_empty());
        let set = match tests {
            Some(rest) => {
                let mut chars = rest.chars();
                chars.next().map(|c| c.to_lowercase().chain(chars).collect::<String>()).unwrap_or_default()
            }
            None => set.to_owned(),
        };
        self.variant_visible(m, "main", m, &set)
    }

    /// Whether code in `from` can name what's declared in `to` (both
    /// project-relative); anything outside a module's source sets (a
    /// library, a build script, a folder that isn't a Gradle module)
    /// counts as visible.
    pub fn visible(&self, from: &str, to: &str) -> bool {
        let (Some(a), Some(b)) = (self.module_of(from), self.module_of(to)) else { return true };
        let (Some(from_set), Some(to_set)) = (self.source_set(a, from), self.source_set(b, to)) else { return true };
        let (from_kind, to_kind) = (set_kind(from_set), set_kind(to_set));
        if to_kind == SetKind::Production && !self.variant_visible(a, from_set, b, to_set) {
            return false;
        }
        if a == b {
            return match from_kind {
                SetKind::Production => to_kind == SetKind::Production,
                SetKind::Fixtures => matches!(to_kind, SetKind::Production | SetKind::Fixtures),
                SetKind::Test => to_kind != SetKind::AndroidTest,
                SetKind::AndroidTest => to_kind != SetKind::Test,
            };
        }
        // Another module: its production code (and test fixtures), when a
        // dependency, direct or through others.
        if !matches!(to_kind, SetKind::Production | SetKind::Fixtures) {
            return false;
        }
        let mut seen = HashSet::new();
        let mut queue = vec![a];
        while let Some(m) = queue.pop() {
            if !seen.insert(m) {
                continue;
            }
            if m == b {
                return true;
            }
            queue.extend(self.modules[m].deps.iter().copied());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_what_a_convention_plugin_adds() {
        let g = graph(&[
            ("settings.gradle.kts", ""),
            ("build-logic/build.gradle.kts", "gradlePlugin { plugins {\n register(\"feature\") {\n  id = libs.plugins.my.android.feature.get().pluginId\n  implementationClass = \"a.FeaturePlugin\"\n }\n register(\"base\") { id = \"my.base\"; implementationClass = \"BasePlugin\" }\n} }\n"),
            ("build-logic/src/main/kotlin/FeaturePlugin.kt", "apply(plugin = \"my.base\")\ndependencies { \"implementation\"(project(\":core:ui\")) }\n"),
            ("build-logic/src/main/kotlin/BasePlugin.kt", "dependencies { add(\"implementation\", project(\":core:model\")) }\n"),
            ("build-logic/src/main/kotlin/my-script.gradle.kts", "dependencies { implementation(project(\":core:data\")) }\n"),
            ("feature/build.gradle.kts", "plugins {\n    alias(libs.plugins.my.android.feature)\n}\n"),
            ("app/build.gradle.kts", "plugins {\n    `my-script`\n}\n"),
            ("core/ui/build.gradle.kts", ""),
            ("core/model/build.gradle.kts", ""),
            ("core/data/build.gradle.kts", ""),
        ]);
        let sees = |from: &str, to: &str| g.visible(&format!("{from}/src/main/kotlin/A.kt"), &format!("{to}/src/main/kotlin/B.kt"));
        assert!(sees("feature", "core/ui") && sees("feature", "core/model") && !sees("feature", "core/data"));
        assert!(sees("app", "core/data") && !sees("app", "core/ui"));
    }

    fn graph(builds: &[(&str, &str)]) -> ModuleGraph {
        let files: Vec<String> = builds.iter().map(|(p, _)| p.to_string()).collect();
        let read = |p: &str| builds.iter().find(|(f, _)| *f == p).map(|(_, t)| t.to_string());
        ModuleGraph::build(&files, &read)
    }

    #[test]
    fn sees_own_module_and_dependencies() {
        let g = graph(&[
            ("build.gradle.kts", ""),
            ("app/build.gradle.kts", "dependencies {\n    implementation(project(\":core:data\"))\n    implementation(projects.feature.login)\n}\n"),
            ("core/data/build.gradle", "dependencies { api project(':core:model') }\n"),
            ("core/model/build.gradle.kts", ""),
            ("feature/login/build.gradle.kts", ""),
            ("other/build.gradle.kts", ""),
        ]);
        let app = "app/src/main/java/a/App.kt";
        assert!(g.visible(app, "app/src/main/java/a/Other.kt"));
        assert!(g.visible(app, "core/data/src/main/java/d/Repo.kt"));
        // Through core:data's api dependency.
        assert!(g.visible(app, "core/model/src/main/kotlin/m/User.kt"));
        assert!(g.visible(app, "feature/login/src/main/java/l/Login.kt"));
        assert!(!g.visible(app, "other/src/main/java/o/Other.kt"));
        assert!(!g.visible("core/data/src/main/java/d/Repo.kt", app));
        // Another module's tests, never.
        assert!(!g.visible(app, "core/data/src/test/java/d/RepoTest.kt"));
        // Not in a source set: a build script, a library, the root's own folders.
        assert!(g.visible("app/build.gradle.kts", "other/src/main/java/o/Other.kt"));
        assert!(g.visible(app, "/home/u/.gradle/caches/x/Lib.java"));
    }

    #[test]
    fn project_paths_are_within_their_own_gradle_build() {
        let mut builds = Vec::new();
        for sample in ["jetnews", "owl"] {
            builds.push((format!("{sample}/settings.gradle.kts"), String::new()));
            builds.push((format!("{sample}/app/build.gradle.kts"), "dependencies { implementation(project(\":core\")) }".to_owned()));
            builds.push((format!("{sample}/core/build.gradle.kts"), String::new()));
        }
        let builds: Vec<(&str, &str)> = builds.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        let g = graph(&builds);
        for (from, own, other) in [("jetnews", "jetnews", "owl"), ("owl", "owl", "jetnews")] {
            let app = format!("{from}/app/src/main/java/a/A.kt");
            assert!(g.visible(&app, &format!("{own}/core/src/main/java/c/C.kt")));
            assert!(!g.visible(&app, &format!("{other}/core/src/main/java/c/C.kt")));
        }
    }

    #[test]
    fn source_sets_see_main_but_not_the_other_way() {
        let g = graph(&[("app/build.gradle.kts", ""), ("lib/build.gradle.kts", "dependencies { testFixturesApi(project(\":x\")) }")]);
        let main = "app/src/main/java/a/A.kt";
        let test = "app/src/test/java/a/ATest.kt";
        let android = "app/src/androidTest/java/a/AUiTest.kt";
        let debug = "app/src/debug/java/a/D.kt";
        assert!(g.visible(test, main));
        assert!(g.visible(android, main));
        assert!(g.visible(main, debug) && g.visible(debug, main));
        assert!(!g.visible(main, test));
        assert!(!g.visible(main, android));
        assert!(!g.visible(test, android) && !g.visible(android, test));
        assert!(g.visible(test, "app/src/testFixtures/java/a/Fake.kt"));
        // Kotlin Multiplatform's sets.
        assert!(g.visible("app/src/commonTest/kotlin/T.kt", "app/src/commonMain/kotlin/M.kt"));
        assert!(!g.visible("app/src/commonMain/kotlin/M.kt", "app/src/commonTest/kotlin/T.kt"));
    }

    #[test]
    fn sees_the_active_variants_sets() {
        let script = "plugins { id(\"com.android.application\") }\nandroid {\n    buildTypes {\n        create(\"staging\") { }\n    }\n    productFlavors {\n        create(\"paid\") {\n            dimension = \"tier\"\n        }\n        create(\"free\") {\n            dimension = \"tier\"\n        }\n    }\n}\ndependencies { implementation(project(\":lib\")) }\n";
        let mut g = graph(&[("app/build.gradle.kts", script), ("lib/build.gradle.kts", "android { }\n")]);
        let main = "app/src/main/java/a/A.kt";
        let at = |set: &str| format!("app/src/{set}/java/a/Config.kt");
        // freeDebug by default: the first flavor by name.
        assert!(g.visible(main, &at("debug")) && g.visible(main, &at("free")) && g.visible(main, &at("freeDebug")));
        assert!(!g.visible(main, &at("release")) && !g.visible(main, &at("paid")) && !g.visible(main, &at("paidDebug")));
        assert!(!g.visible(main, &at("staging")));
        // Release code sees release and the active flavor, not debug.
        assert!(g.visible(&at("release"), &at("free")) && g.visible(&at("release"), &at("freeRelease")));
        assert!(!g.visible(&at("release"), &at("debug")));
        // Not variant sets: always there.
        assert!(g.visible(main, "app/src/androidMain/kotlin/a/P.kt"));
        // Another module's: its own default variant.
        assert!(g.visible(main, "lib/src/debug/java/l/L.kt") && !g.visible(main, "lib/src/release/java/l/L.kt"));
        // A variant without the flavors: the default one's.
        g.pick("app", "release");
        assert!(g.visible(main, &at("release")) && g.visible(main, &at("free")) && !g.visible(main, &at("debug")));
        g.pick("app", "paidStaging");
        assert!(g.visible(main, &at("paid")) && g.visible(main, &at("staging")) && g.visible(main, &at("paidStaging")));
        assert!(!g.visible(main, &at("debug")) && !g.visible(main, &at("free")));
        assert_eq!(g.variant_source_sets("app"), ["paidStaging", "staging", "paid"]);
        assert_eq!(g.variant_source_sets("lib"), ["debug"]);
        assert!(g.variant_source_sets("nope").is_empty());
        assert!(g.in_active_variant(&at("paid")) && g.in_active_variant(main) && g.in_active_variant("app/build.gradle.kts"));
        assert!(!g.in_active_variant(&at("free")) && !g.in_active_variant(&at("testFree")) && g.in_active_variant(&at("testPaid")));
        assert_eq!(variant_names(script, true), ["freeDebug", "freeRelease", "freeStaging", "paidDebug", "paidRelease", "paidStaging"]);
        assert_eq!(variant_names("android { }\n", true), ["debug", "release"]);
        assert!(variant_names("plugins { kotlin(\"jvm\") }\n", true).is_empty());
    }
}
