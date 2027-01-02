//! Android Studio's Run / Debug Configurations dialog (Run › Edit
//! Configurations…) for Android App configurations: the list on the left
//! (+ adds one, − removes, Copy duplicates), the selected one's Name,
//! Module, Installation Options (Deploy) and Launch Options (Launch,
//! Activity, Launch Flags) and Miscellaneous › Logcat (Show logcat
//! automatically, Clear log before launch) and the Before launch list
//! (Gradle-aware Make, Run Gradle task, Run External tool; + − ✎ ↑ ↓) on
//! the right. Gradle configurations (+ › Gradle) run a line of tasks and
//! arguments in a build instead, JUnit ones (+ › JUnit) a module's unit
//! tests: all in a package, a class or a method, and Android Instrumented
//! Tests ones its `androidTest` tests on the connected devices. OK, Apply and Run
//! save them for the project.

use std::path::PathBuf;

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::{DialogAction, DialogClose, DialogFooter},
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::domain::run::{ApplicationTarget, self as run, BeforeLaunch, DeployTarget, JUnitKind, JUnitTarget, LaunchOptions, LaunchTarget, ModuleInfo, ModuleType, SavedRunConfiguration};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common::tool_button;
use crate::ui::dialogs;

/// A configuration being edited, and the build it belongs to.
#[derive(Clone, PartialEq)]
struct Draft {
    root: PathBuf,
    saved: SavedRunConfiguration,
}

/// The configuration types, in the list's order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigType {
    App,
    Application,
    Gradle,
    JUnit,
    Instrumented,
}

impl ConfigType {
    const ALL: [ConfigType; 5] = [ConfigType::App, ConfigType::Application, ConfigType::Instrumented, ConfigType::Gradle, ConfigType::JUnit];

    fn of(saved: &SavedRunConfiguration) -> Self {
        match (&saved.gradle, &saved.junit) {
            (Some(_), _) => ConfigType::Gradle,
            (None, Some(j)) if j.instrumented => ConfigType::Instrumented,
            (None, Some(_)) => ConfigType::JUnit,
            (None, None) if saved.application.is_some() => ConfigType::Application,
            (None, None) => ConfigType::App,
        }
    }

    fn label(self) -> &'static str {
        match self {
            ConfigType::App => "Android App",
            ConfigType::Application => "Application",
            ConfigType::Gradle => "Gradle",
            ConfigType::JUnit => "JUnit",
            ConfigType::Instrumented => "Android Instrumented Tests",
        }
    }

    fn icon(self) -> icons::AsIcon {
        match self {
            ConfigType::App => icons::MODULE_ANDROID,
            ConfigType::Application => icons::APPLICATION,
            ConfigType::Gradle => icons::GRADLE,
            ConfigType::JUnit | ConfigType::Instrumented => icons::TEST_ROOT,
        }
    }
}

pub struct RunConfigView {
    drafts: Vec<Draft>,
    /// The configurations as last saved: Apply is for what differs.
    applied: Vec<Draft>,
    selected: Option<usize>,
    /// The project's Gradle builds.
    roots: Vec<PathBuf>,
    /// The modules, by build.
    modules: Vec<(PathBuf, ModuleInfo)>,
    /// The devices Specific devices offers: (id, name).
    devices: Vec<(String, String)>,
    name: Entity<InputState>,
    activity: Entity<InputState>,
    flags: Entity<InputState>,
    /// A Gradle configuration's Run line.
    gradle_run: Entity<InputState>,
    /// An Application configuration's Main class, VM options and Program
    /// arguments.
    main_class: Entity<InputState>,
    vm_options: Entity<InputState>,
    working_directory: Entity<InputState>,
    environment: Entity<InputState>,
    arguments: Entity<InputState>,
    /// A JUnit configuration's Package, Class and Method.
    junit_package: Entity<InputState>,
    /// Android Instrumented Tests' instrumentation arguments, `-e key value`.
    junit_args: Entity<InputState>,
    junit_class: Entity<InputState>,
    junit_method: Entity<InputState>,
    /// The selected row of the Before launch list.
    before_selected: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

/// A build in the Gradle project picker: its folder's name.
fn root_label(root: &std::path::Path) -> String {
    root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// "Unnamed", "Unnamed (1)"… as IntelliJ names a new configuration.
fn unique_name(base: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == base) {
        return base.into();
    }
    (1..).map(|i| format!("{base} ({i})")).find(|n| !taken.contains(n)).unwrap_or_default()
}

impl RunConfigView {
    /// The application modules, what Android App configurations run.
    fn app_modules(&self) -> Vec<(PathBuf, ModuleInfo)> {
        self.modules.iter().filter(|(_, m)| m.kind == ModuleType::Application).cloned().collect()
    }

    /// The JVM modules, what Application configurations run in.
    fn jvm_modules(&self) -> Vec<(PathBuf, ModuleInfo)> {
        self.modules.iter().filter(|(_, m)| !m.kind.is_android()).cloned().collect()
    }

    /// The Android modules, what Android Instrumented Tests configurations run.
    fn android_modules(&self) -> Vec<(PathBuf, ModuleInfo)> {
        self.modules.iter().filter(|(_, m)| m.kind.is_android()).cloned().collect()
    }

    fn names(&self) -> Vec<String> {
        self.drafts.iter().map(|d| d.saved.name.clone()).collect()
    }

    /// The fields into the selected configuration.
    fn load_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (name, activity, flags, run) = self
            .selected
            .and_then(|i| self.drafts.get(i))
            .map(|d| {
                let activity = match &d.saved.options.launch {
                    LaunchTarget::Activity(a) => a.clone(),
                    _ => String::new(),
                };
                (d.saved.name.clone(), activity, d.saved.options.flags.clone(), d.saved.gradle.clone().unwrap_or_default())
            })
            .unwrap_or_default();
        let junit = self.selected.and_then(|i| self.drafts.get(i)).and_then(|d| d.saved.junit.clone()).unwrap_or_default();
        let application = self.selected.and_then(|i| self.drafts.get(i)).and_then(|d| d.saved.application.clone()).unwrap_or_default();
        self.main_class.update(cx, |s, cx| s.set_value(application.main_class, window, cx));
        self.vm_options.update(cx, |s, cx| s.set_value(application.vm_options, window, cx));
        self.working_directory.update(cx, |s, cx| s.set_value(application.working_directory, window, cx));
        self.environment.update(cx, |s, cx| s.set_value(application.environment, window, cx));
        self.arguments.update(cx, |s, cx| s.set_value(application.arguments, window, cx));
        self.junit_package.update(cx, |s, cx| s.set_value(junit.package, window, cx));
        self.junit_class.update(cx, |s, cx| s.set_value(junit.class, window, cx));
        self.junit_method.update(cx, |s, cx| s.set_value(junit.method, window, cx));
        self.junit_args.update(cx, |s, cx| s.set_value(run::format_instrumentation_arguments(&junit.arguments), window, cx));
        self.name.update(cx, |s, cx| s.set_value(name, window, cx));
        self.gradle_run.update(cx, |s, cx| s.set_value(run, window, cx));
        self.activity.update(cx, |s, cx| s.set_value(activity, window, cx));
        self.flags.update(cx, |s, cx| s.set_value(flags, window, cx));
    }

    /// The fields' text into the selected configuration.
    fn store_fields(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.selected.filter(|&i| i < self.drafts.len()) else { return };
        let mut draft = self.drafts[ix].clone();
        self.fields_into(&mut draft, cx);
        self.drafts[ix] = draft;
    }

    fn fields_into(&self, d: &mut Draft, cx: &App) {
        d.saved.name = self.name.read(cx).value().trim().to_owned();
        d.saved.options.flags = self.flags.read(cx).value().trim().to_owned();
        if let Some(run) = &mut d.saved.gradle {
            *run = self.gradle_run.read(cx).value().trim().to_owned();
        }
        if let Some(application) = &mut d.saved.application {
            application.main_class = self.main_class.read(cx).value().trim().to_owned();
            application.vm_options = self.vm_options.read(cx).value().trim().to_owned();
            application.working_directory = self.working_directory.read(cx).value().trim().to_owned();
            application.environment = self.environment.read(cx).value().trim().to_owned();
            application.arguments = self.arguments.read(cx).value().trim().to_owned();
        }
        if let Some(junit) = &mut d.saved.junit {
            junit.package = self.junit_package.read(cx).value().trim().to_owned();
            junit.class = self.junit_class.read(cx).value().trim().to_owned();
            junit.method = self.junit_method.read(cx).value().trim().to_owned();
            if junit.instrumented {
                junit.arguments = run::parse_instrumentation_arguments(&self.junit_args.read(cx).value()).unwrap_or_default();
            }
        }
        if let LaunchTarget::Activity(a) = &mut d.saved.options.launch {
            *a = self.activity.read(cx).value().trim().to_owned();
        }
    }

    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.store_fields(cx);
        self.selected = Some(ix);
        self.before_selected = None;
        self.load_fields(window, cx);
        cx.notify();
    }

    /// + › a type, or Copy (`None`).
    fn add(&mut self, new: Option<ConfigType>, window: &mut Window, cx: &mut Context<Self>) {
        self.store_fields(cx);
        let name = unique_name("Unnamed", &self.names());
        // Gradle and JUnit configurations have no Before launch tasks: the
        // Gradle run builds what it needs.
        let bare = LaunchOptions { before_launch: Vec::new(), ..Default::default() };
        let draft = match (new, self.selected.and_then(|i| self.drafts.get(i))) {
            // A copy is the user's own: not a temporary one.
            (None, Some(d)) => Draft { root: d.root.clone(), saved: SavedRunConfiguration { name: unique_name(&d.saved.name, &self.names()), temporary: false, ..d.saved.clone() } },
            (None, None) => return,
            (Some(ConfigType::Gradle), _) => {
                let Some(root) = self.roots.first() else { return };
                Draft { root: root.clone(), saved: SavedRunConfiguration { name, module: String::new(), gradle: Some(String::new()), junit: None, application: None, temporary: false, options: bare } }
            }
            (Some(ConfigType::Application), _) => {
                // The first module with sources, else the first.
                let jvm = self.jvm_modules();
                let pick = jvm.iter().find(|(_, m)| m.dir.join("src/main").is_dir()).or(jvm.first());
                let Some((root, module)) = pick else { return };
                let target = ApplicationTarget { source_set: "main".into(), ..Default::default() };
                Draft { root: root.clone(), saved: SavedRunConfiguration { name, module: module.path.clone(), gradle: None, junit: None, application: Some(target), temporary: false, options: bare } }
            }
            (Some(ConfigType::JUnit), _) => {
                // The first module with unit tests' source set, else the first.
                let pick = self.modules.iter().find(|(_, m)| m.dir.join("src/test").is_dir()).or(self.modules.first());
                let Some((root, module)) = pick else { return };
                Draft { root: root.clone(), saved: SavedRunConfiguration { name, module: module.path.clone(), gradle: None, junit: Some(JUnitTarget::default()), application: None, temporary: false, options: bare } }
            }
            (Some(ConfigType::Instrumented), _) => {
                // The first Android module with an androidTest source set, else the first app.
                let android = self.android_modules();
                let pick = android.iter().find(|(_, m)| m.dir.join("src/androidTest").is_dir()).or(android.first());
                let Some((root, module)) = pick else { return };
                let target = JUnitTarget { kind: JUnitKind::Module, instrumented: true, ..Default::default() };
                Draft { root: root.clone(), saved: SavedRunConfiguration { name, module: module.path.clone(), gradle: None, junit: Some(target), application: None, temporary: false, options: bare } }
            }
            (Some(ConfigType::App), _) => {
                let Some((root, module)) = self.app_modules().into_iter().next() else { return };
                Draft { root, saved: SavedRunConfiguration { name, module: module.path.clone(), gradle: None, junit: None, application: None, temporary: false, options: LaunchOptions::default() } }
            }
        };
        self.drafts.push(draft);
        self.selected = Some(self.drafts.len() - 1);
        self.load_fields(window, cx);
        // The new one's name is selected, for typing over (after the + menu
        // gives the focus back).
        let name = self.name.clone();
        window.defer(cx, move |window, cx| {
            name.update(cx, |s, cx| {
                s.focus(window, cx);
                s.select_all(window, cx);
            })
        });
        cx.notify();
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.selected else { return };
        self.drafts.remove(ix);
        self.selected = (!self.drafts.is_empty()).then(|| ix.min(self.drafts.len() - 1));
        self.load_fields(window, cx);
        cx.notify();
    }

    fn change(&mut self, f: impl FnOnce(&mut Draft), cx: &mut Context<Self>) {
        self.store_fields(cx);
        if let Some(d) = self.selected.and_then(|i| self.drafts.get_mut(i)) {
            f(d);
        }
        cx.notify();
    }

    /// Run Gradle task / Run External tool: asks for the tasks or the
    /// command line, then adds the task (or changes row `edit`).
    fn prompt_task(&mut self, edit: Option<usize>, gradle: bool, window: &mut Window, cx: &mut Context<Self>) {
        let initial = edit
            .and_then(|i| self.selected.and_then(|s| self.drafts.get(s)).and_then(|d| d.saved.options.before_launch.get(i).cloned()))
            .map(|task| match task {
                BeforeLaunch::Gradle(t) | BeforeLaunch::External(t) => t,
                BeforeLaunch::Make => String::new(),
            })
            .unwrap_or_default();
        let this = cx.entity().downgrade();
        let title = if gradle { "Run Gradle Task (e.g. clean :app:lint)" } else { "Run External Tool (program and arguments)" };
        crate::ui::file_menus::prompt_name(
            title.into(),
            initial,
            "OK",
            move |value, _, cx| {
                this.update(cx, |v, cx| {
                    let task = if gradle { BeforeLaunch::Gradle(value) } else { BeforeLaunch::External(value) };
                    let mut at = None;
                    v.change(
                        |d| {
                            let list = &mut d.saved.options.before_launch;
                            match edit {
                                Some(i) if i < list.len() => {
                                    list[i] = task;
                                    at = Some(i);
                                }
                                _ => {
                                    list.push(task);
                                    at = Some(list.len() - 1);
                                }
                            }
                        },
                        cx,
                    );
                    v.before_selected = at;
                })
                .ok();
            },
            window,
            cx,
        );
    }

    /// Edit (✎ or a double click): Gradle and external tool rows.
    fn edit_task(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let task = self.selected.and_then(|s| self.drafts.get(s)).and_then(|d| d.saved.options.before_launch.get(ix).cloned());
        match task {
            Some(BeforeLaunch::Gradle(_)) => self.prompt_task(Some(ix), true, window, cx),
            Some(BeforeLaunch::External(_)) => self.prompt_task(Some(ix), false, window, cx),
            _ => {}
        }
    }

    /// − / ↑ / ↓ on the selected Before launch row.
    fn move_task(&mut self, by: Option<isize>, cx: &mut Context<Self>) {
        let Some(ix) = self.before_selected else { return };
        let mut at = None;
        self.change(
            |d| {
                let list = &mut d.saved.options.before_launch;
                if ix >= list.len() {
                    return;
                }
                match by {
                    None => {
                        list.remove(ix);
                        at = (!list.is_empty()).then(|| ix.min(list.len() - 1));
                    }
                    Some(by) => {
                        let to = ix as isize + by;
                        if (0..list.len() as isize).contains(&to) {
                            list.swap(ix, to as usize);
                            at = Some(to as usize);
                        } else {
                            at = Some(ix);
                        }
                    }
                }
            },
            cx,
        );
        self.before_selected = at;
    }

    /// Deployment Target Options: Target, and with Specific devices a
    /// checkbox for each device (ones saved but gone too).
    fn render_target(&self, d: &Draft, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette().clone();
        let this = cx.entity().downgrade();
        let target = d.saved.options.target.clone();
        let current = if target.is_toolbar() { "Use the device/snapshot drop down" } else { "Specific devices" };
        let picker = Button::new("rc-target").outline().small().label(current).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu({
            let this = this.clone();
            move |menu, _, _| {
                let (toolbar, specific) = (this.clone(), this.clone());
                menu.item(PopupMenuItem::new("Use the device/snapshot drop down").on_click(move |_, _, cx| {
                    toolbar.update(cx, |v, cx| v.change(|d| d.saved.options.target = DeployTarget::Toolbar, cx)).ok();
                }))
                .item(PopupMenuItem::new("Specific devices").on_click(move |_, _, cx| {
                    specific
                        .update(cx, |v, cx| {
                            v.change(|d| {
                                if d.saved.options.target.is_toolbar() {
                                    d.saved.options.target = DeployTarget::Specific(Vec::new());
                                }
                            }, cx)
                        })
                        .ok();
                }))
            }
        });
        let mut out = v_flex().gap_1().child(h_flex().gap_2().child(div().w(px(110.)).flex_none().text_sm().text_color(palette.text_secondary).child("Target:")).child(picker));
        if let DeployTarget::Specific(ids) = &target {
            let mut rows: Vec<(String, String)> = self.devices.clone();
            for id in ids {
                if !rows.iter().any(|(r, _)| r == id) {
                    rows.push((id.clone(), format!("{id} (not connected)")));
                }
            }
            if rows.is_empty() {
                out = out.child(div().pl(px(118.)).text_xs().text_color(palette.text_secondary).child("No devices. Connect a device or create a virtual device in Device Manager."));
            }
            for (i, (id, name)) in rows.into_iter().enumerate() {
                let this = this.clone();
                out = out.child(div().pl(px(118.)).child(Checkbox::new(("rc-target-device", i)).label(name).checked(ids.contains(&id)).on_change(move |value: &bool, _, cx| {
                    let (value, id) = (*value, id.clone());
                    this.update(cx, |v, cx| {
                        v.change(|d| {
                            if let DeployTarget::Specific(ids) = &mut d.saved.options.target {
                                ids.retain(|x| *x != id);
                                if value {
                                    ids.push(id);
                                }
                            }
                        }, cx)
                    })
                    .ok();
                })));
            }
        }
        out.into_any_element()
    }

    fn render_before_launch(&self, d: &Draft, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette().clone();
        let tasks = d.saved.options.before_launch.clone();
        let selected = self.before_selected.filter(|i| *i < tasks.len());
        let has_make = tasks.contains(&BeforeLaunch::Make);
        let this = cx.entity().downgrade();
        let add = tool_button("rc-bl-add", icons::ADD, "Add").dropdown_menu(move |menu, _, _| {
            let (make, gradle, tool) = (this.clone(), this.clone(), this.clone());
            menu.item(PopupMenuItem::new("Gradle-aware Make").icon(Icon::new(icons::GRADLE)).disabled(has_make).on_click(move |_, _, cx| {
                make.update(cx, |v, cx| {
                    let mut at = None;
                    v.change(
                        |d| {
                            d.saved.options.before_launch.push(BeforeLaunch::Make);
                            at = Some(d.saved.options.before_launch.len() - 1);
                        },
                        cx,
                    );
                    v.before_selected = at;
                })
                .ok();
            }))
            .item(PopupMenuItem::new("Run Gradle task").icon(Icon::new(icons::GRADLE)).on_click(move |_, window, cx| {
                gradle.update(cx, |v, cx| v.prompt_task(None, true, window, cx)).ok();
            }))
            .item(PopupMenuItem::new("Run External tool").icon(Icon::new(icons::TW_TERMINAL)).on_click(move |_, window, cx| {
                tool.update(cx, |v, cx| v.prompt_task(None, false, window, cx)).ok();
            }))
        });
        let editable = selected.is_some_and(|i| tasks[i] != BeforeLaunch::Make);
        let mut rows = v_flex().id("rc-bl-list").h(px(84.)).overflow_y_scroll();
        if tasks.is_empty() {
            rows = rows.child(div().p_2().text_sm().text_color(palette.text_secondary).child("There are no tasks to run before launch"));
        }
        for (ix, task) in tasks.iter().enumerate() {
            let chosen = selected == Some(ix);
            let icon = if matches!(task, BeforeLaunch::External(_)) { icons::TW_TERMINAL } else { icons::GRADLE };
            rows = rows.child(
                h_flex()
                    .id(("rc-bl-row", ix))
                    .h(px(22.))
                    .px_2()
                    .gap_1()
                    .text_sm()
                    .when(chosen, |el| el.bg(palette.selection))
                    .when(!chosen, |el| el.hover(|s| s.bg(palette.hover)))
                    .child(Icon::new(icon).xsmall())
                    .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().child(task.label()))
                    .on_click(cx.listener(move |this, e: &gpui_kit::ClickEvent, window, cx| {
                        this.before_selected = Some(ix);
                        if e.click_count() == 2 {
                            this.edit_task(ix, window, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        v_flex()
            .border_1()
            .border_color(palette.border)
            .rounded_sm()
            .child(
                h_flex()
                    .h(px(26.))
                    .px_1()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(add)
                    .child(tool_button("rc-bl-remove", icons::REMOVE, "Remove").disabled(selected.is_none()).on_click(cx.listener(|this, _, _, cx| this.move_task(None, cx))))
                    .child(tool_button("rc-bl-edit", icons::EDIT, "Edit").disabled(!editable).on_click(cx.listener(|this, _, window, cx| {
                        if let Some(ix) = this.before_selected {
                            this.edit_task(ix, window, cx);
                        }
                    })))
                    .child(tool_button("rc-bl-up", icons::MOVE_UP, "Move Up").disabled(selected.is_none_or(|i| i == 0)).on_click(cx.listener(|this, _, _, cx| this.move_task(Some(-1), cx))))
                    .child(tool_button("rc-bl-down", icons::MOVE_DOWN, "Move Down").disabled(selected.is_none_or(|i| i + 1 >= tasks.len())).on_click(cx.listener(|this, _, _, cx| this.move_task(Some(1), cx)))),
            )
            .child(rows)
            .into_any_element()
    }

    /// The problem with the configurations, as the dialog shows it.
    fn problem(&self, cx: &App) -> Option<String> {
        let mut names = self.names();
        if let Some(i) = self.selected {
            names[i] = self.name.read(cx).value().trim().to_owned();
        }
        for (i, n) in names.iter().enumerate() {
            if n.is_empty() {
                return Some("Configuration name is empty".into());
            }
            if names[..i].contains(n) {
                return Some(format!("Configuration '{n}' already exists"));
            }
        }
        let selected = self.selected.and_then(|i| self.drafts.get(i));
        if let Some(problem) = self.drafts.iter().find_map(|d| d.saved.options.target.problem()) {
            return Some(problem.into());
        }
        if selected.is_some_and(|d| d.saved.gradle.is_some()) && self.gradle_run.read(cx).value().trim().is_empty() {
            return Some("No tasks specified".into());
        }
        if selected.is_some_and(|d| d.saved.application.is_some()) && self.main_class.read(cx).value().trim().is_empty() {
            return Some("No main class specified".into());
        }
        if let Some((kind, instrumented)) = selected.and_then(|d| d.saved.junit.as_ref()).map(|j| (j.kind, j.instrumented)) {
            let typed = JUnitTarget {
                kind,
                instrumented,
                package: self.junit_package.read(cx).value().to_string(),
                class: self.junit_class.read(cx).value().to_string(),
                method: self.junit_method.read(cx).value().to_string(),
                ..Default::default()
            };
            if let Some(problem) = typed.problem() {
                return Some(problem.into());
            }
            if instrumented {
                if let Err(problem) = run::parse_instrumentation_arguments(&self.junit_args.read(cx).value()) {
                    return Some(problem);
                }
            }
        }
        let activity_missing = self.selected.and_then(|i| self.drafts.get(i)).is_some_and(|d| matches!(d.saved.options.launch, LaunchTarget::Activity(_))) && self.activity.read(cx).value().trim().is_empty();
        activity_missing.then(|| "Activity not specified".into())
    }

    /// Whether the dialog differs from what is saved.
    fn modified(&self, cx: &App) -> bool {
        let mut drafts = self.drafts.clone();
        if let Some(d) = self.selected.and_then(|i| drafts.get_mut(i)) {
            self.fields_into(d, cx);
        }
        drafts != self.applied
    }

    /// The selected configuration's build and name.
    fn picked(&self) -> Option<(PathBuf, String)> {
        self.selected.and_then(|i| self.drafts.get(i)).map(|d| (d.root.clone(), d.saved.name.clone()))
    }

    /// OK, Apply and Run: the configurations by build, saved.
    fn save(&mut self, cx: &mut Context<Self>) -> bool {
        if self.problem(cx).is_some() {
            return false;
        }
        self.store_fields(cx);
        let mut roots: Vec<PathBuf> = self.roots.iter().cloned().chain(self.modules.iter().map(|(r, _)| r.clone())).collect();
        roots.sort();
        roots.dedup();
        for root in roots {
            let list: Vec<SavedRunConfiguration> = self.drafts.iter().filter(|d| d.root == root).map(|d| d.saved.clone()).collect();
            crate::infra::run_config_store::save(&root, &list);
        }
        self.applied = self.drafts.clone();
        cx.notify();
        true
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette().clone();
        let Some(d) = self.selected.and_then(|i| self.drafts.get(i)).cloned() else {
            return div().p_4().text_sm().text_color(palette.text_secondary).child("Press + to add an Android App, Application, Android Instrumented Tests, Gradle or JUnit configuration.").into_any_element();
        };
        let label = |text: &'static str| div().w(px(110.)).flex_none().text_sm().text_color(palette.text_secondary).child(text);
        let heading = |text: &'static str| div().pt_2().text_sm().font_weight(FontWeight::SEMIBOLD).child(text);
        let this = cx.entity().downgrade();
        if d.saved.gradle.is_some() {
            let roots = self.roots.clone();
            let project = Button::new("rc-project").outline().small().icon(Icon::new(icons::GRADLE).small()).label(root_label(&d.root)).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu({
                let this = this.clone();
                move |mut menu, _, _| {
                    for root in &roots {
                        let (root, this) = (root.clone(), this.clone());
                        menu = menu.item(PopupMenuItem::new(root_label(&root)).on_click(move |_, _, cx| {
                            let root = root.clone();
                            this.update(cx, |v, cx| v.change(|d| d.root = root, cx)).ok();
                        }));
                    }
                    menu
                }
            });
            return v_flex()
                .id("rc-settings")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .p_3()
                .gap_2()
                .child(h_flex().gap_2().child(label("Name:")).child(div().flex_1().child(Input::new(&self.name).small())))
                .child(h_flex().gap_2().child(label("Gradle project:")).child(project))
                .child(h_flex().gap_2().child(label("Run:")).child(div().flex_1().child(Input::new(&self.gradle_run).small())))
                .child(div().text_xs().text_color(palette.text_secondary).child("Tasks and arguments, e.g. clean :app:lint --info"))
                .child(heading("Before launch"))
                .child(self.render_before_launch(&d, cx))
                .into_any_element();
        }
        let modules = match &d.saved.junit {
            _ if d.saved.application.is_some() => self.jvm_modules(),
            Some(j) if j.instrumented => self.android_modules(),
            Some(_) => self.modules.clone(),
            None => self.app_modules(),
        };
        let module_label = modules.iter().find(|(r, m)| *r == d.root && m.path == d.saved.module).map_or_else(|| format!("{} (missing)", d.saved.module), |(_, m)| m.name());
        let android = modules.iter().find(|(r, m)| *r == d.root && m.path == d.saved.module).is_none_or(|(_, m)| m.kind.is_android());
        let module = Button::new("rc-module").outline().small().icon(Icon::new(if android { icons::MODULE_ANDROID } else { icons::MODULE }).small()).label(module_label).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu({
            let this = this.clone();
            move |mut menu, _, _| {
                for (root, m) in &modules {
                    let (root, path, this) = (root.clone(), m.path.clone(), this.clone());
                    let icon = if m.kind.is_android() { icons::MODULE_ANDROID } else { icons::MODULE };
                    menu = menu.item(PopupMenuItem::new(m.name()).icon(icon).on_click(move |_, _, cx| {
                        let (root, path) = (root.clone(), path.clone());
                        this.update(cx, |v, cx| v.change(|d| {
                            d.root = root;
                            d.saved.module = path;
                        }, cx)).ok();
                    }));
                }
                menu
            }
        });
        let choice = |id: &'static str, current: &'static str, options: Vec<(&'static str, fn(&mut Draft))>| {
            let this = this.clone();
            Button::new(id).outline().small().label(current).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu(move |mut menu, _, _| {
                for (label, apply) in &options {
                    let (this, apply) = (this.clone(), *apply);
                    menu = menu.item(PopupMenuItem::new(*label).on_click(move |_, _, cx| {
                        this.update(cx, |v, cx| v.change(apply, cx)).ok();
                    }));
                }
                menu
            })
        };
        if d.saved.application.is_some() {
            // Wide enough for "Program arguments:" on one line.
            let label = |text: &'static str| label(text).w(px(160.));
            let field = |text: &'static str, input: &Entity<InputState>| h_flex().gap_2().child(label(text)).child(div().flex_1().child(Input::new(input).small()));
            return v_flex()
                .id("rc-settings")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .p_3()
                .gap_2()
                .child(field("Name:", &self.name))
                .child(h_flex().gap_2().child(label("Module:")).child(module))
                .child(field("Main class:", &self.main_class))
                .child(field("VM options:", &self.vm_options))
                .child(field("Program arguments:", &self.arguments))
                .child(field("Working directory:", &self.working_directory))
                .child(field("Environment variables:", &self.environment))
                .child(heading("Before launch"))
                .child(self.render_before_launch(&d, cx))
                .into_any_element();
        }
        if let Some(junit) = &d.saved.junit {
            let (kind, instrumented) = (junit.kind, junit.instrumented);
            let kinds = Button::new("rc-junit-kind").outline().small().label(kind.label(instrumented)).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu({
                let this = this.clone();
                move |mut menu, _, _| {
                    for &k in JUnitKind::choices(instrumented) {
                        let this = this.clone();
                        menu = menu.item(PopupMenuItem::new(k.label(instrumented)).checked(k == kind).on_click(move |_, _, cx| {
                            this.update(cx, |v, cx| v.change(|d| {
                                if let Some(j) = &mut d.saved.junit {
                                    j.kind = k;
                                }
                            }, cx)).ok();
                        }));
                    }
                    menu
                }
            });
            return v_flex()
                .id("rc-settings")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .p_3()
                .gap_2()
                .child(h_flex().gap_2().child(label("Name:")).child(div().flex_1().child(Input::new(&self.name).small())))
                .child(h_flex().gap_2().child(label("Module:")).child(module))
                .child(h_flex().gap_2().child(label("Test kind:")).child(kinds))
                .when(kind == JUnitKind::Package, |el| el.child(h_flex().gap_2().child(label("Package:")).child(div().flex_1().child(Input::new(&self.junit_package).small()))))
                .when(matches!(kind, JUnitKind::Class | JUnitKind::Method), |el| el.child(h_flex().gap_2().child(label("Class:")).child(div().flex_1().child(Input::new(&self.junit_class).small()))))
                .when(kind == JUnitKind::Method, |el| el.child(h_flex().gap_2().child(label("Method:")).child(div().flex_1().child(Input::new(&self.junit_method).small()))))
                .when(instrumented, |el| {
                    el.child(h_flex().gap_2().child(label("Instrumentation arguments:")).child(div().flex_1().child(Input::new(&self.junit_args).small())))
                        .child(div().text_xs().text_color(palette.text_secondary).child("Passed to the test runner as am instrument's -e key value (Gradle's android.testInstrumentationRunnerArguments)"))
                })
                .child(div().text_xs().text_color(palette.text_secondary).child(if instrumented {
                    "Runs the module's androidTest tests through Gradle: on the one target device, or with several on every connected device."
                } else {
                    "Runs the module's unit tests through Gradle; an empty package runs them all."
                }))
                .when(instrumented, |el| el.child(heading("Deployment Target Options")).child(self.render_target(&d, cx)))
                .child(heading("Before launch"))
                .child(self.render_before_launch(&d, cx))
                .into_any_element();
        }
        let deploy = choice(
            "rc-deploy",
            if d.saved.options.deploy { "Default APK" } else { "Nothing" },
            vec![("Default APK", |d: &mut Draft| d.saved.options.deploy = true), ("Nothing", |d: &mut Draft| d.saved.options.deploy = false)],
        );
        let specified = matches!(d.saved.options.launch, LaunchTarget::Activity(_));
        let launch = choice(
            "rc-launch",
            match d.saved.options.launch {
                LaunchTarget::DefaultActivity => "Default Activity",
                LaunchTarget::Activity(_) => "Specified Activity",
                LaunchTarget::Nothing => "Nothing",
            },
            vec![
                ("Default Activity", |d: &mut Draft| d.saved.options.launch = LaunchTarget::DefaultActivity),
                ("Specified Activity", |d: &mut Draft| {
                    if !matches!(d.saved.options.launch, LaunchTarget::Activity(_)) {
                        d.saved.options.launch = LaunchTarget::Activity(String::new());
                    }
                }),
                ("Nothing", |d: &mut Draft| d.saved.options.launch = LaunchTarget::Nothing),
            ],
        );
        v_flex()
            .id("rc-settings")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p_3()
            .gap_2()
            .child(h_flex().gap_2().child(label("Name:")).child(div().flex_1().child(Input::new(&self.name).small())))
            .child(h_flex().gap_2().child(label("Module:")).child(module))
            .child(heading("Installation Options"))
            .child(h_flex().gap_2().child(label("Deploy:")).child(deploy))
            .child(heading("Launch Options"))
            .child(h_flex().gap_2().child(label("Launch:")).child(launch))
            .when(specified, |el| {
                el.child(h_flex().gap_2().child(label("Activity:")).child(div().flex_1().child(Input::new(&self.activity).small())))
            })
            .child(h_flex().gap_2().child(label("Launch Flags:")).child(div().flex_1().child(Input::new(&self.flags).small())))
            .child(heading("Deployment Target Options"))
            .child(self.render_target(&d, cx))
            .child(heading("Logcat"))
            .child(Checkbox::new("rc-show-logcat").label("Show logcat automatically").checked(d.saved.options.show_logcat).on_change({
                let this = this.clone();
                move |value: &bool, _, cx| {
                    let value = *value;
                    this.update(cx, |v, cx| v.change(|d| d.saved.options.show_logcat = value, cx)).ok();
                }
            }))
            .child(Checkbox::new("rc-clear-logcat").label("Clear log before launch").checked(d.saved.options.clear_logcat).on_change({
                let this = this.clone();
                move |value: &bool, _, cx| {
                    let value = *value;
                    this.update(cx, |v, cx| v.change(|d| d.saved.options.clear_logcat = value, cx)).ok();
                }
            }))
            .child(heading("Before launch"))
            .child(self.render_before_launch(&d, cx))
            .into_any_element()
    }
}

impl Render for RunConfigView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let names_now = {
            let mut n = self.names();
            if let Some(i) = self.selected {
                n[i] = self.name.read(cx).value().trim().to_owned();
            }
            n
        };
        let mut list = v_flex().id("rc-list").flex_1().min_h_0().overflow_y_scroll().py_1();
        let group = |icon, title: &'static str| h_flex().h(px(24.)).px_2().gap_1().text_sm().font_weight(FontWeight::SEMIBOLD).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).child(Icon::new(icon).xsmall()).child(title);
        // Each type's group, Android App's even when empty.
        for ty in ConfigType::ALL {
            let rows: Vec<usize> = (0..self.drafts.len()).filter(|i| ConfigType::of(&self.drafts[*i].saved) == ty).collect();
            if rows.is_empty() && (ty != ConfigType::App || !self.drafts.is_empty()) {
                continue;
            }
            list = list.child(group(ty.icon(), ty.label()));
            for ix in rows {
            let name = &names_now[ix];
            let selected = self.selected == Some(ix);
            list = list.child(
                h_flex()
                    .id(("rc-row", ix))
                    .h(px(24.))
                    .pl(px(26.))
                    .pr_2()
                    .gap_1()
                    .text_sm()
                    .when(selected, |el| el.bg(palette.selection))
                    .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
                    .child(Icon::new(ty.icon()).xsmall())
                    .child(SharedString::from(name.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.select(ix, window, cx))),
            );
            }
        }
        let has = self.selected.is_some();
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .items_start()
                    .h(px(470.))
                    .border_1()
                    .border_color(palette.border)
                    .rounded_md()
                    .child(
                        v_flex()
                            .w(px(240.))
                            .flex_none()
                            .h_full()
                            .border_r_1()
                            .border_color(palette.border)
                            .child(
                                h_flex()
                                    .h(px(28.))
                                    .px_1()
                                    .flex_none()
                                    .border_b_1()
                                    .border_color(palette.border)
                                    .child(tool_button("rc-add", icons::ADD, "Add New Configuration").dropdown_menu({
                                        let this = cx.entity().downgrade();
                                        let no_apps = self.app_modules().is_empty();
                                        let no_modules = self.modules.is_empty();
                                        let no_android = self.android_modules().is_empty();
                                        let no_jvm = self.jvm_modules().is_empty();
                                        move |mut menu, _, _| {
                                            menu = menu.label("Add New Configuration");
                                            for ty in ConfigType::ALL {
                                                let this = this.clone();
                                                let disabled = match ty {
                                                    ConfigType::App => no_apps,
                                                    ConfigType::Application => no_jvm,
                                                    ConfigType::JUnit => no_modules,
                                                    ConfigType::Instrumented => no_android,
                                                    ConfigType::Gradle => false,
                                                };
                                                menu = menu.item(PopupMenuItem::new(ty.label()).icon(Icon::new(ty.icon())).disabled(disabled).on_click(move |_, window, cx| {
                                                    this.update(cx, |v, cx| v.add(Some(ty), window, cx)).ok();
                                                }));
                                            }
                                            menu
                                        }
                                    }))
                                    .child(tool_button("rc-remove", icons::REMOVE, "Remove Configuration").disabled(!has).on_click(cx.listener(|this, _, window, cx| this.remove(window, cx))))
                                    .child(tool_button("rc-copy", icons::COPY, "Copy Configuration").disabled(!has).on_click(cx.listener(|this, _, window, cx| this.add(None, window, cx)))),
                            )
                            .child(list),
                    )
                    .child(self.render_settings(cx)),
            )
            // The line is kept when empty: the dialog doesn't jump.
            .child(div().h(px(16.)).text_xs().text_color(palette.status_conflict).children(self.problem(cx)))
    }
}

/// `EditConfigurationsDialog`'s buttons: Run, OK, Cancel, Apply.
fn footer(view: &Entity<RunConfigView>, on_saved: &OnSaved, cx: &App) -> DialogFooter {
    let v = view.read(cx);
    let valid = v.problem(cx).is_none();
    let (can_run, can_apply) = (valid && v.picked().is_some(), valid && v.modified(cx));
    let run = Button::new("rc-run").label("Run").outline().disabled(!can_run).on_click({
        let (view, on_saved) = (view.clone(), on_saved.clone());
        move |_, window, cx| {
            if !view.update(cx, |v, cx| v.save(cx)) {
                return;
            }
            let picked = view.read(cx).picked();
            window.close_dialog(cx);
            on_saved(picked, true, window, cx);
        }
    });
    let apply = Button::new("rc-apply").label("Apply").outline().disabled(!can_apply).on_click({
        let (view, on_saved) = (view.clone(), on_saved.clone());
        move |_, window, cx| {
            if view.update(cx, |v, cx| v.save(cx)) {
                let picked = view.read(cx).picked();
                on_saved(picked, false, window, cx);
            }
        }
    });
    let cancel = DialogClose::new().child(Button::new("cancel").label("Cancel").outline());
    let ok = DialogAction::new().child(Button::new("ok").label("OK").primary());
    let apply = div().flex().flex_col().child(apply);
    let footer = DialogFooter::new().gap_2().child(run);
    if dialogs::CANCEL_LAST { footer.child(ok).child(cancel).child(apply) } else { footer.child(cancel).child(apply).child(ok) }
}

/// What `open`'s caller does after OK, Apply or Run: the toolbar picks the
/// selected configuration (build, name), and Run starts it.
type OnSaved = std::rc::Rc<dyn Fn(Option<(PathBuf, String)>, bool, &mut Window, &mut App)>;

/// Opens Edit Configurations: the saved configurations, else the default
/// one per application module.
pub fn open(roots: Vec<PathBuf>, modules: Vec<(PathBuf, ModuleInfo)>, devices: Vec<(String, String)>, current: Vec<(PathBuf, SavedRunConfiguration)>, selected: Option<String>, on_saved: impl Fn(Option<(PathBuf, String)>, bool, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let activity = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. .SettingsActivity"));
        let flags = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. --ez demo true"));
        let gradle_run = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. clean build"));
        let main_class = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. com.example.MainKt"));
        let vm_options = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. -Xmx256m"));
        let working_directory = cx.new(|cx| InputState::new(window, cx).placeholder("$PROJECT_DIR$"));
        let environment = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. NAME=value;OTHER=value"));
        let arguments = cx.new(|cx| InputState::new(window, cx));
        let junit_package = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. com.example"));
        let junit_class = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. com.example.ExampleUnitTest"));
        let junit_method = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. addition_isCorrect"));
        let junit_args = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. -e size small"));
        let notify = |_: &mut RunConfigView, _: Entity<InputState>, e: &InputEvent, cx: &mut Context<RunConfigView>| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        };
        let _subscriptions = vec![cx.subscribe(&main_class, notify), cx.subscribe(&vm_options, notify), cx.subscribe(&working_directory, notify), cx.subscribe(&environment, notify), cx.subscribe(&arguments, notify), cx.subscribe(&name, notify), cx.subscribe(&junit_package, notify), cx.subscribe(&activity, notify), cx.subscribe(&flags, notify), cx.subscribe(&gradle_run, notify), cx.subscribe(&junit_class, notify), cx.subscribe(&junit_method, notify), cx.subscribe(&junit_args, notify)];
        let drafts: Vec<Draft> = current.into_iter().map(|(root, saved)| Draft { root, saved }).collect();
        let selected_ix = selected.and_then(|n| drafts.iter().position(|d| d.saved.name == n)).or((!drafts.is_empty()).then_some(0));
        let mut view = RunConfigView { applied: drafts.clone(), drafts, selected: selected_ix, roots, modules, devices, name, activity, flags, gradle_run, main_class, vm_options, working_directory, environment, arguments, junit_package, junit_args, junit_class, junit_method, before_selected: None, _subscriptions };
        view.load_fields(window, cx);
        view
    });
    let focus = view.read(cx).name.clone();
    let on_saved: OnSaved = std::rc::Rc::new(on_saved);
    window.open_dialog(cx, move |dialog, _, cx| {
        let (view_ok, on_ok) = (view.clone(), on_saved.clone());
        dialog.title("Run/Debug Configurations").w(px(760.)).child(view.clone()).footer(footer(&view, &on_saved, cx)).on_ok(move |_, window, cx| {
            if !view_ok.update(cx, |v, cx| v.save(cx)) {
                return false;
            }
            let picked = view_ok.read(cx).picked();
            on_ok(picked, false, window, cx);
            true
        })
    });
    dialogs::focus_input(&focus, window, cx);
}
