//! Tests, as Android Studio runs them: a test class or method from the
//! editor's gutter (or Ctrl+Shift+F10 at the caret) becomes a Gradle test
//! run on its module; the results tree fills in as tests start and finish,
//! and the Run window shows it. Rerun and Rerun Failed Tests repeat the
//! last run. Remembers each test's last outcome for the gutter icons.
//! Each finished run is saved to the Test History, which opens it again
//! (as does Import Tests from File).
//! Composition root of the run-tests use case over Gradle.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Global, SharedString, Task};

use crate::domain::coverage::CoverageReport;
use crate::domain::run::{BuildResult, ModuleInfo};
use crate::domain::test_history::SavedRun;
use crate::domain::testing::{self, Outcome, TestEvent, TestMark, TestRequest, TestResults};
use crate::infra::gradle_tests::GradleTests;
use crate::infra::test_history_store::{self, TestHistoryStore};
use crate::ui::sync_service::{self, SyncService};
use crate::usecase::run_tests;

pub enum TestServiceEvent {
    /// A test run started: the Run window shows its tab.
    Show,
    /// "Error running 'ExampleUnitTest'": a balloon.
    Error { title: String, message: String },
    /// A test run from the gutter or the Project window made (or reused)
    /// its temporary run configuration: the toolbar selects it.
    Temporary(String),
    /// Run with Coverage finished with a report (the Coverage window shows
    /// it), or Hide Coverage dropped it.
    Coverage,
}

const TEMPORARY_LIMIT: usize = 5;

/// What a test run is of, kept for Rerun.
#[derive(Clone)]
struct Launch {
    build_root: PathBuf,
    module: ModuleInfo,
    request: TestRequest,
    /// The file the run came from and its tests, to go to a test's source.
    source: Option<(PathBuf, Vec<TestMark>)>,
}

/// The Run window's test tab: the last run.
pub struct TestRun {
    /// The run configuration's name: "ExampleUnitTest.addition_isCorrect".
    pub name: String,
    pub results: TestResults,
    /// Gradle's other output, for the root's console.
    pub lines: Vec<SharedString>,
    /// All of it as it arrived, the tests' own and their failures too: what
    /// a debugger's console shows, each with whether it is printed in red.
    pub log: Vec<(SharedString, bool)>,
    pub running: bool,
    pub started: Instant,
    pub took: Option<Duration>,
    /// The build itself failed (a compile error): no tests ran.
    pub build_failed: bool,
    pub cancelled: bool,
}

enum Message {
    Event(TestEvent),
    Line(String),
}

/// The console lines of `event`: a test's output, a failure's stack; red for
/// what came on stderr and for the failure.
fn logged(event: &TestEvent) -> Vec<(SharedString, bool)> {
    match event {
        TestEvent::Output { line, .. } => vec![(line.text.clone().into(), line.stderr)],
        TestEvent::Finished { failure: Some(failure), .. } => failure.lines().map(|l| (l.to_owned().into(), true)).collect(),
        _ => Vec::new(),
    }
}

#[derive(Default)]
pub struct TestService {
    pub run: Option<TestRun>,
    last: Option<Launch>,
    /// Debugging instrumented tests: the device the next run is on.
    debug_device: Option<String>,
    /// Each test's (and class's) last outcome, for the gutter.
    history: HashMap<(String, Option<String>), Outcome>,
    /// Temporary run configurations, as IntelliJ makes one for each test
    /// run from the gutter or the Project window: newest last, at most
    /// five (its default "Temporary configurations limit").
    temporary: Vec<Launch>,
    /// The last Run with Coverage's report, until Hide Coverage: the
    /// Coverage window's table and the editors' gutter stripes.
    pub coverage: Option<Arc<CoverageReport>>,
    /// The covered module's folder, where its classes' sources are.
    pub coverage_root: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
    receiver: Option<std::sync::mpsc::Receiver<Message>>,
    _task: Option<Task<()>>,
}

impl EventEmitter<TestServiceEvent> for TestService {}

struct GlobalTests(Entity<TestService>);
impl Global for GlobalTests {}

impl TestService {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(g) = cx.try_global::<GlobalTests>() {
            return g.0.clone();
        }
        let service = cx.new(|_| Self::default());
        cx.set_global(GlobalTests(service.clone()));
        service
    }

    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalTests>().map(|g| g.0.clone())
    }

    pub fn is_running(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.running)
    }

    /// Rerun: there's a run to repeat (an opened history run's
    /// configuration may be gone).
    pub fn can_rerun(&self) -> bool {
        self.last.is_some() && !self.is_running()
    }

    /// Where this project's Test History is: the last run's build, else
    /// the first synced one.
    fn history_store(&self, cx: &App) -> Option<TestHistoryStore> {
        let root = self.last.as_ref().map(|l| l.build_root.clone()).or_else(|| SyncService::try_global(cx).and_then(|s| s.read(cx).builds().first().map(|(root, _)| root.clone())))?;
        TestHistoryStore::for_project(&root)
    }

    /// The Test History popup's runs, newest first: each file and its text.
    pub fn history_entries(&self, cx: &App) -> Vec<(PathBuf, String)> {
        self.history_store(cx).map(|s| s.list()).unwrap_or_default()
    }

    /// Opens a history file, or one picked with Import Tests from File, in
    /// the test tab; its configuration (when still there) is what Rerun
    /// runs.
    pub fn open_saved(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.is_running() {
            return;
        }
        let loaded = cx.background_spawn(async move { test_history_store::import(&path) });
        cx.spawn(async move |this, cx| {
            let loaded = loaded.await;
            this.update(cx, |this, cx| match loaded {
                Ok(saved) => this.show_saved(saved, cx),
                Err(message) => cx.emit(TestServiceEvent::Error { title: "Import Failed".into(), message }),
            })
            .ok();
        })
        .detach();
    }

    fn show_saved(&mut self, saved: SavedRun, cx: &mut Context<Self>) {
        if self.is_running() {
            return;
        }
        self.last = self.temporary.iter().find(|l| l.request.name == saved.name).cloned();
        self.run = Some(TestRun {
            name: saved.name,
            results: saved.results,
            lines: saved.lines.into_iter().map(SharedString::from).collect(),
            log: Vec::new(),
            running: false,
            started: Instant::now(),
            took: saved.duration_ms.map(Duration::from_millis),
            build_failed: false,
            cancelled: false,
        });
        cx.emit(TestServiceEvent::Show);
        cx.notify();
    }

    /// The last outcome of a test class or method, as the gutter shows it.
    pub fn outcome_of(&self, class: &str, method: Option<&str>) -> Option<Outcome> {
        if let Some(outcome) = self.run.as_ref().and_then(|r| r.results.outcome_of(class, method)) {
            return Some(outcome);
        }
        self.history.get(&(class.to_owned(), method.map(str::to_owned))).copied()
    }

    /// Where a test's source is: its file and 0-based line, when the run
    /// came from that file.
    pub fn source_of(&self, class: &str, method: Option<&str>) -> Option<(PathBuf, u32)> {
        let (path, marks) = self.last.as_ref()?.source.as_ref()?;
        let mark = marks
            .iter()
            .find(|m| m.class == class && method.is_some() && m.method.as_deref() == method)
            .or_else(|| marks.iter().find(|m| m.class == class && m.method.is_none()))?;
        Some((path.clone(), mark.line))
    }

    /// Runs one of a file's tests (a gutter icon, Ctrl+Shift+F10); with a
    /// port, its test JVM waits there for the debugger.
    pub fn run_mark(&mut self, path: PathBuf, marks: Vec<TestMark>, mark: &TestMark, debug_port: Option<u16>, cx: &mut Context<Self>) -> bool {
        self.launch_mark(path, marks, mark, |r| r.debug_port = debug_port, cx)
    }

    /// Run '…' with Coverage, from the gutter or the Project window.
    pub fn cover_mark(&mut self, path: PathBuf, marks: Vec<TestMark>, mark: &TestMark, cx: &mut Context<Self>) -> bool {
        self.launch_mark(path, marks, mark, |r| r.coverage = true, cx)
    }

    fn launch_mark(&mut self, path: PathBuf, marks: Vec<TestMark>, mark: &TestMark, set: impl FnOnce(&mut TestRequest), cx: &mut Context<Self>) -> bool {
        let name = mark.name();
        let Some(kind) = testing::test_kind(&path.to_string_lossy()) else {
            cx.emit(TestServiceEvent::Error { title: format!("Error running '{name}'"), message: "The file is not in a test source set.".into() });
            return false;
        };
        let mut request = TestRequest::of(kind, mark);
        set(&mut request);
        self.launch_request(path, marks, request, cx)
    }

    fn launch_request(&mut self, path: PathBuf, marks: Vec<TestMark>, request: TestRequest, cx: &mut Context<Self>) -> bool {
        let name = request.name.clone();
        let builds = SyncService::try_global(cx).map(|s| s.read(cx).builds().to_vec()).unwrap_or_default();
        // Before the first sync, the build files say where the module is.
        let found = testing::module_of(&path, &builds).map(|(b, m)| (b.to_path_buf(), m.clone())).or_else(|| crate::infra::gradle::module_from_files(&path));
        let Some((build_root, module)) = found else {
            cx.emit(TestServiceEvent::Error { title: format!("Error running '{name}'"), message: "The file is not in a Gradle module.".into() });
            return false;
        };
        let launch = Launch { build_root, module, request, source: Some((path, marks)) };
        self.remember(&launch, cx);
        self.start(launch, cx);
        true
    }

    /// What Run on a Project window folder runs there (`Tests in
    /// 'com.example'`), with the build and module; none outside tests.
    pub fn folder_tests(dir: &std::path::Path, cx: &App) -> Option<(PathBuf, crate::domain::run::ModuleInfo, TestRequest)> {
        let builds = SyncService::try_global(cx).map(|s| s.read(cx).builds().to_vec()).unwrap_or_default();
        let (build_root, module) = testing::module_of(dir, &builds).map(|(b, m)| (b.to_path_buf(), m.clone())).or_else(|| crate::infra::gradle::module_from_files(&dir.join("x")))?;
        let rel = dir.strip_prefix(&module.dir).ok()?.to_string_lossy().into_owned();
        let request = testing::folder_request(&rel, &module)?;
        // `src` and the module's folder offer it only with unit tests there.
        if rel.is_empty() || rel == "src" {
            let sets = std::fs::read_dir(module.dir.join("src")).ok()?;
            if !sets.flatten().any(|e| testing::test_kind(&format!("src/{}/", e.file_name().to_string_lossy())) == Some(testing::TestKind::Unit)) {
                return None;
            }
        }
        Some((build_root, module, request))
    }

    /// Runs a saved JUnit configuration's tests; it stays out of the
    /// temporary ones.
    pub fn run_configured(&mut self, build_root: PathBuf, module: crate::domain::run::ModuleInfo, request: TestRequest, cx: &mut Context<Self>) {
        self.start(Launch { build_root, module, request, source: None }, cx);
    }

    /// Runs a folder's tests (Project window › Run 'Tests in …').
    pub fn run_folder(&mut self, build_root: PathBuf, module: crate::domain::run::ModuleInfo, mut request: TestRequest, debug_port: Option<u16>, cx: &mut Context<Self>) {
        request.debug_port = debug_port;
        let launch = Launch { build_root, module, request, source: None };
        self.remember(&launch, cx);
        self.start(launch, cx);
    }

    /// Debugging instrumented tests: the next run's device.
    pub fn set_debug_device(&mut self, serial: String) {
        self.debug_device = Some(serial);
    }

    /// The last run's build root, module and variant.
    pub fn last_module(&self, cx: &App) -> Option<(PathBuf, crate::domain::run::ModuleInfo, String)> {
        let last = self.last.as_ref()?;
        Some((last.build_root.clone(), last.module.clone(), sync_service::variant_of(&last.build_root, &last.module, cx)))
    }

    /// The temporary configurations' names, oldest first.
    pub fn temporary_names(&self) -> Vec<String> {
        self.temporary.iter().map(|l| l.request.name.clone()).collect()
    }

    /// A temporary configuration's build, module and tests, for Save
    /// Configuration.
    pub fn temporary(&self, name: &str) -> Option<(PathBuf, crate::domain::run::ModuleInfo, TestRequest)> {
        self.temporary.iter().find(|l| l.request.name == name).map(|l| (l.build_root.clone(), l.module.clone(), l.request.clone()))
    }

    /// Drops a temporary configuration (it was saved).
    pub fn forget_temporary(&mut self, name: &str, cx: &mut Context<Self>) {
        self.temporary.retain(|l| l.request.name != name);
        cx.notify();
    }

    /// Runs a temporary configuration again (the toolbar's Run or Debug
    /// with it selected); whether it still exists.
    pub fn run_temporary(&mut self, name: &str, debug_port: Option<u16>, coverage: bool, cx: &mut Context<Self>) -> bool {
        let Some(mut launch) = self.temporary.iter().find(|l| l.request.name == name).cloned() else { return false };
        launch.request.debug_port = debug_port;
        launch.request.coverage = coverage;
        self.start(launch, cx);
        true
    }

    /// Rerun: the last run again.
    pub fn rerun(&mut self, cx: &mut Context<Self>) {
        if let Some(mut launch) = self.last.clone() {
            launch.request.debug_port = None;
            self.start(launch, cx);
        }
    }

    /// Rerun Failed Tests: the last run's failed tests.
    pub fn rerun_failed(&mut self, cx: &mut Context<Self>) {
        let (Some(mut launch), Some(run)) = (self.last.clone(), self.run.as_ref()) else { return };
        launch.request.debug_port = None;
        let failed = run.results.failed();
        if failed.is_empty() {
            return;
        }
        launch.request.filters = failed;
        self.start(launch, cx);
    }

    pub fn has_failed(&self) -> bool {
        self.last.is_some() && self.run.as_ref().is_some_and(|r| !r.running && r.results.counts().failed > 0)
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.cancel.store(true, Ordering::Relaxed);
        cx.notify();
    }

    // --- Internals ------------------------------------------------------

    fn remember(&mut self, launch: &Launch, cx: &mut Context<Self>) {
        let name = launch.request.name.clone();
        self.temporary.retain(|l| l.request.name != name);
        let mut kept = launch.clone();
        kept.request.debug_port = None;
        kept.request.coverage = false;
        self.temporary.push(kept);
        if self.temporary.len() > TEMPORARY_LIMIT {
            self.temporary.remove(0);
        }
        cx.emit(TestServiceEvent::Temporary(name));
    }

    fn start(&mut self, launch: Launch, cx: &mut Context<Self>) {
        crate::ui::file_editor::documents::save_all_documents(cx);
        if self.is_running() {
            self.stop(cx);
        }
        let variant = sync_service::variant_of(&launch.build_root, &launch.module, cx);
        let mut request = launch.request.clone();
        if request.kind == testing::TestKind::Instrumented && request.debug_port.is_some() {
            request.device = self.debug_device.take();
        }
        let plan = testing::plan(&launch.build_root, &launch.module, &variant, &request);
        self.cancel = Arc::new(AtomicBool::new(false));
        let first = format!("Executing tasks: [{}]", plan.args.iter().filter(|a| a.starts_with(':')).cloned().collect::<Vec<_>>().join(", "));
        self.run = Some(TestRun {
            name: launch.request.name.clone(),
            results: TestResults::default(),
            log: vec![(first.clone().into(), false)],
            lines: vec![first.into()],
            running: true,
            started: Instant::now(),
            took: None,
            build_failed: false,
            cancelled: false,
        });
        self.last = Some(launch.clone());
        cx.emit(TestServiceEvent::Show);
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel();
        self.receiver = Some(rx);
        // What the run sends goes into the tree ten times a second.
        self._task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let Ok(more) = this.update(cx, |this, cx| {
                    if this.drain() {
                        cx.notify();
                    }
                    this.receiver.is_some()
                }) else {
                    break;
                };
                if !more {
                    break;
                }
            }
        }));
        let cancel = self.cancel.clone();
        let root = launch.build_root.clone();
        let work = cx.background_spawn(async move {
            let events = tx.clone();
            run_tests::run(&GradleTests, &plan, &mut |e| drop(events.send(Message::Event(e.clone()))), &mut |l| drop(tx.send(Message::Line(l.to_owned()))), &|| cancel.load(Ordering::Relaxed))
        });
        cx.spawn(async move |this, cx| {
            let (results, build, coverage) = work.await;
            this.update(cx, |this, cx| this.finish(&root, results, build, coverage, cx)).ok();
        })
        .detach();
    }

    /// Applies what arrived; whether anything did.
    fn drain(&mut self) -> bool {
        let Some(rx) = &self.receiver else { return false };
        let mut any = false;
        loop {
            match rx.try_recv() {
                Ok(message) => {
                    any = true;
                    let Some(run) = self.run.as_mut() else { continue };
                    match message {
                        Message::Event(event) => {
                            run.log.extend(logged(&event));
                            run.results.apply(event);
                        }
                        Message::Line(line) => {
                            let line = SharedString::from(line);
                            run.log.push((line.clone(), false));
                            run.lines.push(line);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                    break;
                }
            }
        }
        any
    }

    /// Hide Coverage: the Coverage window empties, the stripes go.
    pub fn hide_coverage(&mut self, cx: &mut Context<Self>) {
        self.coverage = None;
        cx.emit(TestServiceEvent::Coverage);
        cx.notify();
    }

    fn finish(&mut self, root: &Path, results: TestResults, build: BuildResult, coverage: Option<CoverageReport>, cx: &mut Context<Self>) {
        self.drain();
        self.receiver = None;
        let covered = self.last.as_ref().is_some_and(|l| l.request.coverage);
        let store = self.history_store(cx);
        let Some(run) = self.run.as_mut() else { return };
        // The use case's tree has the XML reports merged in and the
        // stopped tests terminated.
        run.results = results;
        run.running = false;
        run.cancelled = build.cancelled;
        run.took = Some(run.started.elapsed());
        let counts = run.results.counts();
        run.build_failed = !build.succeeded && !build.cancelled && counts.failed == 0;
        for suite in &run.results.suites {
            self.history.insert((suite.class.clone(), None), suite.outcome());
            for test in &suite.tests {
                if let Some(outcome) = run.results.outcome_of(&suite.class, Some(test.method())) {
                    self.history.insert((suite.class.clone(), Some(test.method().to_owned())), outcome);
                }
            }
        }
        // Into the Test History, as IntelliJ saves each run with tests.
        if !run.results.suites.is_empty()
            && let Some(store) = store
        {
            let saved = SavedRun { name: run.name.clone(), results: run.results.clone(), lines: run.lines.iter().map(|l| l.to_string()).collect(), duration_ms: run.results.duration_ms().or(run.took.map(|t| t.as_millis() as u64)) };
            cx.background_spawn(async move {
                if let Err(e) = store.save(&saved) {
                    eprintln!("test history: {e}");
                }
            })
            .detach();
        }
        // The editors mark a failed build's errors, as after Make Project.
        if run.build_failed {
            let name = run.name.clone();
            crate::ui::compile_service::CompileService::global(cx).update(cx, |c, cx| c.set_build_problems(root, build.problems, cx));
            cx.emit(TestServiceEvent::Error { title: format!("Error running '{name}'"), message: "Gradle build failed. See the Run window.".into() });
        } else if covered && !build.cancelled {
            match coverage {
                Some(mut report) => {
                    report.name = run.name.clone();
                    self.coverage = Some(Arc::new(report));
                    self.coverage_root = self.last.as_ref().map(|l| l.module.dir.clone());
                    cx.emit(TestServiceEvent::Coverage);
                }
                None => {
                    let name = run.name.clone();
                    cx.emit(TestServiceEvent::Error { title: format!("Coverage of '{name}'"), message: "JaCoCo wrote no coverage report. See the Run window.".into() });
                }
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_output_and_failures() {
        let line = testing::OutputLine { text: "hello".into(), stderr: false };
        assert_eq!(logged(&TestEvent::Output { class: "A".into(), id: None, line }), [("hello".into(), false)]);
        let finished = TestEvent::Finished { class: "A".into(), name: "t".into(), id: "t".into(), outcome: Outcome::Failed, duration_ms: 1, failure: Some("java.lang.AssertionError\n\tat A.t(A.kt:3)".into()), comparison: None };
        assert_eq!(logged(&finished), [("java.lang.AssertionError".into(), true), ("\tat A.t(A.kt:3)".into(), true)]);
        assert!(logged(&TestEvent::Started { class: "A".into(), name: "t".into(), id: "t".into() }).is_empty());
    }
}
