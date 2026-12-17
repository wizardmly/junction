//! Android Studio's Extract Resource dialog (Alt+Enter › Extract string
//! resource on a hardcoded string in a layout): the new string's name and
//! value, the values file, and the `values*` directories it goes in.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    WindowExt as _, h_flex,
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    notification::Notification,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::domain::translations::ResFiles as _;
use crate::infra::res_files::DiskRes;
use crate::theme::ActivePalette as _;
use crate::ui::dialogs;
use crate::usecase::translations as tr;

pub struct ExtractResourceView {
    res: PathBuf,
    name: Entity<InputState>,
    value: Entity<InputState>,
    file: Entity<InputState>,
    /// Each `values*` directory, and whether the string goes in it.
    folders: Vec<(String, bool)>,
    _subscriptions: Vec<Subscription>,
}

impl ExtractResourceView {
    fn files(&self) -> DiskRes {
        DiskRes { res: self.res.clone() }
    }

    fn chosen(&self) -> Vec<String> {
        self.folders.iter().filter(|(_, on)| *on).map(|(f, _)| f.clone()).collect()
    }

    /// What keeps OK from being pressed, as the dialog says it.
    fn error(&self, cx: &App) -> Option<String> {
        let name = self.name.read(cx).value().trim().to_owned();
        if let Err(e) = tr::check_resource_name(&self.files(), &name) {
            return Some(e);
        }
        let file = self.file.read(cx).value().trim().to_owned();
        if !file.ends_with(".xml") || file.contains(['/', '\\']) {
            return Some(format!("{file} is not a values file name"));
        }
        self.chosen().is_empty().then(|| "Choose a directory to create the resource in".to_owned())
    }

    /// Writes the string; its name.
    fn extract(&self, cx: &App) -> Result<String, String> {
        let name = self.name.read(cx).value().trim().to_owned();
        let value = self.value.read(cx).value().to_string();
        let file = self.file.read(cx).value().trim().to_owned();
        tr::extract_string(&self.files(), &self.chosen(), &file, &name, &value)?;
        Ok(name)
    }
}

impl Render for ExtractResourceView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let error = self.error(cx);
        // `app/src/main/res`: the `main` source set.
        let source_set = self.res.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "main".into());
        let row = |label: &'static str, field: gpui_kit::AnyElement| h_flex().gap_2().child(div().w(px(120.)).flex_none().text_sm().child(label)).child(div().flex_1().child(field));
        let mut folders = v_flex().gap_0p5().p_1().max_h(px(160.)).border_1().border_color(palette.border).rounded_md();
        for (ix, (folder, on)) in self.folders.iter().enumerate() {
            folders = folders.child(Checkbox::new(SharedString::from(format!("extract-folder-{ix}"))).label(folder.clone()).checked(*on).on_change(cx.listener(move |this, v: &bool, _, cx| {
                this.folders[ix].1 = *v;
                cx.notify();
            })));
        }
        v_flex()
            .gap_2()
            .child(row("Resource name:", Input::new(&self.name).into_any_element()))
            .child(row("Resource value:", Input::new(&self.value).into_any_element()))
            .child(row("Source set:", div().text_sm().child(source_set).into_any_element()))
            .child(row("File name:", Input::new(&self.file).into_any_element()))
            .child(div().text_sm().child("Create the resource in directories:"))
            .child(folders)
            .when_some(error, |el, e| el.child(div().text_xs().text_color(palette.status_conflict).child(e)))
    }
}

/// Opens the dialog for `value` (the text, entities read) in the `res`
/// folder; OK writes the string and hands its name to `on_ok`.
pub fn open(res: PathBuf, value: String, on_ok: impl Fn(String, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let disk = DiskRes { res: res.clone() };
    let name = tr::unique_name(&disk, &crate::domain::layout_inspections::resource_name(&value));
    let mut folders: Vec<String> = disk.values_files().into_iter().map(|(folder, _)| folder).collect();
    folders.push("values".into());
    folders.sort();
    folders.dedup();
    let folders = folders.into_iter().map(|f| {
        let on = f == "values";
        (f, on)
    });
    let view = cx.new(|cx| {
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let value = cx.new(|cx| InputState::new(window, cx).default_value(value));
        let file = cx.new(|cx| InputState::new(window, cx).default_value("strings.xml"));
        let changed = |_: &mut ExtractResourceView, _, event: &InputEvent, cx: &mut Context<ExtractResourceView>| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        };
        let _subscriptions = vec![cx.subscribe(&name, changed), cx.subscribe(&value, changed), cx.subscribe(&file, changed)];
        ExtractResourceView { res, name, value, file, folders: folders.collect(), _subscriptions }
    });
    let focus = view.read(cx).name.clone();
    let on_ok = Rc::new(on_ok);
    window.open_dialog(cx, move |dialog, _, cx| {
        let ok = view.read(cx).error(cx).is_none();
        let (view_ok, on_ok) = (view.clone(), on_ok.clone());
        dialog.title("Extract Resource").w(px(520.)).child(view.clone()).footer(dialogs::footer_enabled("OK", ok)).on_ok(move |_, window, cx| {
            match view_ok.read(cx).extract(cx) {
                Ok(name) => {
                    on_ok(name, window, cx);
                    true
                }
                Err(e) => {
                    window.push_notification(Notification::error(e), cx);
                    false
                }
            }
        })
    });
    dialogs::focus_input(&focus, window, cx);
}
