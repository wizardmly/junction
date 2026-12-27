//! What the version control tool windows say in a project without version
//! control, as IntelliJ's: how to start tracking changes.

use gpui_kit::component::{button::{Button, ButtonVariants as _}, h_flex, v_flex};
use gpui_kit::{App, Entity, IntoElement, ParentElement, Styled, div};

use crate::model::RepoModel;
use crate::theme::ActivePalette as _;

/// "Create Git repository…", a link.
fn create(model: &Entity<RepoModel>) -> impl IntoElement {
    let model = model.clone();
    Button::new("vcs-empty-create")
        .link()
        .label("Create Git repository…")
        .on_click(move |_, _, cx| crate::ui::clone_dialog::init(model.clone(), cx))
}

/// The Commit tool window's text.
pub fn commit(model: &Entity<RepoModel>, _: &App) -> impl IntoElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .text_sm()
        .child(h_flex().gap_1().child("To commit changes,").child(create(model)))
}

/// The Version Control tool window's text.
pub fn tool_window(model: &Entity<RepoModel>, cx: &App) -> impl IntoElement {
    v_flex()
        .size_full()
        .p_4()
        .gap_1()
        .text_sm()
        .child(div().text_color(cx.palette().text_secondary).child("To track changes to code:"))
        .child(h_flex().gap_1().child("—").child(create(model)))
}
