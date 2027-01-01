//! Android Studio's New Project wizard: the template, then its name, package,
//! folder and minimum SDK. Finish writes the project, opens it on
//! `MainActivity.kt` and syncs it.

use std::path::PathBuf;

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::domain::editor_session::{EditorSession, SessionStore as _, SessionTab};
use crate::domain::new_project::{self as np, NewProject, Template, MIN_SDKS};
use crate::infra::editor_session_store::JsonSessions;
use crate::infra::project_writer::DiskProjectWriter;
use crate::model::RepoModel;
use crate::theme::ActivePalette as _;
use crate::ui::sync_service::SyncService;
use crate::ui::{as_icons as icons, dialogs};
use crate::usecase::create_project;

const DEFAULT_NAME: &str = "My Application";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Template,
    Configure,
}

struct Wizard {
    step: Step,
    template: Template,
    name: Entity<InputState>,
    package: Entity<InputState>,
    location: Entity<InputState>,
    /// Where new projects go; the location follows the name under it.
    parent: PathBuf,
    /// Package and location follow the name until edited.
    package_edited: bool,
    location_edited: bool,
    min_sdk: u32,
    /// Why the last Finish failed.
    failure: Option<String>,
    _subscriptions: Vec<Subscription>,
}

/// Android Studio's `~/AndroidStudioProjects`.
fn default_parent() -> PathBuf {
    crate::android::sdk::home().unwrap_or_else(|| PathBuf::from(".")).join("AndroidStudioProjects")
}

/// What is typed, with `~` for the home folder and no trailing separator.
fn typed_path(text: &str) -> PathBuf {
    let text = text.trim();
    let path = match text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\")) {
        Some(rest) => crate::android::sdk::home().map_or_else(|| PathBuf::from(text), |home| home.join(rest)),
        None => PathBuf::from(text),
    };
    path.components().collect()
}

pub(crate) fn sdk_label(api: u32) -> String {
    let name = MIN_SDKS.iter().find(|(level, _)| *level == api).map_or("", |(_, name)| name);
    format!("API {api} (\"{name}\")")
}

impl Wizard {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let parent = default_parent();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(DEFAULT_NAME));
        let package = cx.new(|cx| InputState::new(window, cx).default_value(np::default_package(DEFAULT_NAME)));
        let location = cx.new(|cx| InputState::new(window, cx).default_value(parent.join(np::folder_name(DEFAULT_NAME)).display().to_string()));
        let subscriptions = vec![
            cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name_changed(window, cx);
                }
            }),
            cx.subscribe(&package, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.package_edited = true;
                    this.changed(cx);
                }
            }),
            cx.subscribe(&location, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.location_edited = true;
                    this.changed(cx);
                }
            }),
        ];
        Self {
            step: Step::Template,
            template: Template::default(),
            name,
            package,
            location,
            parent,
            package_edited: false,
            location_edited: false,
            min_sdk: MIN_SDKS[0].0,
            failure: None,
            _subscriptions: subscriptions,
        }
    }

    fn name_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().to_string();
        if !self.package_edited {
            let package = np::default_package(&name);
            self.package.update(cx, |s, cx| s.set_value(package, window, cx));
        }
        if !self.location_edited {
            let location = self.parent.join(np::folder_name(&name)).display().to_string();
            self.location.update(cx, |s, cx| s.set_value(location, window, cx));
        }
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.failure = None;
        cx.notify();
    }

    fn project(&self, cx: &App) -> NewProject {
        NewProject {
            template: self.template,
            name: self.name.read(cx).value().trim().to_owned(),
            package: self.package.read(cx).value().trim().to_owned(),
            location: typed_path(&self.location.read(cx).value()),
            min_sdk: self.min_sdk,
        }
    }

    fn problem(&self, cx: &App) -> Option<String> {
        create_project::problem(&DiskProjectWriter, &self.project(cx))
    }

    fn go(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        if step == Step::Configure {
            dialogs::focus_input(&self.name, window, cx);
        }
        cx.notify();
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Save location".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else { return };
            let Some(parent) = paths.into_iter().next() else { return };
            this.update_in(cx, |this, window, cx| {
                let folder = np::folder_name(&this.name.read(cx).value());
                let location = parent.join(folder).display().to_string();
                this.parent = parent;
                this.location.update(cx, |s, cx| s.set_value(location, window, cx));
                this.changed(cx);
            })
            .ok();
        })
        .detach();
    }

    fn template_card(&self, template: Template, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let selected = self.template == template;
        // The phone the template's screen would show.
        let phone = v_flex()
            .w(px(84.))
            .h(px(150.))
            .rounded(px(8.))
            .border_1()
            .border_color(palette.border)
            .overflow_hidden()
            .when(template == Template::EmptyActivity, |el| el.child(div().h(px(10.)).bg(palette.selection)).child(div().p_1().text_xs().child("Hello Android!")));
        v_flex()
            .id(("new-project-template", template as usize))
            .w(px(190.))
            .p_2()
            .gap_2()
            .items_center()
            .rounded(px(6.))
            .border_2()
            .border_color(if selected { palette.accent } else { palette.border })
            .cursor_pointer()
            .hover(|el| el.bg(palette.hover))
            .child(phone)
            .child(div().text_sm().child(template.title()))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.template = template;
                if event.click_count() >= 2 {
                    this.go(Step::Configure, window, cx);
                }
                cx.notify();
            }))
    }

    fn templates_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let cards: Vec<_> = Template::ALL.into_iter().map(|t| self.template_card(t, cx).into_any_element()).collect();
        h_flex()
            .size_full()
            .items_start()
            .gap_3()
            .child(
                v_flex()
                    .w(px(150.))
                    .h_full()
                    .flex_none()
                    .border_r_1()
                    .border_color(palette.border)
                    .child(div().px_2().py_1().mr_2().rounded(px(4.)).bg(palette.selection).text_sm().child("Phone and Tablet")),
            )
            .child(v_flex().flex_1().gap_3().child(h_flex().gap_3().children(cards)).child(div().text_sm().text_color(palette.text_secondary).child(self.template.description())))
    }

    fn configure_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let row = |label: &'static str, field: AnyElement| h_flex().gap_2().child(div().w(px(180.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(field));
        let fixed = |text: &'static str| div().text_sm().text_color(palette.text_secondary).child(text).into_any_element();
        let this = cx.entity().downgrade();
        let current = self.min_sdk;
        let min_sdk = Button::new("new-project-min-sdk").outline().small().label(sdk_label(current)).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu(move |mut menu, _, _| {
            for &(api, _) in MIN_SDKS {
                let this = this.clone();
                menu = menu.item(PopupMenuItem::new(sdk_label(api)).checked(api == current).on_click(move |_, _, cx| {
                    this.update(cx, |w, cx| {
                        w.min_sdk = api;
                        w.changed(cx);
                    })
                    .ok();
                }));
            }
            menu.scrollable(true).max_h(px(280.))
        });
        let location = h_flex()
            .gap_2()
            .child(div().flex_1().child(Input::new(&self.location).small()))
            .child(Button::new("new-project-browse").small().label("…").on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))));
        let problem = self.failure.clone().or_else(|| self.problem(cx));
        v_flex()
            .size_full()
            .gap_3()
            .child(v_flex().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(self.template.title())).child(div().text_sm().text_color(palette.text_secondary).child(self.template.description())))
            .child(row("Name", Input::new(&self.name).small().into_any_element()))
            .child(row("Package name", Input::new(&self.package).small().into_any_element()))
            .child(row("Save location", location.into_any_element()))
            .child(row("Language", fixed("Kotlin")))
            .child(row("Minimum SDK", h_flex().child(min_sdk).into_any_element()))
            .child(row("Build configuration language", fixed("Kotlin DSL (build.gradle.kts)")))
            .when_some(problem, |el, problem| el.child(div().text_xs().text_color(palette.status_conflict).child(problem)))
    }
}

impl Render for Wizard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.step {
            Step::Template => self.templates_page(cx).into_any_element(),
            Step::Configure => self.configure_page(cx).into_any_element(),
        };
        div().h(px(380.)).child(page)
    }
}

/// Writes the project and opens it; false (with the reason shown) if it
/// couldn't be written.
fn finish(wizard: &Entity<Wizard>, model: &Entity<RepoModel>, window: &mut Window, cx: &mut App) -> bool {
    let project = wizard.read(cx).project(cx);
    let sdk = crate::android::sdk::locate(None);
    match create_project::create(&DiskProjectWriter, &project, sdk.as_deref()) {
        Ok(first) => {
            // The new project opens on its activity.
            if let Some(path) = first {
                let tab = SessionTab { path: path.clone(), line: 0, col: 0, pinned: false, revision: None };
                JsonSessions.save(&project.location, &EditorSession { tabs: vec![tab], active: Some(path), ..Default::default() });
            }
            let sync = SyncService::global(cx);
            sync.update(cx, |s, _| s.sync_when_opened(project.location.clone()));
            let model = model.clone();
            // Once this dialog is closed: with a project open it asks where.
            window.defer(cx, move |window, cx| crate::ui::clone_dialog::open_cloned(model, project.location, window, cx));
            true
        }
        Err(error) => {
            wizard.update(cx, |w, cx| {
                w.failure = Some(error);
                cx.notify();
            });
            false
        }
    }
}

fn footer(wizard: &Entity<Wizard>, model: &Entity<RepoModel>, cx: &App) -> DialogFooter {
    let (step, valid) = {
        let w = wizard.read(cx);
        (w.step, w.step == Step::Configure && w.problem(cx).is_none())
    };
    let (back, next, done, model) = (wizard.clone(), wizard.clone(), wizard.clone(), model.clone());
    DialogFooter::new()
        .gap_2()
        .child(DialogClose::new().child(Button::new("new-project-cancel").label("Cancel").outline()))
        .child(Button::new("new-project-previous").label("Previous").outline().disabled(step == Step::Template).on_click(move |_, window, cx| back.update(cx, |w, cx| w.go(Step::Template, window, cx))))
        .child(
            Button::new("new-project-next")
                .label("Next")
                .when(step == Step::Template, |b| b.primary())
                .when(step != Step::Template, |b| b.outline())
                .disabled(step != Step::Template)
                .on_click(move |_, window, cx| next.update(cx, |w, cx| w.go(Step::Configure, window, cx))),
        )
        .child(
            Button::new("new-project-finish")
                .label("Finish")
                .when(step == Step::Configure, |b| b.primary())
                .when(step != Step::Configure, |b| b.outline())
                .disabled(!valid)
                .on_click(move |_, window, cx| {
                    if finish(&done, &model, window, cx) {
                        window.close_dialog(cx);
                    }
                }),
        )
}

pub fn open(model: Entity<RepoModel>, window: &mut Window, cx: &mut App) {
    let wizard = cx.new(|cx| Wizard::new(window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let (enter, on_ok) = (wizard.clone(), model.clone());
        dialog
            .title("New Project")
            .w(px(720.))
            .child(wizard.clone())
            .footer(footer(&wizard, &model, cx))
            // Enter is the default button: Next, then Finish.
            .on_ok(move |_, window, cx| {
                if enter.read(cx).step == Step::Template {
                    enter.update(cx, |w, cx| w.go(Step::Configure, window, cx));
                    return false;
                }
                finish(&enter, &on_ok, window, cx)
            })
    });
}
