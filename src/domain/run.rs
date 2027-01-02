//! Build and Run, as Android Studio's: Gradle modules and their build
//! variants, the "Android App" run configuration of each application
//! module, and the ports a run goes through (the build and the device).

use std::path::PathBuf;
use std::time::Duration;

use super::diagnostics::FileProblem;

/// What a Gradle module builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModuleType {
    /// `com.android.application`: installable, gets a run configuration.
    Application,
    /// `com.android.library` and the other Android plugins.
    AndroidLibrary,
    /// Plain Kotlin / Java.
    Jvm,
    Other,
}

impl ModuleType {
    pub fn key(self) -> &'static str {
        match self {
            ModuleType::Application => "application",
            ModuleType::AndroidLibrary => "library",
            ModuleType::Jvm => "jvm",
            ModuleType::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "application" => ModuleType::Application,
            "library" => ModuleType::AndroidLibrary,
            "jvm" => ModuleType::Jvm,
            _ => ModuleType::Other,
        }
    }

    pub fn is_android(self) -> bool {
        matches!(self, ModuleType::Application | ModuleType::AndroidLibrary)
    }
}

/// A module of a Gradle build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleInfo {
    /// ":app", or ":" for the root project.
    pub path: String,
    pub dir: PathBuf,
    pub kind: ModuleType,
    /// Android build variants ("debug", "release", "demoDebug"…), sorted.
    pub variants: Vec<String>,
}

impl ModuleInfo {
    /// The name Android Studio gives the module's run configuration and
    /// shows in Build Variants: the last segment of its path.
    pub fn name(&self) -> String {
        match self.path.rsplit(':').next() {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => self.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into()),
        }
    }

    /// The variant a module builds when none was picked: as Android
    /// Studio, the first debug one.
    pub fn default_variant(&self) -> String {
        self.variants
            .iter()
            .find(|v| *v == "debug")
            .or_else(|| self.variants.iter().find(|v| v.ends_with("Debug")))
            .or_else(|| self.variants.first())
            .cloned()
            .unwrap_or_else(|| "debug".into())
    }

    /// The task building it: `:app:assembleDebug`, `:lib:assemble`.
    pub fn assemble_task(&self, variant: &str) -> String {
        let prefix = if self.path == ":" { String::new() } else { self.path.clone() };
        if self.kind.is_android() {
            format!("{prefix}:assemble{}", capitalize(variant))
        } else {
            format!("{prefix}:assemble")
        }
    }
}

/// What Run knows of a target device for the build: its API level (and
/// codename for a preview) and its ABIs in the device's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceSpec {
    pub api: Option<u32>,
    pub codename: Option<String>,
    pub abis: Vec<String>,
}

impl DeviceSpec {
    /// From `getprop`: `ro.build.version.sdk`, `ro.build.version.codename`
    /// (`REL` on a release) and `ro.product.cpu.abilist`; without them
    /// (an AVD not booted yet) what is known otherwise.
    pub fn from_props(props: &std::collections::HashMap<String, String>, api: Option<u32>, codename: Option<&str>, abi: Option<&str>) -> DeviceSpec {
        let api = props.get("ro.build.version.sdk").and_then(|v| v.trim().parse().ok()).or(api);
        let codename = match props.get("ro.build.version.codename") {
            Some(c) => Some(c.trim().to_owned()).filter(|c| !c.is_empty() && c != "REL"),
            None => codename.map(str::to_owned),
        };
        let mut abis: Vec<String> = props.get("ro.product.cpu.abilist").map(|l| l.split(',').map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()).collect()).unwrap_or_default();
        if abis.is_empty() {
            abis.extend(abi.map(str::to_owned));
        }
        DeviceSpec { api, codename, abis }
    }
}

/// The Gradle properties a Run build gets for its target devices, as
/// Android Studio's `MakeBeforeRunTaskProvider.getDeviceSpecificArguments`
/// (with `AndroidDeviceSpecUtil.createTargetDeviceSpec`) passes them:
/// the API level when every device has the same one, so AGP dexes a
/// debuggable build for it (native multidex, no desugaring of what the
/// device has), and the ABIs when there is one device, so only its native
/// code is built and packaged.
pub fn device_properties(devices: &[&DeviceSpec]) -> Vec<(String, String)> {
    let mut properties = Vec::new();
    let Some(first) = devices.first() else {
        return properties;
    };
    if first.api.is_some() && devices.iter().all(|d| d.api == first.api && d.codename == first.codename) {
        properties.push(("android.injected.build.api".to_owned(), first.api.unwrap_or_default().to_string()));
        if let Some(codename) = &first.codename {
            properties.push(("android.injected.build.codename".to_owned(), codename.clone()));
        }
    }
    if devices.len() == 1 && !first.abis.is_empty() {
        properties.push(("android.injected.build.abi".to_owned(), first.abis.join(",")));
    }
    properties
}

pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// An "Android App" run configuration: one per application module unless
/// the user made their own (Edit Configurations).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunConfiguration {
    pub name: String,
    pub build_root: PathBuf,
    pub module: ModuleInfo,
    pub options: LaunchOptions,
    /// A Gradle configuration: its Run line (tasks and arguments,
    /// `clean :app:lint --info`); none for an Android App one.
    pub gradle: Option<String>,
    /// A JUnit or Android Instrumented Tests configuration: the module's
    /// tests it runs.
    pub junit: Option<JUnitTarget>,
    /// An Application configuration: the JVM module's main class it runs.
    pub application: Option<ApplicationTarget>,
    /// Made by running from the editor: kept among the last few, until the
    /// user saves it.
    pub temporary: bool,
}

/// IntelliJ's "Application" configuration: a `main` run by Gradle.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ApplicationTarget {
    pub main_class: String,
    /// The source set whose classpath it runs with: `main`, `test`.
    #[serde(default)]
    pub source_set: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vm_options: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub arguments: String,
    /// Empty: the project's directory.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub working_directory: String,
    /// As IntelliJ's field writes them: `A=1;B=2` (see [`parse_env`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub environment: String,
}

impl ApplicationTarget {
    /// The Gradle task IntelliJ adds to run it: `com.example.MainKt.main()`.
    pub fn task_name(&self) -> String {
        format!("{}.main()", self.main_class)
    }

    /// With its module: `:app:Main.main()`.
    pub fn task_path(&self, module: &str) -> String {
        format!("{}:{}", module.trim_end_matches(':'), self.task_name())
    }
}

/// The variables of IntelliJ's "Environment variables" field
/// (`EnvVariables.parseFromText`): `name=value` pairs separated by `;` or
/// new lines; a name or value in double quotes may hold `;` and `=`, with
/// `\\` and `\"` escapes. An item without `=` (there, a `.env` file) is
/// left out.
pub fn parse_env(text: &str) -> Vec<(String, String)> {
    let mut chars = text.chars().peekable();
    // One name or value, up to its separator.
    let mut item = move |name: bool| -> Option<(String, Option<char>)> {
        chars.peek()?;
        let ends = move |c: char| c == ';' || c == '\n' || (name && c == '=');
        let quoted = chars.next_if_eq(&'"').is_some();
        let mut out = String::new();
        if quoted {
            while let Some(c) = chars.next() {
                match c {
                    '\\' => out.push(chars.next().unwrap_or('\\')),
                    '"' => break,
                    c => out.push(c),
                }
            }
        }
        // What follows a closing quote is taken as it is.
        while let Some(c) = chars.next_if(|&c| !ends(c)) {
            out.push(c);
        }
        let out = if quoted { out } else { out.trim().to_owned() };
        Some((out, chars.next()))
    };
    let mut variables: Vec<(String, String)> = Vec::new();
    while let Some((name, end)) = item(true) {
        if end != Some('=') {
            continue;
        }
        let value = item(false).map(|(value, _)| value).unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        match variables.iter_mut().find(|(n, _)| *n == name) {
            Some(variable) => variable.1 = value,
            None => variables.push((name, value)),
        }
    }
    variables
}

/// How many temporary configurations IntelliJ keeps.
pub const TEMPORARY_LIMIT: usize = 5;

/// A temporary configuration joins the saved list: past the limit, the
/// oldest temporary one goes.
pub fn add_temporary(list: &mut Vec<SavedRunConfiguration>, new: SavedRunConfiguration) {
    list.push(new);
    let mut over = list.iter().filter(|c| c.temporary).count().saturating_sub(TEMPORARY_LIMIT);
    list.retain(|c| {
        let drop = c.temporary && over > 0;
        over -= drop as usize;
        !drop
    });
}

/// The source set of a file, from Gradle's `src/<set>/java` layout.
pub fn source_set_of(file: &str) -> String {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    parts
        .windows(3)
        .rev()
        .find(|w| w[0] == "src" && matches!(w[2], "java" | "kotlin"))
        .map_or("main", |w| w[1])
        .to_owned()
}

/// IntelliJ's JUnit configuration (and Android Studio's Android
/// Instrumented Tests one): its Test kind and what it names.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JUnitTarget {
    pub kind: JUnitKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub package: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub method: String,
    /// An Android Instrumented Tests configuration: the module's
    /// `androidTest` tests, on the connected devices.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub instrumented: bool,
    /// Android Instrumented Tests' instrumentation arguments: what
    /// `am instrument -e key value` passes the runner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JUnitKind {
    #[default]
    Package,
    Class,
    Method,
    /// Android Instrumented Tests' All in Module.
    Module,
}

impl JUnitKind {
    /// The Test kind dropdown's choices: JUnit's, or Android Instrumented
    /// Tests'.
    pub fn choices(instrumented: bool) -> &'static [JUnitKind] {
        if instrumented {
            &[JUnitKind::Module, JUnitKind::Package, JUnitKind::Class, JUnitKind::Method]
        } else {
            &[JUnitKind::Package, JUnitKind::Class, JUnitKind::Method]
        }
    }

    pub fn label(self, instrumented: bool) -> &'static str {
        match self {
            JUnitKind::Module => "All in Module",
            JUnitKind::Package if instrumented => "All in Package",
            JUnitKind::Package => "All in package",
            JUnitKind::Class => "Class",
            JUnitKind::Method => "Method",
        }
    }
}

/// Instrumentation arguments as `am instrument` takes them: `-e key value`
/// pairs (a value with spaces in double quotes); the problem with the
/// text otherwise.
pub fn parse_instrumentation_arguments(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut words = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let mut word = String::new();
        if c == '"' {
            chars.next();
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some(c) => word.push(c),
                    None => return Err("Unclosed quote in instrumentation arguments".into()),
                }
            }
        } else {
            while let Some(&c) = chars.peek().filter(|c| !c.is_whitespace()) {
                word.push(c);
                chars.next();
            }
        }
        words.push(word);
    }
    let mut out = Vec::new();
    let mut words = words.into_iter();
    while let Some(flag) = words.next() {
        if flag != "-e" {
            return Err(format!("Expected -e key value, found '{flag}'"));
        }
        let (Some(key), Some(value)) = (words.next(), words.next()) else { return Err("Expected -e key value".into()) };
        if key.is_empty() || !key.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-')) {
            return Err(format!("Invalid instrumentation argument name '{key}'"));
        }
        out.push((key, value));
    }
    Ok(out)
}

/// The arguments as `parse_instrumentation_arguments` reads them.
pub fn format_instrumentation_arguments(arguments: &[(String, String)]) -> String {
    let quoted = |v: &str| if v.is_empty() || v.contains(char::is_whitespace) { format!("\"{v}\"") } else { v.to_owned() };
    arguments.iter().map(|(k, v)| format!("-e {k} {}", quoted(v))).collect::<Vec<_>>().join(" ")
}

impl JUnitTarget {
    /// What keeps it from running, in IntelliJ's words.
    pub fn problem(&self) -> Option<&'static str> {
        match self.kind {
            JUnitKind::Module => None,
            JUnitKind::Package if self.instrumented && self.package.trim().is_empty() => Some("Package name not specified"),
            JUnitKind::Package => None,
            _ if self.class.trim().is_empty() => Some("No test class specified"),
            JUnitKind::Method if self.method.trim().is_empty() => Some("Method name not specified"),
            _ => None,
        }
    }

    /// What a test run's filters name, as a configuration: a package
    /// (`com.ex.*`, or nothing for all), a class or a method; none for
    /// several (Rerun Failed Tests' runs). All of an instrumented run's
    /// tests are All in Module.
    pub fn from_filters(filters: &[(String, Option<String>)], instrumented: bool) -> Option<Self> {
        let target = match filters {
            [] if instrumented => Some(Self { kind: JUnitKind::Module, ..Default::default() }),
            [] => Some(Self::default()),
            [(class, None)] => Some(match class.strip_suffix(".*") {
                Some(package) => Self { kind: JUnitKind::Package, package: package.into(), ..Default::default() },
                None => Self { kind: JUnitKind::Class, class: class.clone(), ..Default::default() },
            }),
            [(class, Some(method))] => Some(Self { kind: JUnitKind::Method, class: class.clone(), method: method.clone(), ..Default::default() }),
            _ => None,
        };
        target.map(|t| Self { instrumented, ..t })
    }

    /// The `(class, method)` filters a test run takes: none runs every
    /// test of the module (an empty package is the default one's, all).
    pub fn filters(&self) -> Vec<(String, Option<String>)> {
        let (package, class, method) = (self.package.trim(), self.class.trim(), self.method.trim());
        match self.kind {
            JUnitKind::Module => Vec::new(),
            JUnitKind::Package if package.is_empty() => Vec::new(),
            JUnitKind::Package => vec![(format!("{package}.*"), None)],
            JUnitKind::Class => vec![(class.to_owned(), None)],
            JUnitKind::Method => vec![(class.to_owned(), Some(method.to_owned()))],
        }
    }
}

/// What Launch starts, as the configuration's Launch Options say.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LaunchTarget {
    /// The launcher activity.
    #[default]
    DefaultActivity,
    /// An activity by class name (`.SettingsActivity` or the full name).
    Activity(String),
    /// Install only.
    Nothing,
}

/// The configuration's Installation and Launch Options.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LaunchOptions {
    /// Deploy: "Default APK"; off, "Nothing".
    #[serde(default = "yes")]
    pub deploy: bool,
    #[serde(default)]
    pub launch: LaunchTarget,
    /// Launch Flags: added to `am start` (`--es key value`, `-W`).
    #[serde(default)]
    pub flags: String,
    /// Miscellaneous › Logcat: "Show logcat automatically" (Android
    /// Studio's `SHOW_LOGCAT_AUTOMATICALLY`): Run and Debug open the app's
    /// Logcat tab.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_logcat: bool,
    /// "Clear log before launch" (`CLEAR_LOGCAT`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clear_logcat: bool,
    /// Before launch: what runs, in order, before the APK is installed.
    #[serde(default = "make_only", skip_serializing_if = "is_make_only")]
    pub before_launch: Vec<BeforeLaunch>,
    /// Deployment Target Options › Target.
    #[serde(default, skip_serializing_if = "DeployTarget::is_toolbar")]
    pub target: DeployTarget,
}

/// Deployment Target Options › Target, as Android Studio has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeployTarget {
    /// "Use the device/snapshot drop down": the toolbar's device (or the
    /// ones Select Multiple Devices… picked).
    #[default]
    Toolbar,
    /// "Specific devices": these, by Device Manager id (a serial, or a
    /// virtual device's name), whatever the toolbar picks.
    Specific(Vec<String>),
}

impl DeployTarget {
    pub fn is_toolbar(&self) -> bool {
        *self == DeployTarget::Toolbar
    }

    /// Why OK can't save it: Specific devices with none checked.
    pub fn problem(&self) -> Option<&'static str> {
        matches!(self, DeployTarget::Specific(ids) if ids.is_empty()).then_some("No devices selected for the deployment target")
    }
}

/// A Before launch task of a run configuration.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BeforeLaunch {
    /// Gradle-aware Make: the module's assemble task for the variant.
    Make,
    /// Run Gradle task: task names as typed (`clean :app:lint`).
    Gradle(String),
    /// Run External tool: a command line, run in the build's directory.
    External(String),
}

impl BeforeLaunch {
    /// The row in the Before launch list, as Android Studio words it.
    pub fn label(&self) -> String {
        match self {
            BeforeLaunch::Make => "Gradle-aware Make".into(),
            BeforeLaunch::Gradle(tasks) => format!("Run Gradle task '{}'", tasks.trim()),
            BeforeLaunch::External(command) => format!("Run External tool '{}'", command.trim()),
        }
    }
}

fn make_only() -> Vec<BeforeLaunch> {
    vec![BeforeLaunch::Make]
}

fn is_make_only(tasks: &Vec<BeforeLaunch>) -> bool {
    *tasks == make_only()
}

/// The words of a command line: split at spaces, except inside double
/// quotes (which are dropped).
pub fn split_command_line(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut any) = (false, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    words.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        words.push(word);
    }
    words
}

impl RunConfiguration {
    /// The Gradle tasks its Before launch list runs, in order: the first
    /// line of the Build window.
    pub fn gradle_tasks(&self, variant: &str) -> Vec<String> {
        self.options
            .before_launch
            .iter()
            .flat_map(|task| match task {
                BeforeLaunch::Make => vec![self.module.assemble_task(variant)],
                BeforeLaunch::Gradle(tasks) => split_command_line(tasks),
                BeforeLaunch::External(_) => Vec::new(),
            })
            .collect()
    }
}

fn yes() -> bool {
    true
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self { deploy: true, launch: LaunchTarget::DefaultActivity, flags: String::new(), show_logcat: false, clear_logcat: false, before_launch: make_only(), target: DeployTarget::Toolbar }
    }
}

/// A configuration as the project keeps it: its module by Gradle path.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedRunConfiguration {
    pub name: String,
    /// ":app".
    pub module: String,
    /// A Gradle configuration's Run line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradle: Option<String>,
    /// A JUnit configuration's tests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub junit: Option<JUnitTarget>,
    /// An Application configuration's main class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<ApplicationTarget>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub temporary: bool,
    #[serde(flatten)]
    pub options: LaunchOptions,
}

/// The `am start` Android Studio runs: the component, as a launcher
/// intent, waiting for the debugger with `-D`, then the Launch Flags.
pub fn start_command(component: &str, debug: bool, flags: &str) -> String {
    let wait = if debug { " -D" } else { "" };
    let flags = if flags.trim().is_empty() { String::new() } else { format!(" {}", flags.trim()) };
    format!("am start -n \"{component}\" -a android.intent.action.MAIN -c android.intent.category.LAUNCHER{wait}{flags}")
}

/// `pkg/.Activity` for a Specified Activity: a name starting with `.` is
/// the package's, a name with `/` is a component already.
pub fn activity_component(application_id: &str, activity: &str) -> String {
    let activity = activity.trim();
    if activity.contains('/') {
        activity.to_owned()
    } else {
        format!("{application_id}/{activity}")
    }
}

/// What a build left.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildResult {
    pub succeeded: bool,
    /// Stopped by the user.
    pub cancelled: bool,
    pub problems: Vec<FileProblem>,
    /// Gradle's "What went wrong" when the build failed: Android Studio's
    /// failure node in the Build window.
    pub failure: Option<String>,
}

/// The APKs a variant's build produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApkOutput {
    pub application_id: String,
    pub apks: Vec<PathBuf>,
}

/// A run's output, a line at a time: the line, and whether it came on
/// stderr.
pub type Printed<'a> = dyn FnMut(&str, bool) + 'a;

/// Runs Gradle tasks, streaming the output a line at a time.
pub trait TaskRunner {
    /// Runs the tasks with Gradle properties (`-Pname=value`) set.
    fn run_tasks(&self, build_root: &std::path::Path, tasks: &[String], properties: &[(String, String)], line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult;
    /// Run External tool: runs `command` (program, then arguments) in
    /// `dir`, streaming its output.
    fn run_program(&self, dir: &std::path::Path, command: &[String], line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult;
    /// The APKs of a module's variant, after it was assembled.
    fn apk_output(&self, module: &ModuleInfo, variant: &str) -> Option<ApkOutput>;
}

/// A connected device, as a run uses it.
pub trait DeviceBridge {
    /// `adb install`: how long it took, or the reason it failed
    /// (`INSTALL_FAILED_…`).
    fn install(&self, serial: &str, apks: &[PathBuf]) -> Result<Duration, String>;
    fn force_stop(&self, serial: &str, application_id: &str);
    /// The launcher activity, `pkg/.MainActivity` (TV apps: the Leanback one).
    fn launcher_activity(&self, serial: &str, application_id: &str) -> Option<String>;
    /// `am start`: the command as shown, or why it failed.
    /// With `debug`, the app waits for a debugger (`am start -D`).
    /// `flags`: the configuration's Launch Flags, added to the command.
    fn start(&self, serial: &str, component: &str, debug: bool, flags: &str) -> Result<(), String>;
    fn pid(&self, serial: &str, application_id: &str) -> Option<u32>;
    /// `adb logcat -c`: Clear log before launch.
    fn clear_logcat(&self, serial: &str);
}

/// The run configurations of a build: the saved ones (whose module is
/// still there), else one per application module by module path. Temporary
/// ones don't replace those: they follow them.
pub fn run_configurations(build_root: &std::path::Path, modules: &[ModuleInfo], saved: &[SavedRunConfiguration]) -> Vec<RunConfiguration> {
    let of = |list: &mut dyn Iterator<Item = &SavedRunConfiguration>| -> Vec<RunConfiguration> {
        list.filter_map(|s| {
                // A Gradle configuration runs in the build's root project.
                let module = match (&s.gradle, &s.junit) {
                    (Some(_), _) => ModuleInfo { path: ":".into(), dir: build_root.to_path_buf(), kind: ModuleType::Other, variants: Vec::new() },
                    // A JUnit configuration's module is any with tests.
                    (None, Some(_)) => modules.iter().find(|m| m.path == s.module)?.clone(),
                    // An Application configuration's is a JVM one.
                    (None, None) if s.application.is_some() => modules.iter().find(|m| m.path == s.module)?.clone(),
                    (None, None) => modules.iter().find(|m| m.path == s.module && m.kind == ModuleType::Application)?.clone(),
                };
                Some(RunConfiguration { name: s.name.clone(), build_root: build_root.to_path_buf(), module, options: s.options.clone(), gradle: s.gradle.clone(), junit: s.junit.clone(), application: s.application.clone(), temporary: s.temporary })
            })
            .collect()
    };
    if saved.iter().any(|s| !s.temporary) {
        return of(&mut saved.iter());
    }
    let mut out: Vec<RunConfiguration> = modules
        .iter()
        .filter(|m| m.kind == ModuleType::Application)
        .map(|m| RunConfiguration { name: m.name(), build_root: build_root.to_path_buf(), module: m.clone(), options: LaunchOptions::default(), gradle: None, junit: None, application: None, temporary: false })
        .collect();
    out.sort_by(|a, b| a.module.path.cmp(&b.module.path));
    out.extend(of(&mut saved.iter()));
    out
}

/// "Install successfully finished in 1 s 230 ms.": Android Studio's
/// duration format.
pub fn duration_label(d: Duration) -> String {
    let ms = d.as_millis();
    let (s, ms) = (ms / 1000, ms % 1000);
    match (s / 60, s % 60) {
        (0, 0) => format!("{ms} ms"),
        (0, s) => format!("{s} s {ms} ms"),
        (m, s) => format!("{m} m {s} s {ms} ms"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_environment_variables() {
        let env = |text| parse_env(text).into_iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>();
        assert_eq!(env("t1=val1;t2=val2;;empty=;noise;"), ["t1=val1", "t2=val2", "empty="]);
        assert_eq!(env("A=  x  ;\n  B=y;\n\"  C\"=z;D=\"  d;=  \""), ["A=x", "B=y", "  C=z", "D=  d;=  "]);
        assert_eq!(env(r#"k="value"blah;p=C:\dir\;q="C:\\dir\\";r="a\"b""#), ["k=valueblah", r"p=C:\dir\", r"q=C:\dir\", "r=a\"b"]);
        assert_eq!(env("a=1;a=2;url=http://h/?x=1"), ["a=2", "url=http://h/?x=1"]);
        assert_eq!(env(""), Vec::<String>::new());
    }

    #[test]
    fn temporary_application_configurations() {
        let m = |path: &str, kind| ModuleInfo { path: path.into(), dir: PathBuf::from("/p"), kind, variants: Vec::new() };
        let modules = [m(":app", ModuleType::Application), m(":core", ModuleType::Jvm)];
        let temporary = |n: usize| SavedRunConfiguration {
            name: format!("Main{n}"),
            module: ":core".into(),
            gradle: None,
            junit: None,
            application: Some(ApplicationTarget { main_class: format!("Main{n}"), source_set: "main".into(), ..Default::default() }),
            temporary: true,
            options: LaunchOptions { before_launch: Vec::new(), ..Default::default() },
        };
        let mut list = Vec::new();
        (0..7).for_each(|n| add_temporary(&mut list, temporary(n)));
        assert_eq!(list.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Main2", "Main3", "Main4", "Main5", "Main6"]);
        // Temporary ones follow the applications' defaults…
        let names = |saved: &[SavedRunConfiguration]| run_configurations(std::path::Path::new("/p"), &modules, saved).into_iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names(&list[4..]), ["app", "Main6"]);
        // …which a saved one replaces.
        list[4].temporary = false;
        assert_eq!(names(&list[4..]), ["Main6"]);
        let json = serde_json::to_string(&temporary(1)).unwrap();
        assert_eq!(serde_json::from_str::<SavedRunConfiguration>(&json).unwrap(), temporary(1));
        assert_eq!(source_set_of("/p/core/src/test/kotlin/a/B.kt"), "test");
        assert_eq!(source_set_of("C:\\p\\src\\main\\java\\B.java"), "main");
        assert_eq!(source_set_of("/p/Main.kt"), "main");
    }

    #[test]
    fn device_properties_as_android_studio() {
        let props: std::collections::HashMap<String, String> =
            [("ro.build.version.sdk", "35"), ("ro.build.version.codename", "REL"), ("ro.product.cpu.abilist", "arm64-v8a,armeabi-v7a,armeabi")].into_iter().map(|(k, v)| (k.into(), v.into())).collect();
        let phone = DeviceSpec::from_props(&props, None, None, None);
        assert_eq!(phone, DeviceSpec { api: Some(35), codename: None, abis: vec!["arm64-v8a".into(), "armeabi-v7a".into(), "armeabi".into()] });
        // A virtual device not booted yet: what its AVD says.
        let avd = DeviceSpec::from_props(&Default::default(), Some(34), None, Some("x86_64"));
        assert_eq!(device_properties(&[&avd]), vec![("android.injected.build.api".into(), "34".into()), ("android.injected.build.abi".into(), "x86_64".into())]);
        // Different API levels: neither.
        assert!(device_properties(&[&phone, &avd]).is_empty());
        let preview = DeviceSpec { api: Some(36), codename: Some("Baklava".into()), abis: Vec::new() };
        assert_eq!(device_properties(&[&preview]), vec![("android.injected.build.api".into(), "36".into()), ("android.injected.build.codename".into(), "Baklava".into())]);
        assert!(device_properties(&[]).is_empty());
    }

    #[test]
    fn instrumentation_arguments() {
        let parsed = parse_instrumentation_arguments(r#"-e size small  -e note "two words" -e empty """#).unwrap();
        assert_eq!(parsed, vec![("size".into(), "small".into()), ("note".into(), "two words".into()), ("empty".into(), String::new())]);
        assert_eq!(format_instrumentation_arguments(&parsed), r#"-e size small -e note "two words" -e empty """#);
        assert_eq!(parse_instrumentation_arguments("  ").unwrap(), Vec::new());
        assert!(parse_instrumentation_arguments("size small").is_err());
        assert!(parse_instrumentation_arguments("-e size").is_err());
        assert!(parse_instrumentation_arguments("-e \"a b\" c").is_err());
        assert!(parse_instrumentation_arguments("-e a \"open").is_err());
    }

    #[test]
    fn modules_and_configurations() {
        let m = |path: &str, kind, variants: &[&str]| ModuleInfo { path: path.into(), dir: PathBuf::from("/p").join(path.trim_start_matches(':')), kind, variants: variants.iter().map(|v| v.to_string()).collect() };
        let app = m(":app", ModuleType::Application, &["debug", "release"]);
        assert_eq!(app.assemble_task("debug"), ":app:assembleDebug");
        assert_eq!(app.default_variant(), "debug");
        let flavored = m(":tv", ModuleType::Application, &["demoDebug", "demoRelease", "fullDebug"]);
        assert_eq!(flavored.default_variant(), "demoDebug");
        assert_eq!(m(":core", ModuleType::Jvm, &[]).assemble_task("debug"), ":core:assemble");
        let configs = run_configurations(std::path::Path::new("/p"), &[flavored, m(":lib", ModuleType::AndroidLibrary, &["debug"]), app], &[]);
        assert_eq!(configs.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["app", "tv"]);
        // Saved ones instead, those whose module is gone left out.
        let mut settings = LaunchOptions { launch: LaunchTarget::Activity(".SettingsActivity".into()), ..Default::default() };
        settings.flags = "-W".into();
        let saved = [
            SavedRunConfiguration { name: "Settings".into(), module: ":app".into(), gradle: None, junit: None, application: None, temporary: false, options: settings.clone() },
            SavedRunConfiguration { name: "Old".into(), module: ":gone".into(), gradle: None, junit: None, application: None, temporary: false, options: LaunchOptions::default() },
            SavedRunConfiguration { name: "lint".into(), module: String::new(), gradle: Some(":app:lint".into()), junit: None, application: None, temporary: false, options: LaunchOptions { before_launch: Vec::new(), ..Default::default() } },
        ];
        let configs = run_configurations(std::path::Path::new("/p"), &[m(":app", ModuleType::Application, &["debug"])], &saved);
        assert_eq!((configs.len(), configs[0].name.as_str(), &configs[0].options), (2, "Settings", &settings));
        assert_eq!((configs[1].gradle.as_deref(), configs[1].module.dir.as_path()), (Some(":app:lint"), std::path::Path::new("/p")));
        // A JUnit configuration takes any module.
        let junit = JUnitTarget { kind: JUnitKind::Class, class: "com.ex.CalcTest".into(), ..Default::default() };
        let saved = [SavedRunConfiguration { name: "CalcTest".into(), module: ":core".into(), gradle: None, junit: Some(junit.clone()), application: None, temporary: false, options: LaunchOptions::default() }];
        let configs = run_configurations(std::path::Path::new("/p"), &[m(":core", ModuleType::Jvm, &[])], &saved);
        assert_eq!((configs[0].module.path.as_str(), configs[0].junit.as_ref()), (":core", Some(&junit)));
        assert_eq!(activity_component("com.ex", ".SettingsActivity"), "com.ex/.SettingsActivity");
        assert_eq!(activity_component("com.ex", "com.lib.Scan"), "com.ex/com.lib.Scan");
        assert_eq!(activity_component("com.ex", "other/.Main"), "other/.Main");
        // Saved before the options existed: deploy, default activity.
        let read: SavedRunConfiguration = serde_json::from_str(r#"{"name":"a","module":":app"}"#).unwrap();
        assert_eq!(read.options, LaunchOptions::default());
        assert_eq!(duration_label(Duration::from_millis(1230)), "1 s 230 ms");
        assert_eq!(duration_label(Duration::from_millis(95)), "95 ms");
    }

    #[test]
    fn junit_targets() {
        let mut t = JUnitTarget::default();
        assert_eq!((t.problem(), t.filters()), (None, vec![]));
        t.package = "com.ex".into();
        assert_eq!(t.filters(), vec![("com.ex.*".to_owned(), None)]);
        t.kind = JUnitKind::Class;
        assert_eq!(t.problem(), Some("No test class specified"));
        t.class = "com.ex.CalcTest".into();
        assert_eq!(t.filters(), vec![("com.ex.CalcTest".to_owned(), None)]);
        t.kind = JUnitKind::Method;
        assert_eq!(t.problem(), Some("Method name not specified"));
        t.method = "adds".into();
        assert_eq!((t.problem(), t.filters()), (None, vec![("com.ex.CalcTest".to_owned(), Some("adds".to_owned()))]));
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<JUnitTarget>(&json).unwrap(), t);
        // A temporary configuration's filters, back.
        for target in [JUnitTarget { package: String::new(), ..t.clone() }, JUnitTarget { kind: JUnitKind::Package, package: "com.ex".into(), ..Default::default() }, JUnitTarget::default()] {
            assert_eq!(JUnitTarget::from_filters(&target.filters(), false), Some(target));
        }
        assert_eq!(JUnitTarget::from_filters(&[("A".into(), None), ("B".into(), None)], false), None);
        // Android Instrumented Tests: All in Module, and a package must be named.
        let module = JUnitTarget { kind: JUnitKind::Module, instrumented: true, ..Default::default() };
        assert_eq!(JUnitTarget::from_filters(&[], true), Some(module.clone()));
        assert_eq!((module.filters(), module.problem()), (Vec::new(), None));
        let package = JUnitTarget { kind: JUnitKind::Package, instrumented: true, ..Default::default() };
        assert_eq!(package.problem(), Some("Package name not specified"));
        let json = serde_json::to_string(&module).unwrap();
        assert_eq!(serde_json::from_str::<JUnitTarget>(&json).unwrap(), module);
        assert!(!serde_json::to_string(&JUnitTarget::default()).unwrap().contains("instrumented"));
    }

    #[test]
    fn before_launch_tasks() {
        assert_eq!(split_command_line(r#"clean  :app:lint "a b"c"#), ["clean", ":app:lint", "a bc"]);
        assert_eq!(split_command_line(r#"x "" y"#), ["x", "", "y"]);
        let module = ModuleInfo { path: ":app".into(), dir: "/p/app".into(), kind: ModuleType::Application, variants: vec!["debug".into()] };
        let mut config = RunConfiguration { name: "app".into(), build_root: "/p".into(), module, options: LaunchOptions::default(), gradle: None, junit: None, application: None, temporary: false };
        assert_eq!(config.gradle_tasks("debug"), [":app:assembleDebug"]);
        config.options.before_launch = vec![BeforeLaunch::Gradle("clean".into()), BeforeLaunch::External("echo hi".into()), BeforeLaunch::Make];
        assert_eq!(config.gradle_tasks("debug"), ["clean", ":app:assembleDebug"]);
        assert_eq!(BeforeLaunch::Gradle(":app:lint".into()).label(), "Run Gradle task ':app:lint'");
        // Only a changed list is saved.
        let saved = |options: LaunchOptions| serde_json::to_string(&SavedRunConfiguration { name: "a".into(), module: ":app".into(), gradle: None, junit: None, application: None, temporary: false, options }).unwrap();
        assert!(!saved(LaunchOptions::default()).contains("before_launch"));
        let json = saved(config.options.clone());
        let read: SavedRunConfiguration = serde_json::from_str(&json).unwrap();
        assert_eq!(read.options.before_launch, config.options.before_launch);
    }

    #[test]
    fn deployment_targets() {
        let saved = |options: LaunchOptions| serde_json::to_string(&SavedRunConfiguration { name: "a".into(), module: ":app".into(), gradle: None, junit: None, application: None, temporary: false, options }).unwrap();
        assert!(!saved(LaunchOptions::default()).contains("target"));
        let specific = LaunchOptions { target: DeployTarget::Specific(vec!["emulator-5554".into(), "Pixel_7_API_34".into()]), ..Default::default() };
        let read: SavedRunConfiguration = serde_json::from_str(&saved(specific.clone())).unwrap();
        assert_eq!(read.options.target, specific.target);
        assert_eq!(DeployTarget::Specific(Vec::new()).problem(), Some("No devices selected for the deployment target"));
        assert_eq!(specific.target.problem(), None);
        assert_eq!(DeployTarget::Toolbar.problem(), None);
    }
}
