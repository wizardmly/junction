//! Compile on save, app-wide: one compile per module at a time (a save
//! during one queues another), the compiler's problems by file for the
//! editors, and the status for the status bar. Composition root of the
//! compile-on-save use case over the Gradle adapter.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Global};

use crate::domain::build::Module;
use crate::domain::diagnostics::{Problem, ProblemStore};
use crate::infra::gradle::GradleBuild;
use crate::usecase::compile_on_save;

pub enum CompileEvent {
    /// The compiler's problems changed (any file).
    ProblemsChanged,
    /// A compile started or ended.
    Status,
    /// A compile failed without compiler messages (a broken build script, no
    /// JDK…): the end of Gradle's output says why.
    Failed { module: String, build_root: std::path::PathBuf, output: String },
}

#[derive(Default)]
pub struct CompileService {
    store: ProblemStore,
    /// Module directories compiling now, and those saved again meanwhile.
    running: HashSet<PathBuf>,
    again: HashSet<PathBuf>,
    /// The failure without a location last told of, by module directory:
    /// the same one again says nothing new.
    failed: HashMap<PathBuf, String>,
    /// What the language servers report, by file (open or not).
    server: Vec<(PathBuf, Vec<Problem>)>,
}

impl EventEmitter<CompileEvent> for CompileService {}

struct GlobalCompile(Entity<CompileService>);
impl Global for GlobalCompile {}

impl CompileService {
    /// The app's service, created on first use.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(g) = cx.try_global::<GlobalCompile>() {
            return g.0.clone();
        }
        let service = cx.new(|_| Self::default());
        cx.set_global(GlobalCompile(service.clone()));
        service
    }

    pub fn problems(&self, file: &Path) -> Vec<Problem> {
        self.store.problems(file)
    }

    /// The Problems window's Project Errors: every file the last builds and
    /// compiles reported, and those the language servers do.
    pub fn all_problems(&self) -> Vec<(PathBuf, Vec<Problem>)> {
        crate::domain::diagnostics::merge_files(self.store.all(), &self.server)
    }

    /// The language servers' problems, replacing what they said before.
    pub fn set_server_problems(&mut self, problems: Vec<(PathBuf, Vec<Problem>)>, cx: &mut Context<Self>) {
        self.server = problems;
        cx.emit(CompileEvent::ProblemsChanged);
    }

    /// A build's problems (Make, Run) replace what the last one said under
    /// its directory.
    pub fn set_build_problems(&mut self, dir: &Path, problems: Vec<crate::domain::diagnostics::FileProblem>, cx: &mut Context<Self>) {
        self.store.replace_under(dir, problems);
        cx.emit(CompileEvent::ProblemsChanged);
    }

    /// "Compiling :app…" while a compile runs.
    pub fn status(&self) -> Option<String> {
        (!self.running.is_empty()).then(|| "Compiling…".to_owned())
    }

    /// A file was saved: compile its module when it is a Kotlin or Java
    /// source of a Gradle module.
    pub fn file_saved(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        if !compile_on_save::compiles(&file) || !crate::settings::Settings::get(cx).compile_on_save {
            return;
        }
        cx.spawn(async move |this, cx| {
            let module = cx.background_spawn(async move { compile_on_save::module_to_compile(&GradleBuild, &file) }).await;
            if let Some(module) = module {
                this.update(cx, |this, cx| {
                    // The variant picked in Build Variants.
                    let sync = crate::ui::sync_service::SyncService::global(cx);
                    let variant = sync.read(cx).module_at(&module.dir).map(|(build, m)| crate::ui::sync_service::variant_of(build, m, cx)).unwrap_or_else(|| "debug".into());
                    this.compile(module, variant, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    fn compile(&mut self, module: Module, variant: String, cx: &mut Context<Self>) {
        if !self.running.insert(module.dir.clone()) {
            self.again.insert(module.dir.clone());
            return;
        }
        cx.emit(CompileEvent::Status);
        cx.spawn(async move |this, cx| {
            let m = module.clone();
            let v = variant.clone();
            let report = cx.background_spawn(async move { compile_on_save::compile(&GradleBuild, &m, &v) }).await;
            this.update(cx, |this, cx| {
                this.running.remove(&module.dir);
                let failed_quietly = !report.succeeded && report.problems.is_empty();
                this.store.replace_under(&module.dir, report.problems);
                if !failed_quietly {
                    this.failed.remove(&module.dir);
                } else {
                    let output = crate::domain::build::failure_message(&report.output);
                    if this.failed.insert(module.dir.clone(), output.clone()).as_ref() != Some(&output) {
                        cx.emit(CompileEvent::Failed { module: module.path.clone(), build_root: module.build_root.clone(), output });
                    }
                }
                cx.emit(CompileEvent::ProblemsChanged);
                cx.emit(CompileEvent::Status);
                if this.again.remove(&module.dir) {
                    this.compile(module, variant, cx);
                }
            })
            .ok();
        })
        .detach();
    }
}
