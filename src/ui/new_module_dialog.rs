//! Android Studio's New Module wizard: Android Library or Java or Kotlin
//! Library, then its name, package and minimum SDK. Finish writes the module
//! into the project, syncs it and opens its first file.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::domain::new_module::{self as nm, ModuleKind, NewModule, Project};
use crate::domain::new_project::MIN_SDKS;
use crate::infra::project_files::DiskFiles;
use crate::infra::project_writer::DiskProjectWriter;
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::dialogs;
use crate::ui::new_project_dialog::sdk_label;
use crate::usecase::create_module;

/// What to do with the files written, and the one to show.
pub type Created = Rc<dyn Fn(Vec<String>, String, &mut Window, &mut App)>;

struct Wizard {
    root: PathBuf,
    project: Project,
    kind: ModuleKind,
    name: Entity<InputState>,
    package: Entity<InputState>,
    class_name: Entity<InputState>,
    /// Name and package follow the kind and name until edited.
    name_edited: bool,
    package_edited: bool,
    min_sdk: u32,
    /// Why the last Finish failed.
    failure: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl Wizard {
    fn new(root: PathBuf, project: Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let kind = ModuleKind::default();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(kind.default_name()));
        let package = cx.new(|cx| InputState::new(window, cx).default_value(nm::default_package(kind.default_name())));
        let class_name = cx.new(|cx| InputState::new(window, cx).default_value("MyClass"));
        let subscriptions = vec![
            cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name_edited = true;
                    this.name_changed(window, cx);
                }
            }),
            cx.subscribe(&package, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.package_edited = true;
                    this.changed(cx);
                }
            }),
            cx.subscribe(&class_name, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.changed(cx);
                }
            }),
        ];
        let min_sdk = nm::app_min_sdk(&project);
        Self { root, project, kind, name, package, class_name, name_edited: false, package_edited: false, min_sdk, failure: None, _subscriptions: subscriptions }
    }

    fn name_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.package_edited {
            let package = nm::default_package(&self.name.read(cx).value());
            self.package.update(cx, |s, cx| s.set_value(package, window, cx));
        }
        self.changed(cx);
    }

    fn choose(&mut self, kind: ModuleKind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        if !self.name_edited {
            self.name.update(cx, |s, cx| s.set_value(kind.default_name(), window, cx));
            self.name_changed(window, cx);
        }
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.failure = None;
        cx.notify();
    }

    fn module(&self, cx: &App) -> NewModule {
        NewModule {
            kind: self.kind,
            name: self.name.read(cx).value().trim().to_owned(),
            package: self.package.read(cx).value().trim().to_owned(),
            class_name: self.class_name.read(cx).value().trim().to_owned(),
            min_sdk: self.min_sdk,
        }
    }

    fn problem(&self, cx: &App) -> Option<String> {
        create_module::problem(&DiskProjectWriter, &self.root, &self.project, &self.module(cx))
    }

    /// The templates on the left, as Android Studio lists them.
    fn templates(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let rows = ModuleKind::ALL.into_iter().map(|kind| {
            div()
                .id(("new-module-kind", kind as usize))
                .px_2()
                .py_1()
                .mr_2()
                .rounded(px(4.))
                .text_sm()
                .cursor_pointer()
                .when(self.kind == kind, |el| el.bg(palette.selection))
                .when(self.kind != kind, |el| el.hover(|el| el.bg(palette.hover)))
                .child(kind.title())
                .on_click(cx.listener(move |this, _, window, cx| this.choose(kind, window, cx)))
        });
        v_flex().w(px(190.)).h_full().flex_none().gap_0p5().border_r_1().border_color(palette.border).children(rows)
    }

    fn form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let android = self.kind == ModuleKind::AndroidLibrary;
        let row = |label: &'static str, field: AnyElement| h_flex().gap_2().child(div().w(px(180.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(field));
        let fixed = |text: &'static str| div().text_sm().text_color(palette.text_secondary).child(text).into_any_element();
        let this = cx.entity().downgrade();
        let current = self.min_sdk;
        let min_sdk = Button::new("new-module-min-sdk").outline().small().label(sdk_label(current)).child(Icon::new(icons::CHEVRON_DOWN).xsmall()).dropdown_menu(move |mut menu, _, _| {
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
        let problem = self.failure.clone().or_else(|| self.problem(cx));
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_3()
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(self.kind.title()))
            .child(row(if android { "Module name" } else { "Library name" }, Input::new(&self.name).small().into_any_element()))
            .child(row("Package name", Input::new(&self.package).small().into_any_element()))
            .when(!android, |el| el.child(row("Class name", Input::new(&self.class_name).small().into_any_element())))
            .child(row("Language", fixed("Kotlin")))
            .when(android, |el| el.child(row("Minimum SDK", h_flex().child(min_sdk).into_any_element())))
            .child(row("Build configuration language", fixed("Kotlin DSL (build.gradle.kts)")))
            .when_some(problem, |el, problem| el.child(div().text_xs().text_color(palette.status_conflict).child(problem)))
    }
}

impl Render for Wizard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex().h(px(320.)).items_start().gap_3().child(self.templates(cx)).child(self.form(cx))
    }
}

/// Writes the module; false (with the reason shown) if it couldn't.
fn finish(wizard: &Entity<Wizard>, created: &Created, window: &mut Window, cx: &mut App) -> bool {
    let (root, module) = {
        let w = wizard.read(cx);
        (w.root.clone(), w.module(cx))
    };
    let files = DiskFiles { root: root.clone(), repository: None };
    match create_module::create(&files, &DiskProjectWriter, &root, &module) {
        Ok(written) => {
            let created = created.clone();
            // Once this dialog is closed.
            window.defer(cx, move |window, cx| created(written, nm::first_file(&module), window, cx));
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

pub fn open(root: PathBuf, created: Created, window: &mut Window, cx: &mut App) {
    let project = match create_module::read_project(&DiskFiles { root: root.clone(), repository: None }) {
        Ok(project) => project,
        Err(error) => return window.push_notification(Notification::warning(error).title("New Module"), cx),
    };
    let wizard = cx.new(|cx| Wizard::new(root, project, window, cx));
    dialogs::focus_input(&wizard.read(cx).name.clone(), window, cx);
    window.open_dialog(cx, move |dialog, _, cx| {
        let (enter, done) = (wizard.clone(), wizard.clone());
        let (on_ok, on_finish) = (created.clone(), created.clone());
        let valid = wizard.read(cx).problem(cx).is_none();
        dialog
            .title("New Module")
            .w(px(760.))
            .child(wizard.clone())
            .footer(
                DialogFooter::new().gap_2().child(DialogClose::new().child(Button::new("new-module-cancel").label("Cancel").outline())).child(Button::new("new-module-finish").label("Finish").primary().disabled(!valid).on_click(move |_, window, cx| {
                    if finish(&done, &on_finish, window, cx) {
                        window.close_dialog(cx);
                    }
                })),
            )
            .on_ok(move |_, window, cx| finish(&enter, &on_ok, window, cx))
    });
}
