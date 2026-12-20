//! IntelliJ's `AutomaticRenamingDialog` for a class rename's variables
//! (`AutomaticVariableRenamer`: "Rename Variables with the Following
//! Names to:") or tests (`TestsRenamer`), a row for each one named after
//! the class (unchecked,
//! as `isSelectedByDefault`), its name and the suggested new one, which
//! can be edited; Select all / Unselect all.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::{
    Sizable as _, WindowExt as _, h_flex,
    button::Button,
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::domain::rename::check_name;
use crate::theme::ActivePalette as _;
use crate::ui::dialogs;
use crate::usecase::rename_symbol::RelatedVariable;

/// An automatic renamer's dialog: `getDialogTitle`, `getDialogDescription`
/// and `entityName`.
pub struct Labels {
    pub title: &'static str,
    pub description: &'static str,
    pub entity: &'static str,
    /// Its rows are classes, whose files are renamed with them.
    pub classes: bool,
}

/// `AutomaticVariableRenamer`'s.
pub const VARIABLES: Labels = Labels { title: "Rename Variables", description: "Rename Variables with the Following Names to:", entity: "Variable", classes: false };

/// `AutomaticInheritorRenamer`'s.
pub const INHERITORS: Labels = Labels { title: "Rename Inheritors", description: "Rename Inheritors with the Following Names to:", entity: "Inheritor", classes: true };

/// `AutomaticTestRenamerFactory.TestsRenamer`'s.
pub const TESTS: Labels = Labels { title: "Rename Tests", description: "Rename tests with the following names to:", entity: "Test", classes: true };

struct Row {
    variable: RelatedVariable,
    checked: bool,
    name: Entity<InputState>,
}

pub struct RenameVariablesView {
    rows: Vec<Row>,
    /// The class's file's extension, for the names' validity.
    extension: String,
    labels: &'static Labels,
    _subscriptions: Vec<Subscription>,
}

impl RenameVariablesView {
    /// The checked rows' variables and new names, or the first invalid
    /// name (`automatic.renaming.dialog.identifier.invalid.error`).
    fn chosen(&self, cx: &App) -> Result<Vec<(RelatedVariable, String)>, String> {
        let mut out = Vec::new();
        for row in self.rows.iter().filter(|r| r.checked) {
            let name = row.name.read(cx).value().trim().to_owned();
            if check_name(&self.extension, &name).is_err() {
                return Err(format!("Identifier '{name}' is invalid"));
            }
            out.push((row.variable.clone(), name));
        }
        Ok(out)
    }

    fn select_all(&mut self, checked: bool, cx: &mut Context<Self>) {
        for row in &mut self.rows {
            row.checked = checked;
        }
        cx.notify();
    }
}

impl Render for RenameVariablesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let error = self.chosen(cx).err();
        let header = h_flex()
            .gap_2()
            .px_1()
            .text_xs()
            .text_color(palette.text_secondary)
            .child(div().w(px(20.)))
            .child(div().flex_1().child(format!("{} name", self.labels.entity)))
            .child(div().flex_1().child("Rename to"));
        let mut rows = v_flex().id("rename-variables").max_h(px(280.)).min_h(px(60.)).overflow_y_scroll().p_1().gap_1().border_1().border_color(palette.border).rounded_md();
        for (ix, row) in self.rows.iter().enumerate() {
            let place = format!("{}:{}", row.variable.path.rsplit('/').next().unwrap_or(&row.variable.path), row.variable.variable.line + 1);
            rows = rows.child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(20.)).child(Checkbox::new(SharedString::from(format!("rename-variable-{ix}"))).checked(row.checked).on_change(cx.listener(move |this, v: &bool, _, cx| {
                        this.rows[ix].checked = *v;
                        cx.notify();
                    }))))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            // The name whole; where it is gives way.
                            .child(div().flex_none().text_sm().child(row.variable.variable.name.clone()))
                            .child(div().min_w_0().truncate().text_xs().text_color(palette.text_secondary).child(place)),
                    )
                    .child(div().flex_1().child(Input::new(&row.name).small())),
            );
        }
        v_flex()
            .gap_2()
            .child(div().text_sm().child(self.labels.description))
            .child(header)
            .child(rows)
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().when_some(error, |el, e| el.text_xs().text_color(palette.status_conflict).child(e)))
                    .child(Button::new("select-all").label("Select all").outline().small().on_click(cx.listener(|this, _, _, cx| this.select_all(true, cx))))
                    .child(Button::new("unselect-all").label("Unselect all").outline().small().on_click(cx.listener(|this, _, _, cx| this.select_all(false, cx)))),
            )
    }
}


/// Opens the dialog for `variables`; `on_done` gets the checked ones with
/// their new names when it's confirmed, none when it's cancelled (the class
/// is renamed either way, as IntelliJ's `RenameProcessor` goes on without
/// the renamer).
pub fn open(labels: &'static Labels, variables: Vec<RelatedVariable>, extension: &str, on_done: impl Fn(Vec<(RelatedVariable, String)>, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let extension = extension.to_owned();
    let view = cx.new(|cx| {
        let mut subscriptions = Vec::new();
        let rows = variables
            .into_iter()
            .map(|variable| {
                let name = cx.new(|cx| InputState::new(window, cx).default_value(variable.new_name.clone()));
                subscriptions.push(cx.subscribe(&name, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                }));
                Row { variable, checked: false, name }
            })
            .collect();
        RenameVariablesView { rows, extension, labels, _subscriptions: subscriptions }
    });
    let on_done = Rc::new(on_done);
    let done = Rc::new(Cell::new(false));
    window.open_dialog(cx, move |dialog, _, _| {
        let (view_ok, on_ok, done_ok) = (view.clone(), on_done.clone(), done.clone());
        let (on_close, done_close) = (on_done.clone(), done.clone());
        dialog
            .title(labels.title)
            .w(px(640.))
            .child(view.clone())
            .footer(dialogs::footer("OK"))
            .on_ok(move |_, window, cx| {
                let Ok(chosen) = view_ok.read(cx).chosen(cx) else { return false };
                if !done_ok.replace(true) {
                    on_ok(chosen, window, cx);
                }
                true
            })
            .on_close(move |_, window, cx| {
                if !done_close.replace(true) {
                    on_close(Vec::new(), window, cx);
                }
            })
    });
}
