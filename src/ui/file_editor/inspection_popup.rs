//! IntelliJ's popup on the editor's inspection widget (`TrafficLightPopup`):
//! hovering the widget shows what was found ("1 error, 2 warnings", "No
//! problems found") and, below, "Highlight: All Problems" to pick the
//! file's highlighting level: None, Syntax or All Problems
//! (`TrafficLightRenderer.getAvailableLevels`). The mouse can move into it.
//! The level holds for the file until Junction quits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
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
}

impl InspectionPopup {
    pub fn new(editor: WeakEntity<FileEditor>, errors: usize, warnings: usize, level: HighlightingLevel) -> Self {
        Self { editor, errors, warnings, level, choosing: false }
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
                .child(v_flex().p(px(10.)).gap_1().child(title).children(details.map(|d| div().text_color(palette.text_secondary).child(d))))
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
