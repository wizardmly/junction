//! The imports a Kotlin or Java file doesn't use, grayed and among the
//! editor's problems, as IntelliJ's `NOT_USED_ELEMENT_ATTRIBUTES` has them.
//! They are found once typing pauses; until then their places follow the
//! edits.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{RopeExt as _, TextDecoration, TextDecorationCollection};
use gpui_kit::{App, Context, HighlightStyle, Task, rgb};

use super::FileEditor;
use crate::domain::diagnostics::{Origin, Problem, Severity};
use crate::domain::imports::{self, ImportStyle};

#[derive(Default)]
pub(super) struct UnusedImports {
    /// Each one's message.
    found: Vec<String>,
    /// One for each of `found`.
    shown: Option<TextDecorationCollection>,
    /// Whether they are grayed now, and for the dark theme.
    drawn: Option<bool>,
    /// Where they are, as last shown.
    pub(super) problems: Vec<Problem>,
    task: Option<Task<()>>,
}

impl FileEditor {
    /// Finds the unused imports of the text as it is now.
    pub(super) fn update_unused_imports(&mut self, typing: bool, cx: &mut Context<Self>) {
        let style = match self.path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("kt" | "kts") => ImportStyle::Kotlin,
            Some("java") => ImportStyle::Java,
            _ => return,
        };
        // Not in another revision or a library's sources.
        if self.read_only() {
            return;
        }
        if self.unused_imports.shown.is_none() {
            self.unused_imports.shown = Some(self.state.update(cx, |e, cx| e.create_decorations_collection(Vec::new(), cx)));
        }
        let text = self.state.read(cx).text().clone();
        self.unused_imports.task = Some(cx.spawn(async move |this, cx| {
            if typing {
                cx.background_executor().timer(super::reference_colors::DELAY).await;
            }
            let found = cx.background_executor().spawn(async move { imports::unused_import_statements(style, &text.to_string()) }).await;
            this.update(cx, |this, cx| this.show_unused_imports(style, found, cx)).ok();
        }));
    }

    fn show_unused_imports(&mut self, style: ImportStyle, found: Vec<(std::ops::Range<usize>, String)>, cx: &mut Context<Self>) {
        let Some(shown) = self.unused_imports.shown.clone() else { return };
        if found.is_empty() && self.unused_imports.found.is_empty() {
            return;
        }
        self.unused_imports.drawn = self.grays(cx);
        let decorations = found.iter().map(|(range, _)| TextDecoration::new(range.clone(), gray(self.unused_imports.drawn))).collect();
        shown.set(decorations, cx);
        self.unused_imports.found = found
            .into_iter()
            .map(|(_, path)| match style {
                ImportStyle::Kotlin => "Unused import directive".to_owned(),
                ImportStyle::Java => format!("Unused import statement '{path}'"),
            })
            .collect();
        let before = std::mem::take(&mut self.unused_imports.problems);
        self.follow_unused_imports(cx);
        if self.unused_imports.problems != before {
            self.show_problems(cx);
        }
    }

    /// Reads where they are now, before the problems are shown.
    pub(super) fn follow_unused_imports(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.unused_imports.shown.clone() else { return };
        let ranges = shown.get_ranges(cx);
        // One was deleted: they are being found again.
        if ranges.len() != self.unused_imports.found.len() {
            self.unused_imports.problems.clear();
            return;
        }
        if self.unused_imports.drawn != self.grays(cx) {
            self.unused_imports.drawn = self.grays(cx);
            shown.set(ranges.iter().map(|range| TextDecoration::new(range.clone(), gray(self.unused_imports.drawn))).collect(), cx);
        }
        let text = self.state.read(cx).text().clone();
        let pos = |offset: usize| {
            let at = text.offset_to_position(offset.min(text.len()));
            crate::domain::diagnostics::Pos::new(at.line, at.character)
        };
        self.unused_imports.problems = ranges
            .into_iter()
            .zip(&self.unused_imports.found)
            .map(|(range, message)| Problem { start: pos(range.start), end: pos(range.end), severity: Severity::Warning, message: message.clone(), origin: Origin::Unused, fix: None })
            .collect();
    }

    /// The theme they are grayed for, None when they aren't.
    fn grays(&self, cx: &App) -> Option<bool> {
        (self.highlight_level() == crate::settings::HighlightingLevel::AllProblems).then(|| cx.theme().is_dark())
    }
}

/// `NOT_USED_ELEMENT_ATTRIBUTES` of IntelliJ's dark and light schemes.
fn gray(dark: Option<bool>) -> HighlightStyle {
    HighlightStyle { color: dark.map(|dark| rgb(if dark { 0x6f737a } else { 0x808080 }).into()), ..Default::default() }
}
