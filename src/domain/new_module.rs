//! New Module: what the wizard asks for, and what it writes into an existing
//! project as Android Studio does: the module's files, its `include` in the
//! settings script, its plugin in the root build script and in the version
//! catalog. The plugin ids, versions and `compileSdk` follow the project.

use std::sync::LazyLock;

use regex::Regex;

use super::catalog_migration::{append, library, plugin, plugin_key, unique};
use super::new_project::{self, ProjectFile, AGP_VERSION, COMPILE_SDK, KOTLIN_VERSION};
use super::version_catalog::{accessor, Catalog, Section};

pub const CATALOG_PATH: &str = "gradle/libs.versions.toml";
pub const DEFAULT_MIN_SDK: u32 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModuleKind {
    #[default]
    AndroidLibrary,
    /// A plain JVM module.
    Library,
}

impl ModuleKind {
    pub const ALL: [ModuleKind; 2] = [ModuleKind::AndroidLibrary, ModuleKind::Library];

    pub fn title(self) -> &'static str {
        match self {
            ModuleKind::AndroidLibrary => "Android Library",
            ModuleKind::Library => "Java or Kotlin Library",
        }
    }

    pub fn default_name(self) -> &'static str {
        match self {
            ModuleKind::AndroidLibrary => "mylibrary",
            ModuleKind::Library => "lib",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewModule {
    pub kind: ModuleKind,
    /// A Gradle path, with or without the leading `:`.
    pub name: String,
    pub package: String,
    /// The class a Java or Kotlin library starts with.
    pub class_name: String,
    pub min_sdk: u32,
}

/// What the project already has.
#[derive(Clone, Debug, Default)]
pub struct Project {
    /// `settings.gradle.kts` or `settings.gradle`, and its text.
    pub settings: (String, String),
    /// The root build script, when there is one.
    pub root_build: Option<(String, String)>,
    /// `gradle/libs.versions.toml`.
    pub catalog: Option<String>,
    /// The application module's build script.
    pub app_build: Option<String>,
}

/// The name's segments: `:core:data` is `core`, `data`.
fn segments(name: &str) -> Vec<&str> {
    name.trim().trim_start_matches(':').split(':').collect()
}

pub fn gradle_path(name: &str) -> String {
    format!(":{}", segments(name).join(":"))
}

/// The module's folder, relative to the project.
pub fn module_dir(name: &str) -> String {
    segments(name).join("/")
}

pub fn name_error(name: &str) -> Option<String> {
    if name.trim().trim_start_matches(':').is_empty() {
        return Some("Module name is missing".to_owned());
    }
    for segment in segments(name) {
        if segment.is_empty() {
            return Some("Module path segments can't be empty".to_owned());
        }
        if segment.starts_with('.') {
            return Some("A module name can't start with '.'".to_owned());
        }
        if let Some(bad) = segment.chars().find(|c| !c.is_ascii_alphanumeric() && !"-_.".contains(*c)) {
            return Some(format!("The character '{bad}' isn't allowed in a module name"));
        }
    }
    None
}

pub fn class_name_error(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else { return Some("Class name is missing".to_owned()) };
    if !(first.is_ascii_alphabetic() || first == '_') || chars.any(|c| !c.is_ascii_alphanumeric() && c != '_') {
        return Some(format!("'{name}' isn't a valid class name"));
    }
    None
}

/// `com.example.data` for `:core:data`.
pub fn default_package(name: &str) -> String {
    new_project::default_package(segments(name).last().copied().unwrap_or_default())
}

/// Whether the settings script already includes the module.
pub fn included(settings: &str, name: &str) -> bool {
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"["']:?([\w.\-:]+)["']"#).unwrap());
    let wanted = gradle_path(name);
    let mut inside = false;
    settings.lines().map(str::trim).filter(|l| !l.starts_with("//")).any(|line| {
        inside = inside || line.starts_with("include ") || line.starts_with("include(");
        let found = inside && QUOTED.captures_iter(line).any(|c| wanted[1..] == c[1]);
        // A call's or a list's next line.
        inside = inside && (line.ends_with(',') || line.ends_with('('));
        found
    })
}

/// The first problem that stops Finish, but for what is on disk.
pub fn error(module: &NewModule, settings: &str) -> Option<String> {
    name_error(&module.name)
        .or_else(|| included(settings, &module.name).then(|| format!("A module named '{}' already exists", gradle_path(&module.name))))
        .or_else(|| new_project::package_error(&module.package))
        .or_else(|| (module.kind == ModuleKind::Library).then(|| class_name_error(&module.class_name)).flatten())
}

/// A value the app's build script gives `key` (`compileSdk = 35`, `minSdk
/// libs.versions.minSdk.get().toInt()`, `release(36)` in a block), as
/// written: a number or a catalog expression.
fn sdk_value(script: &str, key: &str) -> Option<String> {
    let line = Regex::new(&format!(r"(?m)^\s*{key}(?:Version)?(?:\s*=\s*|\s+|\s*\(\s*)(\d+|libs\.[\w.()]+?)\)?\s*(?://.*)?$")).ok()?;
    if let Some(c) = line.captures(script) {
        let value = c[1].to_owned();
        // `libs.….toInt()` keeps its own closing parenthesis.
        return Some(if value.ends_with('(') { format!("{value})") } else { value });
    }
    let block = Regex::new(&format!(r"\b{key}\s*\{{[^}}]*?release\s*\(\s*(\d+)")).ok()?;
    block.captures(script).map(|c| c[1].to_owned())
}

/// The number a value stands for, looking catalog versions up.
fn resolve(value: &str, catalog: Option<&Catalog>) -> Option<u32> {
    if let Ok(n) = value.parse() {
        return Some(n);
    }
    let path = value.strip_prefix("libs.versions.")?.split(".get").next()?;
    let catalog = catalog?;
    catalog.version_of(catalog.find(Section::Versions, path)?)?.parse().ok()
}

fn parse(text: &str) -> Catalog {
    Catalog::parse("libs", CATALOG_PATH, text)
}

/// The minimum SDK the project's app has, for the wizard to offer.
pub fn app_min_sdk(project: &Project) -> u32 {
    let catalog = project.catalog.as_deref().map(parse);
    project.app_build.as_deref().and_then(|s| sdk_value(s, "minSdk")).and_then(|v| resolve(&v, catalog.as_ref())).unwrap_or(DEFAULT_MIN_SDK)
}

/// The line of the app's `plugins` block applying Kotlin for Android; none
/// with AGP's built-in Kotlin.
fn kotlin_android_line(script: &str) -> Option<&str> {
    static APPLIED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\s*(alias\s*\(\s*libs\.plugins\.[\w.]*kotlin\.?[aA]ndroid\s*\)|id\s*\(?\s*["']org\.jetbrains\.kotlin\.android["']\s*\)?|kotlin\s*\(\s*["']android["']\s*\)|id\s*\(?\s*["']kotlin-android["']\s*\)?)\s*$"#).unwrap());
    script.lines().find(|l| APPLIED.is_match(l)).map(str::trim)
}

/// The root script's `plugins { … }` body, as a byte range of its lines.
fn plugins_block(script: &str) -> Option<(usize, usize)> {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^plugins\s*\{[ \t]*\r?\n").unwrap());
    let open = OPEN.find(script)?.end();
    let mut depth = 1;
    for (at, c) in script[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((open, open + at));
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the plugins come from, and what the new module's need changes.
struct Plugins {
    catalog: Option<String>,
    root: Option<String>,
    groovy_root: bool,
}

impl Plugins {
    /// The line applying `id` in the module, declaring it in the catalog and
    /// the root script when the project has them.
    fn apply(&mut self, id: &str, fallback_version: &str) -> String {
        let family = if id.starts_with("com.android.") { "com.android." } else { "org.jetbrains.kotlin." };
        let by_id = format!("id(\"{id}\")");
        let Some(root) = self.root.clone() else { return by_id };
        // Classpath plugins have their version already.
        let Some((start, end)) = plugins_block(&root) else { return by_id };
        let block = &root[start..end];
        let has_id = Regex::new(&format!(r#"["']{}["']"#, regex::escape(id))).is_ok_and(|r| r.is_match(block));
        if has_id {
            return by_id;
        }
        let uses_catalog = self.catalog.is_some() && (block.contains("libs.plugins.") || !block.contains("version"));
        let (declaration, applied) = if uses_catalog {
            let text = self.catalog.clone().unwrap_or_default();
            let catalog = parse(&text);
            let existing = catalog.entries.iter().find(|e| e.section == Section::Plugins && e.module.as_deref() == Some(id));
            let sibling = catalog
                .entries
                .iter()
                .filter(|e| e.section == Section::Plugins && e.module.as_deref().is_some_and(|m| m.starts_with(family)))
                .find_map(|e| e.version_ref.as_ref().map(|(v, _)| v.clone()));
            let line = match (existing, sibling) {
                (Some(e), _) => format!("alias(libs.plugins.{})", accessor(&e.key)),
                (None, Some(version)) => {
                    let key = unique(&catalog, Section::Plugins, &plugin_key(id), None);
                    self.catalog = Some(append(&text, "plugins", &format!("{key} = {{ id = \"{id}\", version.ref = \"{version}\" }}")));
                    format!("alias(libs.plugins.{})", accessor(&key))
                }
                (None, None) => {
                    let added = plugin(&catalog, &text, id, fallback_version, 0..0);
                    self.catalog = Some(added.catalog_text);
                    added.replacement
                }
            };
            if block.contains(line.trim_start_matches("alias(").trim_end_matches(')')) {
                return line;
            }
            (format!("{line} apply false"), line)
        } else {
            // The version a plugin of the same family is declared with.
            let version = Regex::new(&format!(r#"["']{}[\w.\-]+["']\s*\)?\s*version\s*\(?\s*["']([\w.\-+]+)["']"#, regex::escape(family)))
                .ok()
                .and_then(|r| r.captures(block).map(|c| c[1].to_owned()))
                .unwrap_or_else(|| fallback_version.to_owned());
            let declaration = if self.groovy_root { format!("id '{id}' version '{version}' apply false") } else { format!("id(\"{id}\") version \"{version}\" apply false") };
            (declaration, by_id)
        };
        let lines = block.trim_end_matches([' ', '\t']);
        let newline = if lines.is_empty() || lines.ends_with('\n') { "" } else { "\n" };
        self.root = Some(format!("{}{lines}{newline}    {declaration}\n{}", &root[..start], &root[end..]));
        applied
    }
}

/// The `implementation`-style lines for libraries, from the catalog (adding
/// what it lacks) or by coordinates.
fn dependencies(catalog: &mut Option<String>) -> String {
    const LIBRARIES: &[(&str, &str, &str, &str)] = &[
        ("implementation", "androidx.core", "core-ktx", "1.19.1"),
        ("implementation", "androidx.appcompat", "appcompat", "1.8.0"),
        ("implementation", "com.google.android.material", "material", "1.14.0"),
        ("testImplementation", "junit", "junit", "4.13.2"),
        ("androidTestImplementation", "androidx.test.ext", "junit", "1.3.0"),
        ("androidTestImplementation", "androidx.test.espresso", "espresso-core", "3.7.0"),
    ];
    let mut out = String::new();
    for (configuration, group, artifact, version) in LIBRARIES {
        let reference = match catalog {
            Some(text) => {
                let added = library(&parse(text), text, group, artifact, version, 0..0);
                *text = added.catalog_text;
                added.replacement
            }
            None => format!("\"{group}:{artifact}:{version}\""),
        };
        out.push_str(&format!("    {configuration}({reference})\n"));
    }
    out
}

/// The settings script with the module included, after its last `include`.
fn include(path: &str, settings: &str, name: &str) -> String {
    let line = if path.ends_with(".kts") { format!("include(\"{}\")", gradle_path(name)) } else { format!("include '{}'", gradle_path(name)) };
    let mut out = settings.trim_end().to_owned();
    out.push('\n');
    out.push_str(&line);
    out.push('\n');
    out
}

/// The version of the first catalog plugin of a family, or `fallback`.
fn family_version(catalog: Option<&str>, family: &str, fallback: &str) -> String {
    catalog
        .map(parse)
        .and_then(|c| c.entries.iter().filter(|e| e.section == Section::Plugins && e.module.as_deref().is_some_and(|m| m.starts_with(family))).find_map(|e| c.version_of(e)))
        .unwrap_or_else(|| fallback.to_owned())
}

/// Every file Finish writes: the module's own, then the project's changed.
pub fn files(module: &NewModule, project: &Project) -> Vec<ProjectFile> {
    let dir = module_dir(&module.name);
    let package = module.package.as_str();
    let source = package.replace('.', "/");
    let mut plugins = Plugins {
        catalog: project.catalog.clone(),
        root: project.root_build.as_ref().map(|r| r.1.clone()),
        groovy_root: project.root_build.as_ref().is_some_and(|r| !r.0.ends_with(".kts")),
    };
    let mut out = Vec::new();
    let mut add = |path: String, text: String| out.push(ProjectFile { path: format!("{dir}/{path}"), text });
    add(".gitignore".into(), "/build\n".into());
    match module.kind {
        ModuleKind::AndroidLibrary => {
            let app = project.app_build.as_deref().unwrap_or_default();
            let agp = family_version(project.catalog.as_deref(), "com.android.", AGP_VERSION);
            let mut applied = vec![plugins.apply("com.android.library", &agp)];
            let kotlin_android = kotlin_android_line(app);
            applied.extend(kotlin_android.map(str::to_owned));
            let catalog = project.catalog.as_deref().map(parse);
            let compile_sdk = sdk_value(app, "compileSdk").unwrap_or_else(|| COMPILE_SDK.to_string());
            // The app's own expression, while the choice is its value.
            let min_sdk = sdk_value(app, "minSdk").filter(|v| resolve(v, catalog.as_ref()) == Some(module.min_sdk)).unwrap_or_else(|| module.min_sdk.to_string());
            let dependencies = dependencies(&mut plugins.catalog);
            let jvm_target = if kotlin_android.is_some() { KOTLIN_TARGET } else { "" };
            let applied: String = applied.iter().map(|l| format!("    {l}\n")).collect();
            add("build.gradle.kts".into(), format!(
                r#"plugins {{
{applied}}}

android {{
    namespace = "{package}"
    compileSdk = {compile_sdk}

    defaultConfig {{
        minSdk = {min_sdk}

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }}

    buildTypes {{
        release {{
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }}
    }}
    compileOptions {{
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }}
}}
{jvm_target}
dependencies {{
{dependencies}}}
"#
            ));
            add("consumer-rules.pro".into(), String::new());
            add("proguard-rules.pro".into(), new_project::PROGUARD.into());
            add("src/main/AndroidManifest.xml".into(), "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n\n</manifest>\n".into());
            add(format!("src/test/java/{source}/ExampleUnitTest.kt"), new_project::UNIT_TEST.replace("__PACKAGE__", package));
            // A library's test APK has its own package.
            let instrumented = new_project::INSTRUMENTED_TEST.replace("\"__PACKAGE__\", appContext", "\"__PACKAGE__.test\", appContext").replace("__PACKAGE__", package);
            add(format!("src/androidTest/java/{source}/ExampleInstrumentedTest.kt"), instrumented);
        }
        ModuleKind::Library => {
            let kotlin = family_version(project.catalog.as_deref(), "org.jetbrains.kotlin.", KOTLIN_VERSION);
            let applied = plugins.apply("org.jetbrains.kotlin.jvm", &kotlin);
            add("build.gradle.kts".into(), format!(
                "plugins {{\n    id(\"java-library\")\n    {applied}\n}}\n\njava {{\n    sourceCompatibility = JavaVersion.VERSION_11\n    targetCompatibility = JavaVersion.VERSION_11\n}}\n{KOTLIN_TARGET}"
            ));
            add(format!("src/main/java/{source}/{}.kt", module.class_name), format!("package {package}\n\nclass {} {{\n}}\n", module.class_name));
        }
    }
    let (settings_path, settings) = &project.settings;
    out.push(ProjectFile { path: settings_path.clone(), text: include(settings_path, settings, &module.name) });
    if let (Some((path, before)), Some(after)) = (&project.root_build, plugins.root) {
        if *before != after {
            out.push(ProjectFile { path: path.clone(), text: after });
        }
    }
    if let (Some(before), Some(after)) = (&project.catalog, plugins.catalog) {
        if *before != after {
            out.push(ProjectFile { path: CATALOG_PATH.to_owned(), text: after });
        }
    }
    out
}

const KOTLIN_TARGET: &str = "kotlin {\n    compilerOptions {\n        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11\n    }\n}\n";

/// The file the IDE shows once the module is created.
pub fn first_file(module: &NewModule) -> String {
    let dir = module_dir(&module.name);
    match module.kind {
        ModuleKind::AndroidLibrary => format!("{dir}/build.gradle.kts"),
        ModuleKind::Library => format!("{dir}/src/main/java/{}/{}.kt", module.package.replace('.', "/"), module.class_name),
    }
}

#[cfg(test)]
mod tests;
