//! Modal dialogs matching IntelliJ's, one file per area; shared footer and
//! confirm helpers live here.

use std::rc::Rc;

use gpui_kit::component::{
    Disableable as _,
    Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogAction, DialogClose, DialogFooter},
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::{
    App, Entity, InteractiveElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::model::RepoModel;
use crate::theme::ActivePalette as _;

mod branch;
mod push;
mod push_multi;
mod update;
mod stash;
mod merge_rebase;
mod compare;
mod about;

pub use branch::*;
pub use push::*;
pub use update::*;
pub use stash::*;
pub use merge_rebase::*;
pub use compare::*;
pub use about::*;

/// Focuses a dialog's input once the dialog is open (opening it moves focus).
pub fn focus_input(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    let input = input.clone();
    window.defer(cx, move |window, cx| input.update(cx, |state, cx| state.focus(window, cx)));
}

pub fn footer(ok_label: &'static str) -> DialogFooter {
    footer_enabled(ok_label, true)
}

/// A footer whose OK button is greyed out while the input is invalid
/// (IntelliJ's validation disables the default action).
pub fn footer_enabled(ok_label: &'static str, enabled: bool) -> DialogFooter {
    let cancel = DialogClose::new().child(Button::new("cancel").label("Cancel").outline());
    let ok = DialogAction::new().child(Button::new("ok").label(ok_label).primary().disabled(!enabled));
    if CANCEL_LAST { DialogFooter::new().gap_2().child(ok).child(cancel) } else { DialogFooter::new().gap_2().child(cancel).child(ok) }
}

/// IntelliJ's button order: OK, then Cancel on Windows and Linux; Cancel
/// first on macOS.
pub const CANCEL_LAST: bool = !cfg!(target_os = "macos");

/// A footer of buttons only, written in macOS order (Cancel first, the
/// default last), shown in this platform's: Windows and Linux reverse it,
/// as IntelliJ's `DialogWrapper` does.
pub fn in_platform_order(footer: DialogFooter) -> DialogFooter {
    if CANCEL_LAST {
        // Reversed, `flex-start` is the right edge; gpui's `justify_start`
        // is the writing-mode start (left), so set the flex value directly.
        let mut footer = footer.flex_row_reverse();
        footer.style().justify_content = Some(gpui_kit::JustifyContent::FlexStart);
        footer
    } else {
        footer
    }
}

/// Appends the default button and Cancel in this platform's order.
pub fn ok_cancel(footer: DialogFooter, ok: impl gpui_kit::IntoElement, cancel: impl gpui_kit::IntoElement) -> DialogFooter {
    if CANCEL_LAST { footer.child(ok).child(cancel) } else { footer.child(cancel).child(ok) }
}

/// A choice between several actions plus Cancel, like IntelliJ's
/// `Messages.showDialog` with custom buttons. The last option is the default.
pub fn choose(
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
    details: Vec<String>,
    cancel_label: &'static str,
    options: Vec<(&'static str, Rc<dyn Fn(&mut Window, &mut App)>)>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, message) = (title.into(), message.into());
    window.open_dialog(cx, move |dialog, _, cx| {
        let palette = cx.palette().clone();
        let last = options.len().saturating_sub(1);
        let cancel = DialogClose::new().child(Button::new("choose-cancel").label(cancel_label).outline());
        let (mut footer, mut cancel) = if CANCEL_LAST { (DialogFooter::new().gap_2(), Some(cancel)) } else { (DialogFooter::new().gap_2().child(cancel), None) };
        for (ix, (label, run)) in options.iter().enumerate() {
            let run = run.clone();
            // A button with its own click handler isn't closed by DialogClose; close first.
            let button = Button::new(("choose-option", ix)).label(*label).on_click(move |_, window, cx| {
                window.close_dialog(cx);
                run(window, cx)
            });
            footer = footer.child(if ix == last { button.primary() } else { button.outline() });
        }
        if let Some(cancel) = cancel.take() {
            footer = footer.child(cancel);
        }
        // Files or commits the message refers to, one per line.
        let list = v_flex()
            .id("choose-details")
            .max_h(px(200.))
            .overflow_y_scroll()
            .px_2()
            .text_sm()
            .text_color(palette.text_secondary)
            .children(details.iter().map(|line| div().child(line.clone())));
        // Enter presses the default button.
        let default = options.last().map(|(_, run)| run.clone());
        dialog
            .title(title.clone())
            .w(px(520.))
            .child(v_flex().gap_2().child(div().text_sm().child(message.clone())).when(!details.is_empty(), |el| el.child(list)))
            .footer(footer)
            .on_ok(move |_, window, cx| {
                let Some(run) = default.clone() else { return true };
                // Close this one before `run`, which may open another.
                window.defer(cx, move |window, cx| {
                    window.close_dialog(cx);
                    run(window, cx)
                });
                false
            })
    });
}

/// A Yes / No confirmation, like IntelliJ's `Messages.showYesNoDialog`.
pub fn confirm(title: impl Into<SharedString>, message: impl Into<SharedString>, ok_label: &'static str, on_ok: impl Fn(&mut App) + 'static, window: &mut Window, cx: &mut App) {
    let (title, message) = (title.into(), message.into());
    let on_ok = Rc::new(on_ok);
    window.open_dialog(cx, move |dialog, _, _| {
        let on_ok = on_ok.clone();
        dialog
            .title(title.clone())
            .w(px(420.))
            .child(div().text_sm().child(message.clone()))
            .footer(footer(ok_label))
            .on_ok(move |_, _, cx| {
                on_ok(cx);
                true
            })
    });
}

/// File › Exit (and closing the window) with "Confirm before exiting" on:
/// IntelliJ's "Are you sure you want to exit?" with Do not ask again,
/// which turns the setting off.
pub fn confirm_exit(window: &mut Window, cx: &mut App) {
    let ask_again = Rc::new(std::cell::Cell::new(true));
    window.open_dialog(cx, move |dialog, _, _| {
        let (toggle, on_exit) = (ask_again.clone(), ask_again.clone());
        dialog
            .title("Confirm Exit")
            .w(px(420.))
            .child(
                v_flex()
                    .gap_3()
                    .child(div().text_sm().child("Are you sure you want to exit Junction?"))
                    .child(gpui_kit::component::checkbox::Checkbox::new("exit-do-not-ask").label("Do not ask again").checked(!ask_again.get()).on_click(move |checked: &bool, window, _| {
                        toggle.set(!*checked);
                        window.refresh();
                    })),
            )
            .footer(footer("Exit"))
            .on_ok(move |_, _, cx| {
                if !on_exit.get() {
                    crate::settings::Settings::update(cx, |s| s.confirm_exit = false);
                }
                cx.quit();
                true
            })
    });
}

/// Exit, asking first when "Confirm before exiting" is on.
pub fn exit(window: &mut Window, cx: &mut App) {
    if crate::settings::Settings::get(cx).confirm_exit {
        confirm_exit(window, cx);
    } else {
        cx.quit();
    }
}

/// A branch name input with a dropdown of local and remote branches.
pub(super) fn branch_picker(id: &'static str, input: &Entity<InputState>, model: &Entity<RepoModel>, cx: &App) -> impl gpui_kit::IntoElement {
    use gpui_kit::component::{h_flex, menu::{DropdownMenu as _, PopupMenuItem}};
    let refs = model.read(cx).refs().clone();
    let current = refs.current_branch.clone();
    let input_for_menu = input.clone();
    h_flex()
        .gap_1()
        .child(div().flex_1().child(Input::new(input)))
        .child(Button::new(id).outline().small().label("Branches").dropdown_menu(move |mut menu, _, _| {
            for reference in refs.local_branches().chain(refs.remote_branches()) {
                if Some(&reference.name) == current.as_ref() {
                    continue;
                }
                let name = reference.name.clone();
                let input = input_for_menu.clone();
                menu = menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, window, cx| {
                    input.update(cx, |state, cx| state.set_value(name.clone(), window, cx));
                }));
            }
            menu
        }))
}

/// IntelliJ's "Git Root" combo of a multi-root project's dialogs (Merge,
/// Rebase, Pull, Stash, Tag, Reset): picking another root makes it the
/// active one and opens the dialog again for it. `None` with a single root.
pub(crate) fn git_root_row(
    model: &Entity<RepoModel>,
    reopen: fn(Entity<RepoModel>, &mut Window, &mut App),
    cx: &App,
) -> Option<gpui_kit::AnyElement> {
    use gpui_kit::IntoElement as _;
    use gpui_kit::component::{h_flex, menu::{DropdownMenu as _, PopupMenuItem}};
    let m = model.read(cx);
    if !m.is_multi_root() {
        return None;
    }
    let active = m.repository().map(|r| r.root().to_path_buf());
    let roots: Vec<(std::path::PathBuf, String)> = m.roots().iter().map(|r| (r.path.clone(), m.root_label(&r.path))).collect();
    let label = roots.iter().find(|(p, _)| Some(p) == active.as_ref()).map(|(_, l)| l.clone()).unwrap_or_default();
    let secondary = cx.palette().text_secondary;
    let model = model.clone();
    Some(
        h_flex()
            .gap_2()
            .text_sm()
            .child(div().text_color(secondary).child("Git Root:"))
            .child(Button::new("git-root").outline().small().label(label).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
                for (path, label) in &roots {
                    let (path, model) = (path.clone(), model.clone());
                    let checked = Some(&path) == active.as_ref();
                    menu = menu.item(PopupMenuItem::new(label.clone()).checked(checked).on_click(move |_, window, cx| {
                        if checked {
                            return;
                        }
                        model.update(cx, |m, cx| m.switch_root(path.clone(), cx));
                        window.close_dialog(cx);
                        reopen(model.clone(), window, cx);
                    }));
                }
                menu
            }))
            .into_any_element(),
    )
}
