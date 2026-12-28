//! What a Kotlin or Java file uses that is `@Deprecated`, among the
//! editor's problems: Kotlin's struck through, Java's with a wavy line, as
//! the plugins of IntelliJ have it. Their places follow the edits until
//! they are found again.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Rope, RopeExt as _, TextDecoration, TextDecorationCollection};
use gpui_kit::{App, Context, HighlightStyle, StrikethroughStyle, px, rgb};

use super::FileEditor;
use crate::settings::HighlightingLevel;
use crate::domain::diagnostics::{Origin, Pos, Problem, Severity};
use crate::index::deprecated_uses::DeprecatedUse;

#[derive(Default)]
pub(super) struct DeprecatedUses {
    found: Vec<DeprecatedUse>,
    /// One for each of `found`.
    shown: Option<TextDecorationCollection>,
    /// Whether they are struck through now, and for the dark theme.
    drawn: Option<bool>,
    /// Where they are, as last shown.
    pub(super) problems: Vec<Problem>,
}

impl FileEditor {
    pub(super) fn show_deprecated(&mut self, found: Vec<DeprecatedUse>, cx: &mut Context<Self>) {
        if found.is_empty() && self.deprecated.found.is_empty() {
            return;
        }
        self.deprecated.found = found;
        let decorations = self.deprecated_decorations(cx);
        match &self.deprecated.shown {
            Some(shown) => shown.set(decorations, cx),
            None => self.deprecated.shown = Some(self.state.update(cx, |e, cx| e.create_decorations_collection(decorations, cx))),
        }
        let before = std::mem::take(&mut self.deprecated.problems);
        self.follow_deprecated(cx);
        if self.deprecated.problems != before {
            self.show_problems(cx);
        }
    }

    /// Reads where the uses are now, before the problems are shown.
    pub(super) fn follow_deprecated(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.deprecated.shown.clone() else { return };
        let ranges = shown.get_ranges(cx);
        // One was deleted: they are being found again.
        if ranges.len() != self.deprecated.found.len() {
            self.deprecated.problems.clear();
            return;
        }
        for (one, range) in self.deprecated.found.iter_mut().zip(ranges) {
            one.range = range;
        }
        if self.deprecated.drawn != self.strikes(cx) {
            let decorations = self.deprecated_decorations(cx);
            shown.set(decorations, cx);
        }
        let kotlin = !self.path.ends_with(".java");
        let text = self.state.read(cx).text().clone();
        self.deprecated.problems = self
            .deprecated
            .found
            .iter()
            .map(|one| Problem {
                start: pos(&text, one.range.start),
                end: pos(&text, one.range.end),
                severity: if one.error { Severity::Error } else { Severity::Warning },
                message: one.message.clone(),
                origin: if kotlin && !one.error && !one.overrides { Origin::Deprecated } else { Origin::Inspection },
                fix: None,
            })
            .collect();
    }

    /// The theme they are struck through for, None when they aren't.
    fn strikes(&self, cx: &App) -> Option<bool> {
        (self.highlight_level() == HighlightingLevel::AllProblems).then(|| cx.theme().is_dark())
    }

    fn deprecated_decorations(&mut self, cx: &App) -> Vec<TextDecoration> {
        self.deprecated.drawn = self.strikes(cx);
        // `DEPRECATED_ATTRIBUTES`.
        let struck = self.deprecated.drawn.filter(|_| !self.path.ends_with(".java")).map(|dark| StrikethroughStyle { thickness: px(1.), color: Some(rgb(if dark { 0xbcbec4 } else { 0x404040 }).into()) });
        let style = |one: &DeprecatedUse| HighlightStyle { strikethrough: struck.filter(|_| !one.error && !one.overrides), ..Default::default() };
        self.deprecated.found.iter().map(|one| TextDecoration::new(one.range.clone(), style(one))).collect()
    }
}

/// A position of the editor's text; the column counts characters.
fn pos(text: &Rope, offset: usize) -> Pos {
    let at = text.offset_to_position(offset.min(text.len()));
    Pos::new(at.line, at.character)
}
