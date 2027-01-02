//! Run 'app', as Android Studio runs an Android App configuration: assemble
//! the module's selected variant, install its APKs on the device, stop the
//! running app, start its launcher activity and report its process. The
//! Run console gets Android Studio's lines; the build goes to the Build
//! window.

use std::time::{Duration, Instant};

use crate::domain::run::{activity_component, device_properties, DeviceSpec, split_command_line, ApkOutput, BeforeLaunch, duration_label, start_command, BuildResult, DeviceBridge, LaunchTarget, Printed, RunConfiguration, TaskRunner};

/// A line of the Run console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsoleLine {
    Info(String),
    Command(String),
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// The app runs: its process, when found.
    Running { application_id: String, pid: Option<u32> },
    BuildFailed,
    Cancelled,
    Failed,
}

/// Make Project / Make Module: the tasks assembling every given module's
/// selected variant.
pub fn make(runner: &dyn TaskRunner, build_root: &std::path::Path, tasks: &[String], line: &mut dyn FnMut(&str), cancelled: &dyn Fn() -> bool) -> BuildResult {
    // The Build window prints stdout and stderr the same.
    runner.run_tasks(build_root, tasks, &[], &mut |l, _| line(l), cancelled)
}

/// Generate Signed Bundle / APK: the module's release package, signed with
/// the request's key.
pub fn build_signed(runner: &dyn TaskRunner, build_root: &std::path::Path, task: &str, request: &crate::domain::signing::SigningRequest, line: &mut dyn FnMut(&str), cancelled: &dyn Fn() -> bool) -> BuildResult {
    runner.run_tasks(build_root, &[task.to_owned()], &crate::domain::signing::properties(request), &mut |l, _| line(l), cancelled)
}

#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub serial: &'a str,
    /// "Google Pixel 9a".
    pub name: &'a str,
    /// Debug 'app': the app waits for the debugger.
    pub debug: bool,
    /// Its API level and ABIs, for the build.
    pub device: &'a DeviceSpec,
}

/// Builds and launches. `build_line` gets Gradle's output, `console` the
/// Run console's lines.
pub fn run(
    runner: &dyn TaskRunner,
    device: &dyn DeviceBridge,
    config: &RunConfiguration,
    variant: &str,
    target: Target,
    build_line: &mut dyn FnMut(&str),
    console: &mut dyn FnMut(ConsoleLine),
    cancelled: &dyn Fn() -> bool,
) -> (RunOutcome, BuildResult) {
    let (mut outcomes, build) = run_on(runner, device, config, variant, &[target], build_line, &mut |_, line| console(line), cancelled);
    (outcomes.remove(0), build)
}

/// Run on Multiple Devices: builds once, then installs and starts on each
/// target in turn. `console` gets each line with its target's index; the
/// outcomes are the targets'.
pub fn run_on(
    runner: &dyn TaskRunner,
    device: &dyn DeviceBridge,
    config: &RunConfiguration,
    variant: &str,
    targets: &[Target],
    build_line: &mut dyn FnMut(&str),
    console: &mut dyn FnMut(usize, ConsoleLine),
    cancelled: &dyn Fn() -> bool,
) -> (Vec<RunOutcome>, BuildResult) {
    let all = |outcome: RunOutcome| vec![outcome; targets.len().max(1)];
    let properties = device_properties(&targets.iter().map(|t| t.device).collect::<Vec<_>>());
    // The Build window prints both the same.
    let build = before_launch(runner, config, variant, &properties, &mut |l, _| build_line(l), cancelled);
    if build.cancelled || cancelled() {
        return (all(RunOutcome::Cancelled), build);
    }
    if !build.succeeded {
        return (all(RunOutcome::BuildFailed), build);
    }
    let Some(output) = runner.apk_output(&config.module, variant) else {
        console(0, ConsoleLine::Error(format!("Error running '{}': The APK file for the {variant} variant was not found. Was it built?", config.name)));
        return (all(RunOutcome::Failed), build);
    };
    let outcomes = targets
        .iter()
        .enumerate()
        .map(|(i, target)| if cancelled() { RunOutcome::Cancelled } else { deploy(device, config, &output, *target, &mut |line| console(i, line), cancelled) })
        .collect();
    (outcomes, build)
}

/// The configuration's Before launch tasks, in order; the first failure
/// stops them. `properties` go to its Make (the target devices').
fn before_launch(runner: &dyn TaskRunner, config: &RunConfiguration, variant: &str, properties: &[(String, String)], build_line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult {
    let mut build = BuildResult { succeeded: true, ..Default::default() };
    for task in &config.options.before_launch {
        let step = match task {
            BeforeLaunch::Make => runner.run_tasks(&config.build_root, &[config.module.assemble_task(variant)], properties, build_line, cancelled),
            BeforeLaunch::Gradle(tasks) => {
                let tasks = split_command_line(tasks);
                if tasks.is_empty() {
                    continue;
                }
                runner.run_tasks(&config.build_root, &tasks, &[], build_line, cancelled)
            }
            BeforeLaunch::External(command) => {
                build_line(&format!("> Run External tool: {}", command.trim()), false);
                runner.run_program(&config.build_root, &split_command_line(command), build_line, cancelled)
            }
        };
        build.problems.extend(step.problems);
        build.succeeded = step.succeeded;
        build.cancelled = step.cancelled;
        build.failure = step.failure;
        if build.cancelled || cancelled() || !build.succeeded {
            break;
        }
    }
    build
}

/// Runs a Gradle configuration: its Before launch tasks, then the tasks
/// and arguments of its Run line, all output to `line`.
pub fn run_gradle(runner: &dyn TaskRunner, config: &RunConfiguration, variant: &str, line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult {
    let build = before_launch(runner, config, variant, &[], line, cancelled);
    if !build.succeeded || build.cancelled || cancelled() {
        return build;
    }
    let tasks = split_command_line(config.gradle.as_deref().unwrap_or_default());
    let mut result = runner.run_tasks(&config.build_root, &tasks, &[], line, cancelled);
    let mut problems = build.problems;
    problems.append(&mut result.problems);
    result.problems = problems;
    result
}

/// Runs an Application configuration: its Before launch tasks, then the
/// task `init_script` adds to the module to start the main class.
pub fn run_application(runner: &dyn TaskRunner, config: &RunConfiguration, variant: &str, init_script: &str, line: &mut Printed, cancelled: &dyn Fn() -> bool) -> BuildResult {
    let Some(target) = &config.application else { return BuildResult::default() };
    let build = before_launch(runner, config, variant, &[], line, cancelled);
    if !build.succeeded || build.cancelled || cancelled() {
        return build;
    }
    let tasks = ["--init-script".to_owned(), init_script.to_owned(), target.task_path(&config.module.path)];
    let mut result = runner.run_tasks(&config.build_root, &tasks, &[], line, cancelled);
    let mut problems = build.problems;
    problems.append(&mut result.problems);
    result.problems = problems;
    result
}

/// Installs and starts the built app on one device.
fn deploy(device: &dyn DeviceBridge, config: &RunConfiguration, output: &ApkOutput, target: Target, console: &mut dyn FnMut(ConsoleLine), cancelled: &dyn Fn() -> bool) -> RunOutcome {
    // Deploy: "Nothing" leaves what's installed.
    if config.options.deploy {
        match device.install(target.serial, &output.apks) {
            Ok(took) => console(ConsoleLine::Info(format!("Install successfully finished in {}.", duration_label(took)))),
            Err(reason) => {
                console(ConsoleLine::Error("Installation did not succeed.".into()));
                console(ConsoleLine::Error(format!("The application could not be installed: {reason}")));
                return RunOutcome::Failed;
            }
        }
    }
    if cancelled() {
        return RunOutcome::Cancelled;
    }
    // Before the app starts, so its log is all there is.
    if config.options.clear_logcat {
        device.clear_logcat(target.serial);
    }
    let component = match &config.options.launch {
        // Launch: "Nothing".
        LaunchTarget::Nothing => return RunOutcome::Running { application_id: output.application_id.clone(), pid: None },
        LaunchTarget::Activity(name) => activity_component(&output.application_id, name),
        LaunchTarget::DefaultActivity => match device.launcher_activity(target.serial, &output.application_id) {
            Some(component) => component,
            None => {
                console(ConsoleLine::Error("Could not identify launch activity: Default Activity not found".into()));
                console(ConsoleLine::Error("Error while Launching activity".into()));
                return RunOutcome::Failed;
            }
        },
    };
    device.force_stop(target.serial, &output.application_id);
    console(ConsoleLine::Command(format!("$ adb shell {}", start_command(&component, target.debug, &config.options.flags))));
    if let Err(reason) = device.start(target.serial, &component, target.debug, &config.options.flags) {
        console(ConsoleLine::Error(reason));
        console(ConsoleLine::Error("Error while Launching activity".into()));
        return RunOutcome::Failed;
    }
    // The process shows up once the activity starts.
    let mut pid = None;
    let deadline = Instant::now() + Duration::from_secs(10);
    while pid.is_none() && Instant::now() < deadline && !cancelled() {
        pid = device.pid(target.serial, &output.application_id);
        if pid.is_none() {
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    match pid {
        Some(_) if target.debug => console(ConsoleLine::Info(format!("Waiting for application to come online: {}", output.application_id))),
        Some(pid) => console(ConsoleLine::Info(format!("Connected to process {pid} on device '{}'.", target.name))),
        None => console(ConsoleLine::Info(format!("The process of {} didn't start on '{}'.", output.application_id, target.name))),
    }
    RunOutcome::Running { application_id: output.application_id.clone(), pid }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::run::{ApkOutput, ModuleInfo, ModuleType};
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    struct Gradle {
        ok: bool,
        tasks: RefCell<Vec<String>>,
    }
    impl TaskRunner for Gradle {
        fn run_tasks(&self, _: &Path, tasks: &[String], properties: &[(String, String)], line: &mut Printed, _: &dyn Fn() -> bool) -> BuildResult {
            self.tasks.borrow_mut().extend(tasks.iter().cloned());
            self.tasks.borrow_mut().extend(properties.iter().map(|(k, v)| format!("-P{k}={v}")));
            line("BUILD SUCCESSFUL in 1s", false);
            BuildResult { succeeded: self.ok, ..Default::default() }
        }
        fn run_program(&self, _: &Path, command: &[String], _: &mut Printed, _: &dyn Fn() -> bool) -> BuildResult {
            self.tasks.borrow_mut().push(format!("$ {}", command.join(" ")));
            BuildResult { succeeded: command.first().is_some_and(|p| p != "false"), ..Default::default() }
        }
        fn apk_output(&self, _: &ModuleInfo, _: &str) -> Option<ApkOutput> {
            Some(ApkOutput { application_id: "com.example".into(), apks: vec![PathBuf::from("/p/app.apk")] })
        }
    }

    struct Phone(RefCell<Vec<String>>);
    impl DeviceBridge for Phone {
        fn install(&self, _: &str, apks: &[PathBuf]) -> Result<Duration, String> {
            self.0.borrow_mut().push(format!("install {}", apks.len()));
            Ok(Duration::from_millis(1500))
        }
        fn force_stop(&self, _: &str, id: &str) {
            self.0.borrow_mut().push(format!("stop {id}"));
        }
        fn launcher_activity(&self, _: &str, id: &str) -> Option<String> {
            Some(format!("{id}/.MainActivity"))
        }
        fn start(&self, _: &str, component: &str, debug: bool, flags: &str) -> Result<(), String> {
            self.0.borrow_mut().push(format!("start {component}{}{}", if debug { " -D" } else { "" }, if flags.is_empty() { String::new() } else { format!(" {flags}") }));
            Ok(())
        }
        fn pid(&self, _: &str, _: &str) -> Option<u32> {
            Some(4242)
        }
        fn clear_logcat(&self, _: &str) {
            self.0.borrow_mut().push("logcat -c".into());
        }
    }

    fn config() -> RunConfiguration {
        let module = ModuleInfo { path: ":app".into(), dir: "/p/app".into(), kind: ModuleType::Application, variants: vec!["debug".into()] };
        RunConfiguration { name: "app".into(), build_root: "/p".into(), module, options: Default::default(), gradle: None, junit: None, application: None, temporary: false }
    }

    #[test]
    fn builds_installs_and_starts() {
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        let mut lines = Vec::new();
        let (outcome, _) = run(&gradle, &phone, &config(), "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |l| lines.push(l), &|| false);
        assert_eq!(outcome, RunOutcome::Running { application_id: "com.example".into(), pid: Some(4242) });
        assert_eq!(gradle.tasks.borrow().as_slice(), [":app:assembleDebug"]);
        assert_eq!(phone.0.borrow().as_slice(), ["install 1", "stop com.example", "start com.example/.MainActivity"]);
        assert_eq!(lines[0], ConsoleLine::Info("Install successfully finished in 1 s 500 ms.".into()));
        assert!(matches!(&lines[1], ConsoleLine::Command(c) if c.contains("am start -n \"com.example/.MainActivity\"")));
        assert_eq!(lines[2], ConsoleLine::Info("Connected to process 4242 on device 'Pixel'.".into()));
    }

    #[test]
    fn a_failed_build_installs_nothing() {
        let (gradle, phone) = (Gradle { ok: false, tasks: RefCell::default() }, Phone(RefCell::default()));
        let (outcome, _) = run(&gradle, &phone, &config(), "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |_| {}, &|| false);
        assert_eq!(outcome, RunOutcome::BuildFailed);
        assert!(phone.0.borrow().is_empty());
    }

    #[test]
    fn clears_the_log_before_launch() {
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        let mut config = config();
        config.options.clear_logcat = true;
        run(&gradle, &phone, &config, "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |_| {}, &|| false);
        assert_eq!(phone.0.borrow().as_slice(), ["install 1", "logcat -c", "stop com.example", "start com.example/.MainActivity"]);
    }

    #[test]
    fn debug_waits_for_the_debugger() {
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        let mut lines = Vec::new();
        let (outcome, _) = run(&gradle, &phone, &config(), "debug", Target { serial: "s", name: "Pixel", debug: true, device: &DeviceSpec::default() }, &mut |_| {}, &mut |l| lines.push(l), &|| false);
        assert_eq!(outcome, RunOutcome::Running { application_id: "com.example".into(), pid: Some(4242) });
        assert_eq!(phone.0.borrow().last().map(String::as_str), Some("start com.example/.MainActivity -D"));
        assert!(matches!(&lines[1], ConsoleLine::Command(c) if c.ends_with("LAUNCHER -D")));
        assert_eq!(lines[2], ConsoleLine::Info("Waiting for application to come online: com.example".into()));
    }

    #[test]
    fn follows_the_launch_options() {
        use crate::domain::run::{LaunchOptions, LaunchTarget};
        // A specified activity with launch flags.
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        let mut config = config();
        config.options = LaunchOptions { deploy: true, launch: LaunchTarget::Activity(".SettingsActivity".into()), flags: "--ez demo true".into(), ..Default::default() };
        let mut lines = Vec::new();
        run(&gradle, &phone, &config, "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |l| lines.push(l), &|| false);
        assert_eq!(phone.0.borrow().as_slice(), ["install 1", "stop com.example", "start com.example/.SettingsActivity --ez demo true"]);
        assert!(matches!(&lines[1], ConsoleLine::Command(c) if c.ends_with("LAUNCHER --ez demo true")));
        // Deploy and Launch "Nothing": built only.
        let phone = Phone(RefCell::default());
        config.options = LaunchOptions { deploy: false, launch: LaunchTarget::Nothing, flags: String::new(), ..Default::default() };
        let (outcome, _) = run(&gradle, &phone, &config, "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |_| {}, &|| false);
        assert_eq!(outcome, RunOutcome::Running { application_id: "com.example".into(), pid: None });
        assert!(phone.0.borrow().is_empty());
    }

    #[test]
    fn runs_the_before_launch_tasks_in_order() {
        use crate::domain::run::BeforeLaunch;
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        let mut config = config();
        config.options.before_launch = vec![BeforeLaunch::Gradle("clean :app:lint".into()), BeforeLaunch::External("gen \"a b\"".into()), BeforeLaunch::Make];
        let (outcome, _) = run(&gradle, &phone, &config, "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |_| {}, &|| false);
        assert!(matches!(outcome, RunOutcome::Running { .. }));
        assert_eq!(gradle.tasks.borrow().as_slice(), ["clean", ":app:lint", "$ gen a b", ":app:assembleDebug"]);
        // A failing tool stops the run; no Make, nothing installed.
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        config.options.before_launch = vec![BeforeLaunch::External("false".into()), BeforeLaunch::Make];
        let (outcome, _) = run(&gradle, &phone, &config, "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |_| {}, &|| false);
        assert_eq!(outcome, RunOutcome::BuildFailed);
        assert_eq!(gradle.tasks.borrow().as_slice(), ["$ false"]);
        assert!(phone.0.borrow().is_empty());
        // Without Make the APK already there is deployed.
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        config.options.before_launch.clear();
        run(&gradle, &phone, &config, "debug", Target { serial: "s", name: "Pixel", debug: false, device: &DeviceSpec::default() }, &mut |_| {}, &mut |_| {}, &|| false);
        assert!(gradle.tasks.borrow().is_empty());
        assert_eq!(phone.0.borrow()[0], "install 1");
    }

    #[test]
    fn builds_once_for_several_devices() {
        let (gradle, phone) = (Gradle { ok: true, tasks: RefCell::default() }, Phone(RefCell::default()));
        let targets = [Target { serial: "a", name: "Pixel", debug: false, device: &DeviceSpec::default() }, Target { serial: "b", name: "Tablet", debug: false, device: &DeviceSpec::default() }];
        let mut lines = Vec::new();
        let (outcomes, _) = run_on(&gradle, &phone, &config(), "debug", &targets, &mut |_| {}, &mut |i, l| lines.push((i, l)), &|| false);
        assert_eq!(outcomes.len(), 2);
        assert_eq!(gradle.tasks.borrow().as_slice(), [":app:assembleDebug"]);
        assert_eq!(phone.0.borrow().iter().filter(|c| c.starts_with("install")).count(), 2);
        assert_eq!(lines.last(), Some(&(1, ConsoleLine::Info("Connected to process 4242 on device 'Tablet'.".into()))));
    }

    #[test]
    fn builds_for_the_target_device() {
        let pixel = DeviceSpec { api: Some(34), codename: None, abis: vec!["arm64-v8a".into(), "armeabi-v7a".into()] };
        let gradle = Gradle { ok: true, tasks: RefCell::default() };
        run(&gradle, &Phone(RefCell::default()), &config(), "debug", Target { serial: "s", name: "Pixel", debug: false, device: &pixel }, &mut |_| {}, &mut |_| {}, &|| false);
        assert_eq!(gradle.tasks.borrow().as_slice(), [":app:assembleDebug", "-Pandroid.injected.build.api=34", "-Pandroid.injected.build.abi=arm64-v8a,armeabi-v7a"]);
        // Several devices: the API level they share, no ABIs.
        let tablet = DeviceSpec { api: Some(34), codename: None, abis: vec!["x86_64".into()] };
        let gradle = Gradle { ok: true, tasks: RefCell::default() };
        let targets = [Target { serial: "a", name: "Pixel", debug: false, device: &pixel }, Target { serial: "b", name: "Tablet", debug: false, device: &tablet }];
        run_on(&gradle, &Phone(RefCell::default()), &config(), "debug", &targets, &mut |_| {}, &mut |_, _| {}, &|| false);
        assert_eq!(gradle.tasks.borrow().as_slice(), [":app:assembleDebug", "-Pandroid.injected.build.api=34"]);
    }

    #[test]
    fn runs_a_gradle_configuration() {
        let gradle = Gradle { ok: true, tasks: RefCell::default() };
        let mut config = config();
        config.gradle = Some("clean :app:lint --info".into());
        config.options.before_launch = vec![crate::domain::run::BeforeLaunch::External("gen".into())];
        let result = run_gradle(&gradle, &config, "debug", &mut |_, _| {}, &|| false);
        assert!(result.succeeded);
        assert_eq!(gradle.tasks.borrow().as_slice(), ["$ gen", "clean", ":app:lint", "--info"]);
    }
}
