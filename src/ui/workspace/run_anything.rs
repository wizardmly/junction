//! Run Anything's popup in the workspace: what it searches, and running
//! what it picked.

use gpui_kit::{AppContext as _, Context, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, Subscription, Window, div, px};

use crate::domain::run_anything::{self, Project, Sources, Target};
use crate::settings::Settings;
use crate::ui::run_anything::{RunAnything, RunAnythingEvent};
use crate::ui::run_service::CommandLine;

use super::Workspace;

#[derive(Default)]
pub(super) struct RunAnythingPopup {
    view: Option<(Entity<RunAnything>, Subscription)>,
    pub(super) open: bool,
}

impl Workspace {
    fn run_anything_root(&self, cx: &Context<Self>) -> Option<std::path::PathBuf> {
        let m = self.model.read(cx);
        m.project_root().map(std::path::Path::to_path_buf).or_else(|| m.repository().map(|r| r.root().to_path_buf()))
    }

    fn run_anything_sources(&self, root: &std::path::Path, cx: &Context<Self>) -> Sources {
        let run = self.run.read(cx);
        let mut configurations: Vec<String> = run.configurations(cx).into_iter().map(|c| c.name).collect();
        configurations.extend(run.test_configurations(cx));
        let projects = crate::settings::recent_projects()
            .into_iter()
            .filter(|p| p != root)
            .map(|path| Project { name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), path })
            .collect();
        // The tasks of the last sync of each of the project's builds.
        let builds = crate::ui::sync_service::SyncService::try_global(cx).map(|s| s.read(cx).builds().to_vec()).unwrap_or_default();
        let tasks = builds.iter().filter_map(|(build, _)| crate::infra::gradle_sync::load(build)).flat_map(|r| r.tasks).collect();
        Sources {
            history: Settings::get(cx).run_anything_history.get(&root.to_string_lossy().into_owned()).cloned().unwrap_or_default(),
            configurations,
            projects,
            gradle_tasks: run_anything::task_choices(tasks),
        }
    }

    /// Run Anything (double Ctrl).
    pub(super) fn open_run_anything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.run_anything_root(cx) else { return };
        if self.run_anything.view.is_none() {
            let view = cx.new(|cx| RunAnything::new(window, cx));
            let subscription = cx.subscribe_in(&view, window, |this, _, event: &RunAnythingEvent, window, cx| match event {
                RunAnythingEvent::Close => this.close_popups(window, cx),
                // The focus stays where it went.
                RunAnythingEvent::FocusLost => {
                    if std::mem::take(&mut this.run_anything.open) {
                        cx.notify();
                    }
                }
                RunAnythingEvent::Run { command, debug } => this.run_anything_command(command.clone(), *debug, cx),
                RunAnythingEvent::Forget(command) => this.change_run_history(cx, |history| history.retain(|c| c != command)),
            });
            self.run_anything.view = Some((view, subscription));
        }
        self.remember_opener(window, cx);
        self.show_find_popup = false;
        self.show_search_everywhere = false;
        let sources = self.run_anything_sources(&root, cx);
        if let Some((view, _)) = &self.run_anything.view {
            view.update(cx, |v, cx| v.show(sources, window, cx));
        }
        self.run_anything.open = true;
        cx.notify();
    }

    fn change_run_history(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Vec<String>)) {
        let Some(root) = self.run_anything_root(cx) else { return };
        Settings::update(cx, |s| change(s.run_anything_history.entry(root.to_string_lossy().into_owned()).or_default()));
    }

    fn run_anything_command(&mut self, command: String, debug: bool, cx: &mut Context<Self>) {
        let Some(root) = self.run_anything_root(cx) else { return };
        let sources = self.run_anything_sources(&root, cx);
        let Some(target) = run_anything::target(&command, &sources) else { return };
        self.change_run_history(cx, |history| run_anything::remember(history, &command));
        match target {
            // IntelliJ selects the configuration, then runs it.
            Target::Configuration(name) => self.run.update(cx, |run, cx| {
                match run.configurations(cx).into_iter().find(|c| c.name == name) {
                    Some(config) => run.pick_configuration(&config, cx),
                    None => run.pick_test(name, cx),
                }
                if debug { run.debug(cx) } else { run.run(cx) }
            }),
            Target::Project(path) => self.model.update(cx, |m, cx| m.open(path, cx)),
            Target::Gradle(arguments) => {
                let builds = crate::ui::sync_service::SyncService::try_global(cx).map(|s| s.read(cx).builds().to_vec()).unwrap_or_default();
                let build = builds.into_iter().next().map_or(root, |(build, _)| build);
                self.run.update(cx, |run, cx| run.run_command_line(command, build, CommandLine::Gradle(arguments), cx));
            }
            Target::Program(words) => self.run.update(cx, |run, cx| run.run_command_line(command, root, CommandLine::Program(words), cx)),
        }
        cx.notify();
    }

    pub(super) fn run_anything_popup(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let Some((view, _)) = self.run_anything.view.as_ref().filter(|_| self.run_anything.open) else { return Vec::new() };
        vec![
            div()
                .id("run-anything-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, _, window, cx| this.close_popups(window, cx)))
                .into_any_element(),
            div().absolute().top(px(96.)).left_0().right_0().flex().justify_center().child(view.clone()).into_any_element(),
        ]
    }
}
