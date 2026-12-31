//! The imports, local variables and private members a Kotlin or Java file
//! doesn't use (`index/unused_declarations.rs`), grayed and among the
//! editor's problems, as IntelliJ's `NOT_USED_ELEMENT_ATTRIBUTES` has them.
//! They are found once typing pauses; until then their places follow the
//! edits.

use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{RopeExt as _, TextDecoration, TextDecorationCollection};
use gpui_kit::{App, Context, HighlightStyle, Task, rgb};

use super::FileEditor;
use crate::domain::diagnostics::{Origin, Problem, Severity};
use crate::domain::imports::{self, ImportStyle};
use crate::index::lang::Lang;

#[derive(Default)]
pub(super) struct Unused {
    /// Each one's message and whether it is an import.
    found: Vec<(String, Origin)>,
    /// One for each of `found`.
    shown: Option<TextDecorationCollection>,
    /// Whether they are grayed now, and for the dark theme.
    drawn: Option<bool>,
    /// Where they are, as last shown.
    pub(super) problems: Vec<Problem>,
    task: Option<Task<()>>,
}

impl FileEditor {
    /// Finds what is unused in the text as it is now.
    pub(super) fn update_unused(&mut self, typing: bool, cx: &mut Context<Self>) {
        let (lang, style) = match self.path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("kt" | "kts") => (Lang::Kotlin, ImportStyle::Kotlin),
            Some("java") => (Lang::Java, ImportStyle::Java),
            _ => return,
        };
        // Not in another revision or a library's sources.
        if self.read_only() {
            return;
        }
        if self.unused.shown.is_none() {
            self.unused.shown = Some(self.state.update(cx, |e, cx| e.create_decorations_collection(Vec::new(), cx)));
        }
        let text = self.state.read(cx).text().clone();
        self.unused.task = Some(cx.spawn(async move |this, cx| {
            if typing {
                cx.background_executor().timer(super::reference_colors::DELAY).await;
            }
            let found = cx.background_executor().spawn(async move { find(lang, style, &text.to_string()) }).await;
            this.update(cx, |this, cx| this.show_unused(found, cx)).ok();
        }));
    }

    fn show_unused(&mut self, found: Vec<(Range<usize>, String, Origin)>, cx: &mut Context<Self>) {
        let Some(shown) = self.unused.shown.clone() else { return };
        if found.is_empty() && self.unused.found.is_empty() {
            return;
        }
        self.unused.drawn = self.grays(cx);
        let decorations = found.iter().map(|(range, ..)| TextDecoration::new(range.clone(), gray(self.unused.drawn))).collect();
        shown.set(decorations, cx);
        self.unused.found = found.into_iter().map(|(_, message, origin)| (message, origin)).collect();
        let before = std::mem::take(&mut self.unused.problems);
        self.follow_unused(cx);
        if self.unused.problems != before {
            self.show_problems(cx);
        }
    }

    /// Reads where they are now, before the problems are shown.
    pub(super) fn follow_unused(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.unused.shown.clone() else { return };
        let ranges = shown.get_ranges(cx);
        // One was deleted: they are being found again.
        if ranges.len() != self.unused.found.len() {
            self.unused.problems.clear();
            return;
        }
        if self.unused.drawn != self.grays(cx) {
            self.unused.drawn = self.grays(cx);
            shown.set(ranges.iter().map(|range| TextDecoration::new(range.clone(), gray(self.unused.drawn))).collect(), cx);
        }
        let text = self.state.read(cx).text().clone();
        let pos = |offset: usize| {
            let at = text.offset_to_position(offset.min(text.len()));
            crate::domain::diagnostics::Pos::new(at.line, at.character)
        };
        self.unused.problems = ranges
            .into_iter()
            .zip(&self.unused.found)
            .map(|(range, (message, origin))| Problem { start: pos(range.start), end: pos(range.end), severity: Severity::Warning, message: message.clone(), origin: *origin, fix: None })
            .collect();
    }

    /// "Safe delete 'name'" for an unused declaration Safe Delete takes.
    pub(super) fn safe_delete_unused(&self, text: &str, problem: &Problem) -> Option<(Range<usize>, super::fixes::Choice)> {
        let range = super::fixes::offset_of(text, problem.start)..super::fixes::offset_of(text, problem.end);
        let lang = Lang::from_path(&self.path)?;
        let decl = crate::index::safe_delete::declaration_at(lang, text, range.start)?;
        Some((range, super::fixes::Choice::SafeDeleteUnused(decl.name)))
    }

    /// The theme they are grayed for, None when they aren't.
    fn grays(&self, cx: &App) -> Option<bool> {
        (self.highlight_level() == crate::settings::HighlightingLevel::AllProblems).then(|| cx.theme().is_dark())
    }
}

/// What is unused in `text`, in order: where, IntelliJ's message and which.
fn find(lang: Lang, style: ImportStyle, text: &str) -> Vec<(Range<usize>, String, Origin)> {
    let imports = imports::unused_import_statements(style, text).into_iter().map(|(range, path)| {
        let message = match style {
            ImportStyle::Kotlin => "Unused import directive".to_owned(),
            ImportStyle::Java => format!("Unused import statement '{path}'"),
        };
        (range, message, Origin::UnusedImport)
    });
    let declarations = crate::index::unused_declarations::unused_declarations(lang, text).into_iter().map(|u| (u.name, u.message, Origin::UnusedDeclaration));
    imports.chain(declarations).collect()
}

/// `NOT_USED_ELEMENT_ATTRIBUTES` of IntelliJ's dark and light schemes.
fn gray(dark: Option<bool>) -> HighlightStyle {
    HighlightStyle { color: dark.map(|dark| rgb(if dark { 0x6f737a } else { 0x808080 }).into()), ..Default::default() }
}
