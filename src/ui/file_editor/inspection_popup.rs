//! IntelliJ's popup on the editor's inspection widget (`TrafficLightPopup`):
//! hovering the widget shows what was found ("1 error, 2 warnings", "No
//! problems found") and, below, "Highlight: All Problems" to pick the
//! file's highlighting level: None, Syntax or All Problems
//! (`TrafficLightRenderer.getAvailableLevels`). The mouse can move into it.
//! The level holds for the file until Junction quits.
//!
//! The ⋮ at the top right opens IntelliJ's menu (`TrafficLightPopup.MenuAction`:
//! the controller's actions, then Compact View), here inside the popup so
//! the mouse stays in it: 'Next Error' Action (F2) Goes Through › Problems
//! with Highest Priority / All Problems, Show Auto-Import Tooltip (for the
//! file, until Junction quits) and Compact View (the widget shows one icon).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, px,
};

use super::FileEditor;
use crate::domain::diagnostics::{Origin, Problem};
use crate::settings::HighlightingLevel;
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;

/// The levels offered, in IntelliJ's order.
pub const LEVELS: [HighlightingLevel; 3] = [HighlightingLevel::None, HighlightingLevel::Syntax, HighlightingLevel::AllProblems];

/// IntelliJ's description of each level (`iw.level.*.description`).
pub fn description(level: HighlightingLevel) -> &'static str {
    match level {
        HighlightingLevel::None => "No highlighting",
        HighlightingLevel::Syntax => "Syntax errors only, no inspections",
        HighlightingLevel::AllProblems => "All Problems including annotators, inspections, external linters etc.",
    }
}

fn levels() -> &'static Mutex<HashMap<PathBuf, HighlightingLevel>> {
    static LEVELS: std::sync::OnceLock<Mutex<HashMap<PathBuf, HighlightingLevel>>> = std::sync::OnceLock::new();
    LEVELS.get_or_init(Default::default)
}

/// The highlighting level of the file at `path` (All Problems unless
/// changed).
pub fn level_of(path: &Path) -> HighlightingLevel {
    levels().lock().ok().and_then(|l| l.get(path).copied()).unwrap_or_default()
}

fn set_level_of(path: PathBuf, level: HighlightingLevel) {
    if let Ok(mut l) = levels().lock() {
        if level == HighlightingLevel::AllProblems {
            l.remove(&path);
        } else {
            l.insert(path, level);
        }
    }
}

/// The problems shown at `level`: none, only the syntax errors, or all.
pub fn shown_at(level: HighlightingLevel, problems: Vec<Problem>, syntax: &[Problem]) -> Vec<Problem> {
    match level {
        HighlightingLevel::None => Vec::new(),
        HighlightingLevel::Syntax => syntax.iter().filter(|p| p.origin == Origin::Syntax).cloned().collect(),
        HighlightingLevel::AllProblems => problems,
    }
}

/// "1 error, 2 warnings", as IntelliJ's status items read.
pub fn summary(errors: usize, warnings: usize) -> String {
    [(errors, "error"), (warnings, "warning")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}{}", if *n == 1 { "" } else { "s" }))
        .collect::<Vec<_>>()
        .join(", ")
}

impl FileEditor {
    pub fn highlight_level(&self) -> HighlightingLevel {
        level_of(&self.absolute_path())
    }

    pub(super) fn set_highlight_level(&mut self, level: HighlightingLevel, cx: &mut Context<Self>) {
        set_level_of(self.absolute_path(), level);
        self.show_problems(cx);
    }

    /// The errors and warnings shown.
    pub fn problem_counts(&self) -> (usize, usize) {
        let problems = self.problems();
        let errors = problems.iter().filter(|p| p.severity == crate::domain::diagnostics::Severity::Error).count();
        (errors, problems.len() - errors)
    }
}

pub struct InspectionPopup {
    editor: WeakEntity<FileEditor>,
    errors: usize,
    warnings: usize,
    level: HighlightingLevel,
    /// The level list is open.
    choosing: bool,
    /// The ⋮ menu is open.
    menu: bool,
    /// Its 'Next Error' Action Goes Through group is open.
    next_error: bool,
}

impl InspectionPopup {
    pub fn new(editor: WeakEntity<FileEditor>, errors: usize, warnings: usize, level: HighlightingLevel) -> Self {
        Self { editor, errors, warnings, level, choosing: false, menu: false, next_error: false }
    }

    fn pick(&mut self, level: HighlightingLevel, cx: &mut Context<Self>) {
        self.choosing = false;
        if level != self.level {
            self.level = level;
            if let Some(editor) = self.editor.upgrade() {
                editor.update(cx, |editor, cx| editor.set_highlight_level(level, cx));
                let counts = editor.read(cx).problem_counts();
                (self.errors, self.warnings) = counts;
            }
        }
        cx.notify();
    }
}

/// The label of the 'Next Error' group, with F2 as IntelliJ adds the
/// action's shortcut (`popup.title.next.error.action.0.goes.through`).
pub const NEXT_ERROR_GROUP: &str = "'Next Error' Action (F2) Goes Through";

impl InspectionPopup {
    fn menu_item(id: &'static str, checked: bool, label: &'static str, enabled: bool, cx: &App) -> gpui_kit::Stateful<gpui_kit::Div> {
        let palette = cx.palette();
        h_flex()
            .id(id)
            .px(px(10.))
            .py_0p5()
            .gap_2()
            .when(enabled, |el| el.cursor_pointer().hover(|s| s.bg(palette.hover)))
            .when(!enabled, |el| el.text_color(palette.text_secondary))
            .child(div().w(px(14.)).flex_none().when(checked, |el| el.child(Icon::new(icons::CHECKED).xsmall())))
            .child(div().flex_1().child(label))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    /// The ⋮ menu's rows.
    fn render_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.palette().clone();
        let errors_first = crate::settings::Settings::get(cx).diff.next_error_errors_first;
        let compact = !crate::settings::Settings::get(cx).diff.show_inspection_widget;
        let editor = self.editor.upgrade();
        let imports_available = editor.as_ref().is_some_and(|e| e.read(cx).import_hints_available());
        let imports = imports_available && editor.as_ref().is_some_and(|e| super::import_hint::hints_enabled(&e.read(cx).absolute_path()));
        let go_through = |errors: bool| {
            move |_: &mut Self, _: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                crate::settings::Settings::update(cx, |s| s.diff.next_error_errors_first = errors);
            }
        };
        v_flex()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .id("inspection-menu-next-error")
                    .px(px(10.))
                    .py_0p5()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|s| s.bg(palette.hover))
                    .child(div().w(px(14.)).flex_none())
                    .child(div().flex_1().child(NEXT_ERROR_GROUP))
                    .child(Icon::new(if self.next_error { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }).xsmall())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.next_error = !this.next_error;
                        cx.notify();
                    })),
            )
            .when(self.next_error, |el| {
                el.child(Self::menu_item("inspection-menu-errors-first", errors_first, "Problems with Highest Priority", true, cx).pl(px(24.)).on_click(cx.listener(go_through(true))))
                    .child(Self::menu_item("inspection-menu-all-problems", !errors_first, "All Problems", true, cx).pl(px(24.)).on_click(cx.listener(go_through(false))))
            })
            .child(div().my_1().h(px(1.)).bg(cx.theme().border))
            .child(Self::menu_item("inspection-menu-import-tooltip", imports, "Show Auto-Import Tooltip", imports_available, cx).when(imports_available, |el| {
                el.on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(editor) = this.editor.upgrade() {
                        editor.update(cx, |editor, cx| editor.set_import_hints_enabled(!imports, cx));
                    }
                    cx.notify();
                }))
            }))
            .child(Self::menu_item("inspection-menu-compact", compact, "Compact View", true, cx).on_click(cx.listener(move |_, _, _, cx| {
                crate::settings::Settings::update(cx, |s| s.diff.show_inspection_widget = compact);
            })))
    }
}

impl Render for InspectionPopup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let theme = cx.theme().clone();
        let (title, details) = match (self.level, self.errors + self.warnings) {
            (HighlightingLevel::None, _) => ("No analysis has been performed".to_owned(), Some("Highlighting disabled")),
            (_, 0) => ("No problems found".to_owned(), None),
            _ => (summary(self.errors, self.warnings), None),
        };
        let current = self.level;
        let list = self.choosing.then(|| {
            v_flex().py_1().children(LEVELS.into_iter().map(|level| {
                h_flex()
                    .id(("inspection-level", level as usize))
                    .px(px(10.))
                    .py_0p5()
                    .gap_2()
                    .items_start()
                    .cursor_pointer()
                    .hover(|s| s.bg(palette.hover))
                    .child(div().w(px(14.)).flex_none().when(level == current, |el| el.child(Icon::new(icons::CHECKED).xsmall())))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().when(level == current, |el| el.font_weight(FontWeight::SEMIBOLD)).child(level.label()))
                            .child(div().text_xs().text_color(palette.text_secondary).child(description(level))),
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(level, cx)))
            }))
        });
        div().pt_1().child(
            v_flex()
                .id("inspection-popup")
                .w(px(296.))
                .font_family(theme.font_family.clone())
                .text_sm()
                .bg(theme.tokens.popover)
                .text_color(theme.popover_foreground)
                .border_1()
                .border_color(theme.border)
                .rounded(theme.radius)
                .shadow_md()
                .overflow_hidden()
                .child(
                    h_flex()
                        .items_start()
                        .child(v_flex().flex_1().min_w_0().p(px(10.)).gap_1().child(title).children(details.map(|d| div().text_color(palette.text_secondary).child(d))))
                        .child(
                            div()
                                .id("inspection-menu-button")
                                .mt(px(6.))
                                .mr(px(6.))
                                .p_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .hover(|s| s.bg(palette.hover))
                                .when(self.menu, |el| el.bg(palette.hover))
                                .child(Icon::new(icons::MORE_VERTICAL).small())
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.menu = !this.menu;
                                    cx.notify();
                                })),
                        ),
                )
                .children(self.menu.then(|| self.render_menu(cx)))
                // IntelliJ's lower panel, on the tooltip action background.
                .child(
                    h_flex()
                        .px(px(10.))
                        .py_1()
                        .gap_1()
                        .bg(palette.hover)
                        .child("Highlight:")
                        .child(
                            h_flex()
                                .id("inspection-level-link")
                                .gap_0p5()
                                .text_color(palette.link)
                                .cursor_pointer()
                                .child(current.label())
                                .child(Icon::new(if self.choosing { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }).xsmall().text_color(palette.link))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.choosing = !this.choosing;
                                    cx.notify();
                                })),
                        ),
                )
                .children(list),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diagnostics::{Pos, Severity};

    fn problem(origin: Origin) -> Problem {
        Problem { start: Pos::new(0, 0), end: Pos::new(0, 1), severity: Severity::Error, message: String::new(), origin, fix: None }
    }

    #[test]
    fn levels_filter_what_is_shown() {
        let syntax = vec![problem(Origin::Syntax)];
        let all = vec![problem(Origin::Syntax), problem(Origin::Compiler)];
        assert_eq!(shown_at(HighlightingLevel::AllProblems, all.clone(), &syntax).len(), 2);
        assert_eq!(shown_at(HighlightingLevel::Syntax, all.clone(), &syntax).len(), 1);
        assert!(shown_at(HighlightingLevel::None, all, &syntax).is_empty());
    }

    #[test]
    fn levels_are_per_file() {
        let (a, b) = (PathBuf::from("/tmp/level-test/A.kt"), PathBuf::from("/tmp/level-test/B.kt"));
        set_level_of(a.clone(), HighlightingLevel::Syntax);
        assert_eq!(level_of(&a), HighlightingLevel::Syntax);
        assert_eq!(level_of(&b), HighlightingLevel::AllProblems);
        set_level_of(a.clone(), HighlightingLevel::AllProblems);
        assert_eq!(level_of(&a), HighlightingLevel::AllProblems);
        assert_eq!(summary(1, 2), "1 error, 2 warnings");
        assert_eq!(summary(0, 1), "1 warning");
    }
}
