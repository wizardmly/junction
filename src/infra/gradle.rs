//! The build system port over the project's Gradle wrapper: finds the
//! module of a file, runs its compile task and reads the Kotlin and Java
//! compilers' messages out of the output.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::domain::build::{self, BuildSystem, CompileReport, GradleDistribution, Module, ModuleKind};
use crate::domain::diagnostics::{FileProblem, Origin, Pos, Problem, Severity};
use crate::domain::run::{ApkOutput, BuildResult, ModuleInfo, Printed, TaskRunner};

pub struct GradleBuild;

impl BuildSystem for GradleBuild {
    fn module_of(&self, file: &Path) -> Option<Module> {
        let dir = file.ancestors().skip(1).find(|d| has_any(d, &["build.gradle.kts", "build.gradle"]))?.to_path_buf();
        let build_root = dir.ancestors().find(|d| has_any(d, &["settings.gradle.kts", "settings.gradle"])).unwrap_or(&dir).to_path_buf();
        let kind = if is_android(&dir) { ModuleKind::Android } else { ModuleKind::Jvm };
        Some(Module { path: build::project_path(&build_root, &dir), build_root, dir, kind })
    }

    fn compile(&self, module: &Module, variant: &str) -> CompileReport {
        let task = module.compile_task(variant);
        let mut command = gradle(&module.build_root);
        command.arg(&task);
        // After a build of the project running now, so the daemon it uses
        // takes this one too (a busy daemon makes Gradle start another).
        let _turn = BuildTurn::wait(&module.build_root, &mut |_| {}, &|| false);
        match command.output() {
            Ok(out) => {
                let mut output = String::from_utf8_lossy(&out.stdout).into_owned();
                output.push_str(&String::from_utf8_lossy(&out.stderr));
                CompileReport { succeeded: out.status.success(), problems: parse_output(&output), output }
            }
            Err(e) => CompileReport { succeeded: false, problems: Vec::new(), output: format!("Could not run Gradle: {e}") },
        }
    }
}

impl TaskRunner for GradleBuild {
    fn run_tasks(&self, build_root: &Path, tasks: &[String], properties: &[(String, String)], line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult {
        line(&environment(build_root), false);
        let mut command = gradle(build_root);
        command.args(tasks);
        command.args(properties.iter().map(|(name, value)| format!("-P{name}={value}")));
        let (succeeded, was_cancelled, output) = stream_marked(command, line, cancelled);
        if let Some(hint) = build::missing_dll(&output) {
            line(&hint, true);
        }
        let failure = if succeeded || was_cancelled { None } else { build::failure_summary(&output) };
        BuildResult { succeeded, cancelled: was_cancelled, problems: parse_output(&output), failure }
    }

    fn run_program(&self, dir: &Path, command: &[String], line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult {
        let Some((program, args)) = command.split_first() else {
            return BuildResult { succeeded: true, ..Default::default() };
        };
        let mut process = Command::new(program);
        process.args(args).current_dir(dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            process.creation_flags(0x0800_0000);
        }
        let (status, cancelled, output) = stream_named(process, program, line, cancelled);
        let succeeded = status.is_some_and(|s| s.success());
        BuildResult { succeeded, cancelled, failure: (!succeeded && !cancelled).then(|| format!("External tool '{program}' failed")), problems: parse_output(&output) }
    }

    fn apk_output(&self, module: &ModuleInfo, variant: &str) -> Option<ApkOutput> {
        apk_output(&module.dir.join("build/outputs/apk"), variant)
    }
}

/// Runs Gradle, passing its output (both pipes, in the order lines
/// arrive) a line at a time; stops it when `cancelled` says so. Whether it
/// succeeded, whether it was stopped, and the whole output.
/// Waits for any other Gradle run of the same build first (see
/// [`BuildTurn`]).
pub fn stream(command: Command, line: &mut dyn FnMut(&str), cancelled: &dyn Fn() -> bool) -> (bool, bool, String) {
    stream_marked(command, &mut |l, _| line(l), cancelled)
}

/// [`stream`], saying which lines came on stderr.
fn stream_marked(command: Command, line: &mut Printed, cancelled: &dyn Fn() -> bool) -> (bool, bool, String) {
    let root = command.get_current_dir().map(Path::to_path_buf).unwrap_or_default();
    let Some(_turn) = BuildTurn::wait(&root, &mut |l| line(l, false), cancelled) else {
        return (false, true, String::new());
    };
    let (status, was_cancelled, output) = stream_named(command, "Gradle", line, cancelled);
    (status.is_some_and(|s| s.success()), was_cancelled, output)
}

/// Runs a command typed into Run Anything: `command[0]` with the rest as
/// its arguments, in `dir`. Its exit code, none when it did not start or
/// was stopped.
pub fn run_command(dir: &Path, command: &[String], line: &mut Printed, cancelled: &dyn Fn() -> bool) -> Option<i32> {
    let (program, args) = command.split_first()?;
    let mut process = Command::new(program);
    process.args(args).current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        process.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let (status, was_cancelled, _) = stream_named(process, program, line, cancelled);
    // Killed by a signal: no code.
    status.filter(|_| !was_cancelled).map(|s| s.code().unwrap_or(-1))
}

/// Builds of the project whose Gradle runs now, by build root.
static RUNNING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
static RUNNING_DONE: std::sync::Condvar = std::sync::Condvar::new();

/// One Gradle run of a build at a time, as Android Studio queues its
/// builds: a daemon runs one build at a time, so a second client while one
/// runs (compile on save while Run builds, or two modules saved together)
/// makes Gradle start another daemon, which configures the whole project
/// cold and doubles the memory, and both then wait on the same task
/// outputs anyway. Dropping it lets the next run go.
pub struct BuildTurn(PathBuf);

impl BuildTurn {
    /// Waits for this build's turn, telling `line` once when it has to;
    /// none when `cancelled` says so meanwhile.
    pub fn wait(build_root: &Path, line: &mut dyn FnMut(&str), cancelled: &dyn Fn() -> bool) -> Option<BuildTurn> {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        let mut told = false;
        while running.iter().any(|r| r == build_root) {
            if cancelled() {
                return None;
            }
            if !told {
                told = true;
                line("Waiting for the Gradle build already running in this project to finish...");
            }
            running = RUNNING_DONE.wait_timeout(running, std::time::Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
        }
        running.push(build_root.to_path_buf());
        Some(BuildTurn(build_root.to_path_buf()))
    }
}

impl Drop for BuildTurn {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = running.iter().position(|r| *r == self.0) {
            running.remove(i);
        }
        RUNNING_DONE.notify_all();
    }
}

/// [`stream`] for any program, `what` naming it when it can't start.
fn stream_named(mut command: Command, what: &str, line: &mut Printed, cancelled: &dyn Fn() -> bool) -> (Option<std::process::ExitStatus>, bool, String) {
    use std::io::BufRead as _;
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            let message = format!("Could not run {what}: {e}");
            line(&message, true);
            return (None, false, message);
        }
    };
    let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
    let pipes: Vec<(Box<dyn std::io::Read + Send>, bool)> = vec![(Box::new(child.stdout.take().unwrap()), false), (Box::new(child.stderr.take().unwrap()), true)];
    for (pipe, stderr) in pipes {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                if tx.send((l, stderr)).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    let mut output = String::new();
    let mut stopped_at: Option<std::time::Instant> = None;
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok((l, stderr)) => {
                line(&l, stderr);
                output.push_str(&l);
                output.push('\n');
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        // Stopping the client cancels the build in the daemon.
        if stopped_at.is_none() && cancelled() {
            stopped_at = Some(std::time::Instant::now());
            kill_tree(&mut child);
        }
        // Something it started may still hold the pipes.
        if stopped_at.is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(3)) {
            break;
        }
    }
    let was_cancelled = stopped_at.is_some();
    // A stopped run didn't succeed, however its client exited.
    let status = child.wait().ok().filter(|_| !was_cancelled);
    (status, was_cancelled, output)
}

/// Kills Gradle's client: on Windows `cmd` and the wrapper's java under it.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).creation_flags(0x0800_0000).output();
    }
    let _ = child.kill();
}

/// The variant's `output-metadata.json` under `build/outputs/apk` (AGP
/// 4.1+): its application ID and APK files.
pub fn apk_output(apk_dir: &Path, variant: &str) -> Option<ApkOutput> {
    fn find(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() && depth < 3 {
                find(&path, depth + 1, out);
            } else if path.file_name().is_some_and(|n| n == "output-metadata.json") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    find(apk_dir, 0, &mut files);
    files.into_iter().find_map(|file| {
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
        if json["variantName"].as_str() != Some(variant) {
            return None;
        }
        let dir = file.parent()?;
        let apks: Vec<PathBuf> = json["elements"].as_array()?.iter().filter_map(|e| e["outputFile"].as_str()).map(|f| dir.join(f)).filter(|p| p.is_file()).collect();
        (!apks.is_empty()).then(|| ApkOutput { application_id: json["applicationId"].as_str().unwrap_or_default().to_owned(), apks })
    })
}

/// The build and module of a file from the build files alone, for before
/// the first sync: the nearest directory with a build script holds the
/// module, the nearest with a settings script above it is the build.
pub fn module_from_files(file: &Path) -> Option<(PathBuf, crate::domain::run::ModuleInfo)> {
    use crate::domain::run::{ModuleInfo, ModuleType};
    const BUILD: &[&str] = &["build.gradle.kts", "build.gradle"];
    const SETTINGS: &[&str] = &["settings.gradle.kts", "settings.gradle"];
    let module_dir = file.ancestors().skip(1).find(|d| has_any(d, BUILD) || has_any(d, SETTINGS))?;
    let root = module_dir.ancestors().find(|d| has_any(d, SETTINGS)).unwrap_or(module_dir);
    let rel = module_dir.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let path = format!(":{}", parts.join(":"));
    let kind = if !is_android(module_dir) {
        ModuleType::Jvm
    } else if ["build.gradle.kts", "build.gradle"].iter().filter_map(|n| std::fs::read_to_string(module_dir.join(n)).ok()).any(|t| t.contains("com.android.application") || t.contains("android.application")) {
        ModuleType::Application
    } else {
        ModuleType::AndroidLibrary
    };
    Some((root.to_path_buf(), ModuleInfo { path, dir: module_dir.to_path_buf(), kind, variants: Vec::new() }))
}

fn has_any(dir: &Path, names: &[&str]) -> bool {
    names.iter().any(|n| dir.join(n).is_file())
}

/// An Android module: a manifest in its main source set, or the Android
/// Gradle plugin applied in its build file.
fn is_android(dir: &Path) -> bool {
    if dir.join("src/main/AndroidManifest.xml").is_file() {
        return true;
    }
    let text = ["build.gradle.kts", "build.gradle"].iter().find_map(|n| std::fs::read_to_string(dir.join(n)).ok()).unwrap_or_default();
    text.contains("com.android.") || text.contains("plugins.android.") || text.contains("android {")
}

/// Settings › Build Tools › Gradle, as every Gradle run uses them; the UI
/// keeps them current.
#[derive(Clone, Debug, Default)]
pub struct GradleOptions {
    /// Each build's Gradle JDK setting, by build root key.
    pub jdk: std::collections::BTreeMap<String, String>,
    /// Each build's Gradle installation ("Specified location"), by build
    /// root key; none runs the wrapper.
    pub distribution: std::collections::BTreeMap<String, String>,
    /// Gradle user home (`GRADLE_USER_HOME`); empty is Gradle's own.
    pub user_home: String,
    /// Offline work: `--offline`.
    pub offline: bool,
}

static OPTIONS: std::sync::RwLock<Option<GradleOptions>> = std::sync::RwLock::new(None);

pub fn set_options(options: GradleOptions) {
    *OPTIONS.write().unwrap() = Some(options);
}

fn options() -> GradleOptions {
    OPTIONS.read().unwrap().clone().unwrap_or_default()
}

/// How a build runs Gradle: its setting, else the wrapper.
pub fn distribution_for(build_root: &Path) -> GradleDistribution {
    let key = crate::domain::diagnostics::file_key(build_root);
    match options().distribution.get(&key) {
        Some(home) if !home.is_empty() => GradleDistribution::Local(PathBuf::from(home)),
        _ => GradleDistribution::Wrapper,
    }
}

/// A Gradle installation's launcher: `bin/gradle` (`gradle.bat`).
pub fn local_gradle(home: &Path) -> PathBuf {
    home.join("bin").join(if cfg!(windows) { "gradle.bat" } else { "gradle" })
}

/// The version the build's wrapper downloads, if it has one.
pub fn wrapper_version(build_root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(build_root.join("gradle/wrapper/gradle-wrapper.properties")).ok()?;
    build::wrapper_version(&text)
}

/// The JDK a build's Gradle runs on: its setting, else Android Studio's
/// choice (see `domain::jdk::pick`).
pub fn jdk_for(build_root: &Path) -> Option<crate::domain::jdk::Jdk> {
    use crate::domain::jdk::{pick, GradleJdk};
    let key = crate::domain::diagnostics::file_key(build_root);
    let setting = options().jdk.get(&key).map(|k| GradleJdk::from_key(k)).unwrap_or_default();
    let found = super::jdk_discovery::discover(&super::jdk_discovery::Env::current(), Some(build_root));
    pick(&setting, &found).cloned()
}

/// The build's second line: the JDK Gradle runs on and, on Windows, the
/// system's version, for reading a failure.
pub fn environment(build_root: &Path) -> String {
    let jdk = jdk_for(build_root).map(|j| j.label()).unwrap_or_else(|| "none found (Gradle uses java on the PATH)".into());
    let mut line = format!("Gradle JDK: {jdk}");
    if let GradleDistribution::Local(home) = distribution_for(build_root) {
        line.push_str(&format!(" · Gradle: {}", home.display()));
    }
    if options().offline {
        line.push_str(" · offline");
    }
    if let Some(os) = os_version() {
        line.push_str(&format!(" · {os}"));
    }
    line
}

/// `Windows 10.0.19045`, as the system reports it (`RtlGetVersion`, which
/// unlike `GetVersionEx` doesn't depend on the program's manifest).
#[cfg(windows)]
fn os_version() -> Option<String> {
    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }
    let mut info = OsVersionInfo { size: std::mem::size_of::<OsVersionInfo>() as u32, major: 0, minor: 0, build: 0, platform: 0, service_pack: [0; 128] };
    (unsafe { RtlGetVersion(&mut info) } == 0).then(|| format!("Windows {}.{}.{}", info.major, info.minor, info.build))
}

#[cfg(not(windows))]
fn os_version() -> Option<String> {
    None
}

/// Gradle for a build: its wrapper, plain output, the build's Gradle JDK,
/// no console window on Windows. As Android Studio, every run tells the
/// Android Gradle plugin it comes from the IDE, and leaves the daemon's
/// idle timeout to Gradle (3 hours unless `gradle.properties` says
/// otherwise): a daemon gone after a coffee break makes the next build
/// start cold, configuring every project again with nothing JIT-compiled.
pub fn gradle(build_root: &Path) -> Command {
    let options = options();
    let mut command = match distribution_for(build_root) {
        GradleDistribution::Local(home) => Command::new(local_gradle(&home)),
        GradleDistribution::Wrapper => gradle_command(build_root),
    };
    command.arg("--console=plain").arg(format!("-P{INVOKED_FROM_IDE}=true")).current_dir(build_root);
    if options.offline {
        command.arg("--offline");
    }
    if !options.user_home.is_empty() {
        command.env("GRADLE_USER_HOME", &options.user_home);
    }
    if let Some(jdk) = jdk_for(build_root) {
        command.env("JAVA_HOME", &jdk.home);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

/// AGP's `AndroidProject.PROPERTY_INVOKED_FROM_IDE`, which Android
/// Studio's `GradleTasksExecutorImpl` passes to every build.
const INVOKED_FROM_IDE: &str = "android.injected.invoked.from.ide";

/// The wrapper in the build root, else `gradle` on the PATH. On Windows the
/// batch file is run as it is: Rust quotes its arguments for cmd, so a
/// signing password with `&`, `^` or `%` reaches Gradle unchanged.
fn gradle_command(root: &Path) -> Command {
    let wrapper = root.join(if cfg!(windows) { "gradlew.bat" } else { "gradlew" });
    if wrapper.is_file() {
        return Command::new(wrapper);
    }
    Command::new(if cfg!(windows) { "gradle.bat" } else { "gradle" })
}

/// The compilers' messages in Gradle's output:
/// - AAPT: `ERROR: /path/res/layout/a.xml:10: AAPT: error: message`,
/// - Kotlin 2: `e: file:///path/A.kt:12:5 message` (`w:` for warnings),
/// - Kotlin 1: `e: /path/A.kt: (12, 5): message`,
/// - javac: `/path/A.java:12: error: message`, then the source line and a
///   caret line marking the column, then detail lines (`symbol: …`).
pub fn parse_output(output: &str) -> Vec<FileProblem> {
    static KOTLIN: OnceLock<regex::Regex> = OnceLock::new();
    static KOTLIN_OLD: OnceLock<regex::Regex> = OnceLock::new();
    static JAVA: OnceLock<regex::Regex> = OnceLock::new();
    let kotlin = KOTLIN.get_or_init(|| regex::Regex::new(r"^([ew]): (?:file://)?(.+?\.kts?):(\d+):(\d+) (.*)$").unwrap());
    let kotlin_old = KOTLIN_OLD.get_or_init(|| regex::Regex::new(r"^([ew]): (.+?\.kts?): \((\d+), (\d+)\): (.*)$").unwrap());
    let java = JAVA.get_or_init(|| regex::Regex::new(r"^(.+?\.java):(\d+): (error|warning): (.*)$").unwrap());
    static AAPT: OnceLock<regex::Regex> = OnceLock::new();
    let aapt = AAPT.get_or_init(|| regex::Regex::new(r"^(?:ERROR|WARNING):\s*(.+?\.xml):(\d+):\s*AAPT: (error|warning): (.*)$").unwrap());
    let lines: Vec<&str> = output.lines().collect();
    let mut out: Vec<FileProblem> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        if let Some(c) = kotlin.captures(line).or_else(|| kotlin_old.captures(line)) {
            let severity = if &c[1] == "e" { Severity::Error } else { Severity::Warning };
            let (row, col) = (c[3].parse::<u32>().unwrap_or(1).saturating_sub(1), c[4].parse::<u32>().unwrap_or(1).saturating_sub(1));
            out.push(problem(file_path(&c[2]), row, col, severity, c[5].trim().to_owned()));
        } else if let Some(c) = aapt.captures(line) {
            let severity = if &c[3] == "error" { Severity::Error } else { Severity::Warning };
            let row = c[2].parse::<u32>().unwrap_or(1).saturating_sub(1);
            out.push(problem(file_path(&c[1]), row, 0, severity, c[4].trim().to_owned()));
        } else if let Some(c) = java.captures(line) {
            let severity = if &c[3] == "error" { Severity::Error } else { Severity::Warning };
            let row = c[2].parse::<u32>().unwrap_or(1).saturating_sub(1);
            let mut message = c[4].trim().to_owned();
            // The source line, then the caret under the column.
            let caret = lines.get(i + 2).filter(|l| l.trim() == "^");
            let col = caret.map_or(0, |l| l.chars().take_while(|ch| *ch != '^').count() as u32);
            let mut j = i + if caret.is_some() { 3 } else { 1 };
            while let Some(detail) = lines.get(j).filter(|l| l.starts_with("  ") && !java.is_match(l)) {
                message.push('\n');
                message.push_str(detail.trim());
                j += 1;
            }
            out.push(problem(file_path(&c[1]), row, col, severity, message));
            i = j;
            continue;
        }
        i += 1;
    }
    out.dedup();
    out
}

fn problem(file: PathBuf, line: u32, col: u32, severity: Severity, message: String) -> FileProblem {
    FileProblem { file, problem: Problem { start: Pos::new(line, col), end: Pos::new(line, col + 1), severity, message, origin: Origin::Compiler, fix: None } }
}

/// A path from a `file://` URI or plain: `/C:/x` is `C:/x` on Windows.
fn file_path(raw: &str) -> PathBuf {
    let raw = raw.replace("%20", " ");
    let bytes = raw.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':' {
        return PathBuf::from(&raw[1..]);
    }
    PathBuf::from(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_module_from_build_files() {
        let dir = std::env::temp_dir().join(format!("junction-module-files-{}", std::process::id()));
        let test = dir.join("feature/login/src/test/java/a");
        std::fs::create_dir_all(&test).unwrap();
        std::fs::write(dir.join("settings.gradle.kts"), "include(\":feature:login\")").unwrap();
        std::fs::write(dir.join("feature/login/build.gradle.kts"), "plugins { id(\"com.android.library\") }").unwrap();
        let (root, module) = module_from_files(&test.join("LoginTest.kt")).unwrap();
        assert_eq!((root, module.path.as_str(), module.kind), (dir.clone(), ":feature:login", crate::domain::run::ModuleType::AndroidLibrary));
        // A single-project build: the root module.
        std::fs::remove_file(dir.join("feature/login/build.gradle.kts")).unwrap();
        assert_eq!(module_from_files(&test.join("LoginTest.kt")).unwrap().1.path, ":");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_kotlin_and_javac_messages() {
        let output = "\
> Task :app:compileDebugKotlin FAILED
e: file:///home/j/app/src/main/java/a/Main.kt:12:5 Unresolved reference 'foo'.
w: file:///home/j/app/src/main/java/a/Main.kt:3:1 Parameter 'x' is never used
e: /home/j/app/src/main/java/a/Old.kt: (7, 9): Type mismatch: inferred type is String but Int was expected
/home/j/app/src/main/java/a/B.java:20: error: cannot find symbol
        bar();
        ^
  symbol:   method bar()
  location: class B
e: file:///C:/Users/j/app/A.kt:1:2 x
ERROR: /home/j/app/src/main/res/layout/main.xml:10: AAPT: error: attribute android:foo not found.

FAILURE: Build failed with an exception.
";
        let p = parse_output(output);
        assert_eq!(p.len(), 6, "{p:?}");
        assert_eq!(p[0].file, PathBuf::from("/home/j/app/src/main/java/a/Main.kt"));
        assert_eq!((p[0].problem.start.line, p[0].problem.start.col), (11, 4));
        assert_eq!(p[0].problem.message, "Unresolved reference 'foo'.");
        assert_eq!(p[1].problem.severity, Severity::Warning);
        assert_eq!((p[2].problem.start.line, p[2].problem.start.col), (6, 8));
        assert_eq!((p[3].problem.start.line, p[3].problem.start.col), (19, 8));
        assert_eq!(p[3].problem.message, "cannot find symbol\nsymbol:   method bar()\nlocation: class B");
        assert_eq!(p[4].file, PathBuf::from("C:/Users/j/app/A.kt"));
        assert_eq!((p[5].problem.start.line, p[5].problem.message.as_str()), (9, "attribute android:foo not found."));
    }

    #[test]
    fn one_gradle_run_per_build_at_a_time() {
        let root = std::env::temp_dir().join(format!("junction-turn-{}", std::process::id()));
        let first = BuildTurn::wait(&root, &mut |_| {}, &|| false).unwrap();
        // Another build doesn't wait.
        drop(BuildTurn::wait(&root.join("other"), &mut |_| panic!("waited"), &|| false).unwrap());
        // The same build waits, says so once, and can be cancelled.
        let mut lines = Vec::new();
        let start = std::time::Instant::now();
        let cancelled = || start.elapsed() > std::time::Duration::from_millis(300);
        assert!(BuildTurn::wait(&root, &mut |l| lines.push(l.to_owned()), &cancelled).is_none());
        assert_eq!(lines.len(), 1);
        // It goes once the running one ends.
        let r = root.clone();
        let waiter = std::thread::spawn(move || BuildTurn::wait(&r, &mut |_| {}, &|| false).is_some());
        std::thread::sleep(std::time::Duration::from_millis(150));
        drop(first);
        assert!(waiter.join().unwrap());
    }

    #[test]
    fn finds_the_module() {
        let dir = std::env::temp_dir().join(format!("junction-gradle-{}", std::process::id()));
        let src = dir.join("feature/home/src/main/java/a");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("settings.gradle.kts"), "include(\":feature:home\")").unwrap();
        std::fs::write(dir.join("feature/home/build.gradle.kts"), "plugins { id(\"com.android.library\") }").unwrap();
        let file = src.join("Home.kt");
        std::fs::write(&file, "").unwrap();
        let m = GradleBuild.module_of(&file).unwrap();
        assert_eq!(m.path, ":feature:home");
        assert_eq!(m.kind, ModuleKind::Android);
        assert_eq!(m.build_root, dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
