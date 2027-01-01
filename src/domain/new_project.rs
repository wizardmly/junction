//! New Project: what the wizard asks for, the checks on it, and the files of
//! each template as Android Studio writes them (Kotlin, Gradle Kotlin DSL,
//! a version catalog). The Gradle wrapper's own files come with the writer.

use std::path::{Path, PathBuf};

pub const AGP_VERSION: &str = "9.5.3";
pub const KOTLIN_VERSION: &str = "2.5.0";
pub const COMPILE_SDK: u32 = 37;

/// The wizard's minimum SDKs, newest last: API level and Android's name.
pub const MIN_SDKS: &[(u32, &str)] = &[
    (24, "Nougat; Android 7.0"),
    (25, "Nougat; Android 7.1.1"),
    (26, "Oreo; Android 8.0"),
    (27, "Oreo; Android 8.1"),
    (28, "Pie; Android 9.0"),
    (29, "Q; Android 10.0"),
    (30, "R; Android 11.0"),
    (31, "S; Android 12.0"),
    (33, "Tiramisu; Android 13.0"),
    (34, "UpsideDownCake; Android 14.0"),
    (35, "VanillaIceCream; Android 15.0"),
    (36, "Baklava; Android 16.0"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    /// A Compose activity with Material 3.
    #[default]
    EmptyActivity,
    /// The module and its resources, no code.
    NoActivity,
}

impl Template {
    pub const ALL: [Template; 2] = [Template::NoActivity, Template::EmptyActivity];

    pub fn title(self) -> &'static str {
        match self {
            Template::EmptyActivity => "Empty Activity",
            Template::NoActivity => "No Activity",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Template::EmptyActivity => "Creates a new empty activity with Jetpack Compose",
            Template::NoActivity => "Creates a new Android project with no activity",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewProject {
    pub template: Template,
    pub name: String,
    pub package: String,
    pub location: PathBuf,
    pub min_sdk: u32,
}

/// One file of the project, `path` relative to its folder with `/`.
#[derive(Debug, PartialEq, Eq)]
pub struct ProjectFile {
    pub path: String,
    pub text: String,
}

/// Where a new project is written.
pub trait ProjectWriter {
    /// Nothing is in the way: the folder is missing or empty.
    fn is_free(&self, dir: &Path) -> bool;
    fn write(&self, path: &Path, text: &str) -> Result<(), String>;
    /// The Gradle wrapper: its scripts, jar and properties.
    fn write_wrapper(&self, dir: &Path) -> Result<(), String>;
}

/// The name without the characters an identifier or a folder can't hold:
/// "My Application" → "MyApplication".
pub fn folder_name(name: &str) -> String {
    name.split_whitespace().collect::<String>()
}

/// The theme's name: the ASCII words of the project's name, joined.
fn identifier(name: &str) -> String {
    let joined: String = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map(|first| first.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
        })
        .collect();
    match joined.chars().next() {
        None => "App".to_owned(),
        Some(c) if c.is_ascii_digit() => format!("App{joined}"),
        Some(_) => joined,
    }
}

/// `com.example.myapplication` for "My Application".
pub fn default_package(name: &str) -> String {
    let last = identifier(name).to_ascii_lowercase();
    let last = if KEYWORDS.contains(&last.as_str()) { format!("{last}app") } else { last };
    format!("com.example.{last}")
}

/// Java's keywords and Kotlin's hard ones: no package segment may be one.
const KEYWORDS: &[&str] = &[
    "abstract", "as", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "continue", "default", "do", "double", "else", "enum", "extends", "false", "final", "finally", "float", "for", "fun", "goto", "if", "implements",
    "import", "in", "instanceof", "int", "interface", "is", "long", "native", "new", "null", "object", "package", "private", "protected", "public", "return", "short", "static", "strictfp", "super", "switch", "synchronized", "this", "throw", "throws",
    "transient", "true", "try", "typealias", "typeof", "val", "var", "void", "volatile", "when", "while",
];

pub fn name_error(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        Some("Please specify a name")
    } else if name.contains(|c: char| c.is_control() || "/\\:<>\"?*|".contains(c)) {
        Some("The name can't contain / \\ : < > \" ? * |")
    } else if name.trim().starts_with('.') {
        Some("The name can't start with '.'")
    } else {
        None
    }
}

pub fn package_error(package: &str) -> Option<String> {
    if package.is_empty() {
        return Some("Package name is missing".to_owned());
    }
    let segments: Vec<&str> = package.split('.').collect();
    if segments.len() < 2 {
        return Some("The package name must have at least one '.' separator".to_owned());
    }
    for segment in segments {
        let Some(first) = segment.chars().next() else { return Some("Package segments can't be empty".to_owned()) };
        if !first.is_ascii_alphabetic() {
            return Some(format!("The character '{first}' can't start a package segment"));
        }
        if let Some(bad) = segment.chars().find(|c| !c.is_ascii_alphanumeric() && *c != '_') {
            return Some(format!("The character '{bad}' isn't allowed in a package name"));
        }
        if KEYWORDS.contains(&segment) {
            return Some(format!("A package name can't contain the keyword '{segment}'"));
        }
    }
    None
}

/// The first problem that stops Finish, but for what is on disk.
pub fn error(project: &NewProject) -> Option<String> {
    name_error(&project.name)
        .map(str::to_owned)
        .or_else(|| package_error(&project.package))
        .or_else(|| (!project.location.is_absolute()).then(|| "The save location must be a full path".to_owned()))
}

fn kotlin_string(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$")
}

/// Text in `strings.xml`: XML's characters and Android's quoting.
fn resource_string(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\'', "\\'").replace('"', "\\\"");
    if escaped.starts_with('@') || escaped.starts_with('?') { format!("\\{escaped}") } else { escaped }
}

/// `local.properties` naming the SDK.
pub fn local_properties(sdk: &Path) -> String {
    let dir = sdk.to_string_lossy().replace('\\', "\\\\").replace(':', "\\:");
    format!("## This file must *NOT* be checked into Version Control Systems,\n# as it contains information specific to your local configuration.\n#\n# Location of the SDK. This is only used by Gradle.\nsdk.dir={dir}\n")
}

/// The template's files.
pub fn files(project: &NewProject) -> Vec<ProjectFile> {
    let compose = project.template == Template::EmptyActivity;
    let id = identifier(&project.name);
    let package = project.package.as_str();
    let fill = |template: &str| {
        template
            .replace("__PACKAGE__", package)
            .replace("__THEME__", &id)
            .replace("__MIN_SDK__", &project.min_sdk.to_string())
            .replace("__COMPILE_SDK__", &COMPILE_SDK.to_string())
            .replace("__AGP__", AGP_VERSION)
            .replace("__KOTLIN__", KOTLIN_VERSION)
            // Last: the name may hold any of the marks above.
            .replace("__ROOT_NAME__", &kotlin_string(&project.name))
            .replace("__APP_NAME__", &resource_string(&project.name))
    };
    let mut out = Vec::new();
    let mut add = |path: &str, template: &str| out.push(ProjectFile { path: path.to_owned(), text: fill(template) });

    add(".gitignore", templates::GITIGNORE);
    add("settings.gradle.kts", templates::SETTINGS);
    add("build.gradle.kts", if compose { templates::ROOT_BUILD_COMPOSE } else { templates::ROOT_BUILD });
    add("gradle.properties", templates::GRADLE_PROPERTIES);
    add("gradle/libs.versions.toml", if compose { templates::CATALOG_COMPOSE } else { templates::CATALOG });
    add("app/.gitignore", "/build\n");
    add("app/build.gradle.kts", &templates::app_build(compose));
    add("app/proguard-rules.pro", templates::PROGUARD);
    add("app/src/main/AndroidManifest.xml", if compose { templates::MANIFEST_COMPOSE } else { templates::MANIFEST });
    add("app/src/main/res/values/strings.xml", "<resources>\n    <string name=\"app_name\">__APP_NAME__</string>\n</resources>\n");
    add("app/src/main/res/values/colors.xml", templates::COLORS);
    add("app/src/main/res/values/themes.xml", if compose { templates::THEMES_COMPOSE } else { templates::THEMES });
    if !compose {
        add("app/src/main/res/values-night/themes.xml", templates::THEMES_NIGHT);
    }
    add("app/src/main/res/xml/backup_rules.xml", templates::BACKUP_RULES);
    add("app/src/main/res/xml/data_extraction_rules.xml", templates::EXTRACTION_RULES);
    add("app/src/main/res/drawable/ic_launcher_background.xml", templates::ICON_BACKGROUND);
    add("app/src/main/res/drawable/ic_launcher_foreground.xml", templates::ICON_FOREGROUND);
    for name in ["ic_launcher", "ic_launcher_round"] {
        add(&format!("app/src/main/res/mipmap-anydpi/{name}.xml"), templates::ICON_LEGACY);
        add(&format!("app/src/main/res/mipmap-anydpi-v26/{name}.xml"), templates::ICON_ADAPTIVE);
    }
    let dir = package.replace('.', "/");
    if compose {
        add(&format!("app/src/main/java/{dir}/MainActivity.kt"), templates::MAIN_ACTIVITY);
        add(&format!("app/src/main/java/{dir}/ui/theme/Color.kt"), templates::COLOR_KT);
        add(&format!("app/src/main/java/{dir}/ui/theme/Theme.kt"), templates::THEME_KT);
        add(&format!("app/src/main/java/{dir}/ui/theme/Type.kt"), templates::TYPE_KT);
    }
    add(&format!("app/src/test/java/{dir}/ExampleUnitTest.kt"), templates::UNIT_TEST);
    add(&format!("app/src/androidTest/java/{dir}/ExampleInstrumentedTest.kt"), templates::INSTRUMENTED_TEST);
    out
}

/// The file the IDE shows once the project is created.
pub fn first_file(project: &NewProject) -> Option<String> {
    (project.template == Template::EmptyActivity).then(|| format!("app/src/main/java/{}/MainActivity.kt", project.package.replace('.', "/")))
}

mod templates;
pub(crate) use templates::{INSTRUMENTED_TEST, PROGUARD, UNIT_TEST};

#[cfg(test)]
mod tests;
