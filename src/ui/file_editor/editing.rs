//! IntelliJ's basic editing actions in the editor: Duplicate Line or
//! Selection (Ctrl+D), Comment with Line / Block Comment (Ctrl+/,
//! Ctrl+Shift+/), Move Line Up / Down (Alt+Shift+↑/↓), Extend / Shrink
//! Selection (Ctrl+W, Ctrl+Shift+W), Move Statement Up / Down
//! (Ctrl+Shift+↑/↓), Move Element Left / Right (Ctrl+Alt+Shift+←/→), Join Lines (Ctrl+Shift+J), Start New
//! Line (Shift+Enter), Complete Current Statement (Ctrl+Shift+Enter) and
//! Toggle Case (Ctrl+Shift+U), Fill Paragraph, Sort / Reverse Lines,
//! Transpose (⌃T on macOS). The edits are
//! `domain::line_edit`'s; each is one undoable change. Also the carets of
//! Add Selection for Next Occurrence (Alt+J), Unselect Occurrence
//! (Shift+Alt+J) and Select All Occurrences (Ctrl+Alt+Shift+J).

use std::ops::Range;

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::{Context, KeyBinding, Window, actions};

use super::FileEditor;
use crate::domain::line_edit::{self, Edited};
use crate::domain::word_expand;
use crate::domain::find_word;

actions!(
    editing,
    [ExpandToLevel1, ExpandToLevel2, ExpandToLevel3, ExpandToLevel4, ExpandToLevel5, ExpandAllToLevel1, ExpandAllToLevel2, ExpandAllToLevel3, ExpandAllToLevel4, ExpandAllToLevel5]
);
actions!(editing, [DuplicateLine, CommentLine, CommentBlock, MoveLineUp, MoveLineDown, MoveStatementUp, MoveStatementDown, MoveElementLeft, MoveElementRight, Inline, UnwrapRemove, SafeDelete, CollapseRegion, ExpandRegion, CollapseAllRegions, ExpandAllRegions, CollapseRegionRecursively, ExpandRegionRecursively, ExtendSelection, ShrinkSelection, JoinLines, SplitLine, AddCaretPerSelectedLine, StartNewLine, StartNewLineBefore, CompleteStatement, ToggleCase, ToggleColumnMode, FillParagraph, SortLines, ReverseLines, Transpose, CutLineEnd, PastePlain, PasteFromHistory, ToggleInsertState, CyclicExpandWord, CyclicExpandWordBackward, FindWordAtCaret, FindPrevWordAtCaret, CopyReference, IncreaseFontSizeGlobal, DecreaseFontSizeGlobal, ResetFontSizeGlobal, SelectNextOccurrence, UnselectOccurrence, SelectAllOccurrences]);

/// In the editor's input, over the input's own bindings for these keys.
const INPUT: &str = "FileEditor > Input";

pub fn init(cx: &mut gpui_kit::App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        KeyBinding::new(if mac { "cmd-d" } else { "ctrl-d" }, DuplicateLine, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-/" } else { "ctrl-/" }, CommentLine, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-/" } else { "ctrl-shift-/" }, CommentBlock, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-n" } else { "ctrl-alt-n" }, Inline, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-shift-left" } else { "ctrl-alt-shift-left" }, MoveElementLeft, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-shift-right" } else { "ctrl-alt-shift-right" }, MoveElementRight, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-delete" } else { "ctrl-shift-delete" }, UnwrapRemove, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-delete" } else { "alt-delete" }, SafeDelete, Some(INPUT)),
        // Folding: Ctrl+- / Ctrl+=, with Shift for all (Shift+= arrives as
        // `+`, Shift+- as `_` on most layouts).
        KeyBinding::new(if mac { "cmd--" } else { "ctrl--" }, CollapseRegion, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-=" } else { "ctrl-=" }, ExpandRegion, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-+" } else { "ctrl-+" }, ExpandAllRegions, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift--" } else { "ctrl-shift--" }, CollapseAllRegions, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-_" } else { "ctrl-_" }, CollapseAllRegions, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-=" } else { "ctrl-shift-=" }, ExpandAllRegions, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-+" } else { "ctrl-shift-+" }, ExpandAllRegions, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-=" } else { "ctrl-alt-=" }, ExpandRegionRecursively, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt--" } else { "ctrl-alt--" }, CollapseRegionRecursively, Some(INPUT)),
        KeyBinding::new("alt-shift-up", MoveLineUp, Some(INPUT)),
        KeyBinding::new("alt-shift-down", MoveLineDown, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-up" } else { "ctrl-shift-up" }, MoveStatementUp, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-down" } else { "ctrl-shift-down" }, MoveStatementDown, Some(INPUT)),
        KeyBinding::new(if mac { "alt-up" } else { "ctrl-w" }, ExtendSelection, Some(INPUT)),
        KeyBinding::new(if mac { "alt-down" } else { "ctrl-shift-w" }, ShrinkSelection, Some(INPUT)),
        KeyBinding::new("ctrl-shift-j", JoinLines, Some(INPUT)),
        KeyBinding::new("secondary-enter", SplitLine, Some(INPUT)),
        KeyBinding::new("alt-shift-g", AddCaretPerSelectedLine, Some(INPUT)),
        KeyBinding::new("shift-enter", StartNewLine, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-enter" } else { "ctrl-alt-enter" }, StartNewLineBefore, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-enter" } else { "ctrl-shift-enter" }, CompleteStatement, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-u" } else { "ctrl-shift-u" }, ToggleCase, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-8" } else { "alt-shift-insert" }, ToggleColumnMode, Some(INPUT)),
        KeyBinding::new(if mac { "ctrl-g" } else { "alt-j" }, SelectNextOccurrence, Some(INPUT)),
        KeyBinding::new(if mac { "ctrl-shift-g" } else { "alt-shift-j" }, UnselectOccurrence, Some(INPUT)),
        KeyBinding::new(if mac { "ctrl-cmd-g" } else { "ctrl-alt-shift-j" }, SelectAllOccurrences, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-shift-v" } else { "ctrl-alt-shift-v" }, PastePlain, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-v" } else { "ctrl-shift-v" }, PasteFromHistory, Some(INPUT)),
        KeyBinding::new("insert", ToggleInsertState, Some(INPUT)),
        KeyBinding::new("alt-/", CyclicExpandWord, Some(INPUT)),
        KeyBinding::new("alt-shift-/", CyclicExpandWordBackward, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-shift-insert" } else { "ctrl-shift-insert" }, PasteFromHistory, Some(INPUT)),
        KeyBinding::new(if mac { "cmd-alt-shift-c" } else { "ctrl-alt-shift-c" }, CopyReference, Some(INPUT)),
    ]);
    // Increase / Decrease Font Size in All Editors: Alt+Shift+. / , (⌃⇧. /
    // ⌃⇧, on macOS); the keymap adds `alt->` / `alt-<`, as Linux reports them.
    let font = if mac { "ctrl-shift" } else { "alt-shift" };
    cx.bind_keys([
        KeyBinding::new(&format!("{font}-."), IncreaseFontSizeGlobal, Some(INPUT)),
        KeyBinding::new(&format!("{font}-,"), DecreaseFontSizeGlobal, Some(INPUT)),
    ]);
    // Find Word at Caret: Ctrl+F3 / Ctrl+Shift+F3; none on macOS.
    if !mac {
        cx.bind_keys([
            KeyBinding::new("ctrl-f3", FindWordAtCaret, Some(INPUT)),
            KeyBinding::new("ctrl-shift-f3", FindPrevWordAtCaret, Some(INPUT)),
        ]);
    }
    // IntelliJ binds Transpose and Cut up to Line End on macOS only.
    if mac {
        cx.bind_keys([KeyBinding::new("ctrl-t", Transpose, Some(INPUT)), KeyBinding::new("ctrl-k", CutLineEnd, Some(INPUT))]);
    }
}

impl FileEditor {
    fn extension(&self) -> String {
        self.path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
    }

    /// Applies an edit as one change, then its selection.
    fn apply_edited(&mut self, edited: Edited, window: &mut Window, cx: &mut Context<Self>) {
        let old = self.text(cx);
        self.replace_text(&old, &edited.text, edited.selection.start, window, cx);
        let selection = edited.selection;
        self.state.update(cx, |state, cx| state.set_selected_range(selection, cx));
        cx.notify();
    }

    /// IntelliJ's "File is read-only" hint (`EditorModificationUtil.requestWriting`)
    /// when the user tries to edit a library file or a revision.
    pub(super) fn read_only_hint(&self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::{notification::Notification, WindowExt as _};
        struct ReadOnlyHint;
        if self.image.is_none() {
            window.push_notification(Notification::info("File is read-only").id::<ReadOnlyHint>(), cx);
        }
    }

    fn edit_with(&mut self, edit: impl FnOnce(&str, Range<usize>) -> Option<Edited>, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        if let Some(edited) = edit(&text, selection) {
            self.apply_edited(edited, window, cx);
        }
    }

    /// An edit at every caret (`line_edit::each`) as one change; with a
    /// single caret the same as [`Self::edit_with`].
    fn edit_each(&mut self, per_line: bool, edit: impl Fn(&str, Range<usize>) -> Option<Edited>, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_carets(|t, r| line_edit::each(t, r, per_line, &edit), &edit, window, cx);
    }

    /// Move Line / Statement at every caret (`line_edit::each_move`).
    fn move_each(&mut self, up: bool, edit: impl Fn(&str, Range<usize>) -> Option<Edited>, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_carets(|t, r| line_edit::each_move(t, r, up, &edit), &edit, window, cx);
    }

    fn edit_carets(
        &mut self,
        all: impl FnOnce(&str, &[Range<usize>]) -> Option<(String, Vec<Range<usize>>)>,
        one: impl Fn(&str, Range<usize>) -> Option<Edited>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ranges = self.state.read(cx).selection_ranges();
        if ranges.len() < 2 {
            return self.edit_with(one, window, cx);
        }
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        let old = self.text(cx);
        let Some((new, selections)) = all(&old, &ranges) else { return };
        let caret = selections.first().map_or(0, |r| r.start);
        self.replace_text(&old, &new, caret, window, cx);
        self.state.update(cx, |state, cx| state.set_selection_ranges(selections, cx));
        cx.notify();
    }

    pub(super) fn duplicate_line(&mut self, _: &DuplicateLine, window: &mut Window, cx: &mut Context<Self>) {
        // A caret on a folded region duplicates all of it, as IntelliJ
        // copies the visual line.
        let state = self.state.read(cx);
        let visual: Vec<(usize, Range<usize>)> = state
            .selection_ranges()
            .into_iter()
            .filter(|s| s.is_empty())
            .map(|s| (s.start, state.visual_line_range(s.start)))
            .collect();
        self.edit_each(
            true,
            |t, s| match visual.iter().find(|(caret, _)| s.is_empty() && *caret == s.start) {
                Some((_, lines)) => Some(line_edit::duplicate_lines(t, s, lines.clone())),
                None => Some(line_edit::duplicate(t, s)),
            },
            window,
            cx,
        );
    }

    pub(super) fn comment_line(&mut self, _: &CommentLine, window: &mut Window, cx: &mut Context<Self>) {
        let (line, block) = line_edit::comment_tokens(&self.extension());
        let style = crate::domain::code_style::StyleLang::of_path(&self.path).map(|l| crate::settings::Settings::get(cx).code_style.comments(l)).unwrap_or_default();
        self.edit_each(true, |t, s| Some(line_edit::toggle_line_comment(t, s, line, block, style)), window, cx);
    }

    pub(super) fn comment_block(&mut self, _: &CommentBlock, window: &mut Window, cx: &mut Context<Self>) {
        let (_, block) = line_edit::comment_tokens(&self.extension());
        let Some(block) = block else { return };
        self.edit_each(false, |t, s| Some(line_edit::toggle_block_comment(t, s, block)), window, cx);
    }

    pub(super) fn move_line_up(&mut self, _: &MoveLineUp, window: &mut Window, cx: &mut Context<Self>) {
        self.move_each(true, |t, s| line_edit::move_lines(t, s, true), window, cx);
    }

    pub(super) fn move_line_down(&mut self, _: &MoveLineDown, window: &mut Window, cx: &mut Context<Self>) {
        self.move_each(false, |t, s| line_edit::move_lines(t, s, false), window, cx);
    }

    pub(super) fn move_statement_up(&mut self, _: &MoveStatementUp, window: &mut Window, cx: &mut Context<Self>) {
        let lang = crate::index::lang::Lang::from_path(&self.path);
        self.move_each(true, |t, s| crate::index::selection::move_statement(lang, t, s, true), window, cx);
    }

    pub(super) fn move_statement_down(&mut self, _: &MoveStatementDown, window: &mut Window, cx: &mut Context<Self>) {
        let lang = crate::index::lang::Lang::from_path(&self.path);
        self.move_each(false, |t, s| crate::index::selection::move_statement(lang, t, s, false), window, cx);
    }

    pub(super) fn move_element_left(&mut self, _: &MoveElementLeft, window: &mut Window, cx: &mut Context<Self>) {
        let lang = crate::index::lang::Lang::from_path(&self.path);
        self.edit_each(false, |t, s| crate::index::selection::move_element(lang, t, s, true), window, cx);
    }

    pub(super) fn move_element_right(&mut self, _: &MoveElementRight, window: &mut Window, cx: &mut Context<Self>) {
        let lang = crate::index::lang::Lang::from_path(&self.path);
        self.edit_each(false, |t, s| crate::index::selection::move_element(lang, t, s, false), window, cx);
    }

    /// Add Selection for Next Occurrence (Alt+J): bare carets first select
    /// the word at each; then the next match of the newest selection's text
    /// after it (wrapping round) gets a caret of its own.
    pub(super) fn select_next_occurrence(&mut self, _: &SelectNextOccurrence, _: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::occurrences;
        let text = self.text(cx);
        self.state.update(cx, |state, cx| {
            let ranges = state.selection_ranges();
            if ranges.iter().any(|r| r.is_empty()) {
                let words: Vec<Range<usize>> = ranges
                    .iter()
                    .filter_map(|r| if r.is_empty() { occurrences::word_at(&text, r.start) } else { Some(r.clone()) })
                    .collect();
                state.set_selection_ranges(words, cx);
                return;
            }
            let active = ranges[0].clone();
            let whole = occurrences::is_word_selection(&text, &active);
            if let Some(next) = occurrences::next(&text, &text[active.clone()], whole, active.end, &ranges) {
                state.add_selection_range(next, cx);
            }
        });
    }

    /// Unselect Occurrence (Shift+Alt+J): drops the newest caret.
    pub(super) fn unselect_occurrence(&mut self, _: &UnselectOccurrence, _: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.remove_active_selection(cx));
    }

    /// Select All Occurrences (Ctrl+Alt+Shift+J): a caret on every match of
    /// the selection (or of the word at the caret), the caret's own match
    /// staying the active one.
    pub(super) fn select_all_occurrences(&mut self, _: &SelectAllOccurrences, _: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::occurrences;
        let text = self.text(cx);
        self.state.update(cx, |state, cx| {
            let active = state.selection_ranges()[0].clone();
            let (needle, whole) = if active.is_empty() {
                match occurrences::word_at(&text, active.start) {
                    Some(word) => (word, true),
                    None => return,
                }
            } else {
                let whole = occurrences::is_word_selection(&text, &active);
                (active.clone(), whole)
            };
            let mut all = occurrences::all(&text, &text[needle.clone()], whole);
            if let Some(i) = all.iter().position(|r| r.start <= needle.start && needle.start < r.end.max(r.start + 1)) {
                let own = all.remove(i);
                all.insert(0, own);
            }
            state.set_selection_ranges(all, cx);
        });
    }

    /// Code › Folding › Collapse (Ctrl+-): the open region starting on the
    /// caret's line, else the innermost open one around it, again for the
    /// next one out (`fold_levels::at_caret`); the caret goes to its first
    /// line, as IntelliJ keeps it visible.
    pub(super) fn collapse_region(&mut self, _: &CollapseRegion, _: &mut Window, cx: &mut Context<Self>) {
        let (line, _) = self.cursor(cx);
        self.state.update(cx, |state, cx| {
            if let Some(start) = crate::domain::fold_levels::at_caret(&state.fold_regions(), line as usize, true) {
                state.set_folds(&[(start, true)], cx);
                if start < line as usize {
                    let at = state.text().line_start_offset(start);
                    state.set_selected_range(at..at, cx);
                }
            }
        });
    }

    /// Expand (Ctrl+=): the folded region starting on the caret's line, else
    /// the outermost folded one around it.
    pub(super) fn expand_region(&mut self, _: &ExpandRegion, _: &mut Window, cx: &mut Context<Self>) {
        let (line, _) = self.cursor(cx);
        self.state.update(cx, |state, cx| {
            if let Some(start) = crate::domain::fold_levels::at_caret(&state.fold_regions(), line as usize, false) {
                state.set_folds(&[(start, false)], cx);
            }
        });
    }

    /// Expand / Collapse Recursively (Ctrl+Alt+= / Ctrl+Alt+-): the region
    /// at the caret with all those inside it.
    pub(super) fn fold_recursively(&mut self, collapse: bool, cx: &mut Context<Self>) {
        let (line, _) = self.cursor(cx);
        self.state.update(cx, |state, cx| {
            let folds = crate::domain::fold_levels::recursively(&state.fold_regions(), line as usize, collapse);
            state.set_folds(&folds, cx);
        });
    }

    /// Expand to Level N (at the caret) / Expand All to Level N (`all`).
    pub(crate) fn expand_to_level(&mut self, level: usize, all: bool, cx: &mut Context<Self>) {
        let (line, _) = self.cursor(cx);
        self.state.update(cx, |state, cx| {
            let folds = crate::domain::fold_levels::to_level(&state.fold_regions(), (!all).then_some(line as usize), level);
            state.set_folds(&folds, cx);
        });
    }

    pub(super) fn collapse_all_regions(&mut self, _: &CollapseAllRegions, _: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.fold_all(true, cx));
    }

    pub(super) fn expand_all_regions(&mut self, _: &ExpandAllRegions, _: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.fold_all(false, cx));
    }

    /// Inline (Ctrl+Alt+N): a local variable into its uses, a property or
    /// field into its references, or a function into its calls.
    pub(super) fn inline(&mut self, _: &Inline, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let Some(lang) = crate::index::lang::Lang::from_path(&self.path) else { return };
        if self.jvm_style().is_none() {
            return self.server_refactor(crate::index::lsp::ServerRefactor::Inline, window, cx);
        }
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        match crate::index::inline::inline_variable(lang, &text, offset) {
            Ok(edited) => self.apply_edited(edited, window, cx),
            Err(variable) if !variable.contains("Caret should be positioned") => Self::hint("Inline Variable", variable, window, cx),
            // Not a local variable: a property or field?
            Err(_) => match crate::index::inline_field::field_at(lang, &text, offset) {
                Ok((field, on)) => self.inline_field(lang, text, field, on, window, cx),
                Err(field) if !field.contains("Caret should be positioned") => Self::hint("Inline", field, window, cx),
                // A function?
                Err(_) => match crate::index::inline_function::plan_at(lang, &text, offset) {
                    Ok((plan, declaration)) => self.inline_function(lang, text, offset, plan, declaration, window, cx),
                    Err(function) => Self::hint("Inline", function, window, cx),
                },
            },
        }
    }

    pub(super) fn join_lines(&mut self, _: &JoinLines, window: &mut Window, cx: &mut Context<Self>) {
        let (line_comment, block) = line_edit::comment_tokens(&self.extension());
        let force = crate::settings::Settings::get(cx).code_style.wrapping(crate::domain::code_style::StyleLang::Java).braces.force;
        let forced_braces = force.map(|f| f == crate::domain::reformat::Force::Always);
        let syntax = line_edit::JoinSyntax { line_comment, stars: block.is_some_and(|(_, end)| end == "*/"), java: self.path.ends_with(".java"), forced_braces, kotlin: self.path.ends_with(".kt") || self.path.ends_with(".kts") };
        let edit = |t: &str, s: Range<usize>| line_edit::join_lines_in(t, s, syntax);
        self.edit_carets(|t, r| line_edit::each_join(t, r, edit), edit, window, cx);
    }

    /// Start New Line (Shift+Enter): Enter at the end of every caret's line,
    /// with the indent Enter gives there.
    pub(super) fn start_new_line(&mut self, _: &StartNewLine, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        self.state.update(cx, |state, cx| state.start_new_line(window, cx));
    }

    /// Add Carets to Ends of Selected Lines (Alt+Shift+G, IntelliJ's
    /// `AddCaretPerSelectedLineAction`): every selection becomes a caret at
    /// the end of each line it covers (not the line it ends at the start
    /// of); the caret that was active leaves its place to the caret on its
    /// selection's last line, or first when it was selected backwards.
    pub(super) fn add_caret_per_selected_line(&mut self, _: &AddCaretPerSelectedLine, _: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let text = state.text().to_string();
        let active = state.selected_range();
        let reversed = !active.is_empty() && state.cursor() == active.start;
        let ranges = state.selection_ranges();
        let mut carets = Vec::new();
        for (i, range) in ranges.iter().enumerate() {
            let ends = line_edit::line_ends_in(&text, range.clone());
            if i == 0 {
                // The active one first.
                let (first, rest) = if reversed { (ends.first(), &ends[1.min(ends.len())..]) } else { (ends.last(), &ends[..ends.len().saturating_sub(1)]) };
                carets.splice(0..0, first.into_iter().chain(rest).map(|&at| at..at));
            } else {
                carets.extend(ends.into_iter().map(|at| at..at));
            }
        }
        self.state.update(cx, |state, cx| state.set_selection_ranges(carets, cx));
        cx.notify();
    }

    /// Split Line (Ctrl+Enter, ⌘↩ on macOS): Enter with the caret staying
    /// before the break.
    pub(super) fn split_line(&mut self, _: &SplitLine, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        self.state.update(cx, |state, cx| state.split_line(window, cx));
    }

    /// Start New Line Before Current (Ctrl+Alt+Enter): a blank line above
    /// every caret's line, indented.
    pub(super) fn start_new_line_before(&mut self, _: &StartNewLineBefore, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        self.state.update(cx, |state, cx| state.start_new_line_before(window, cx));
    }

    /// Complete Current Statement (Ctrl+Shift+Enter): `domain::complete_statement`
    /// in Java and Kotlin, Start New Line elsewhere.
    pub(super) fn complete_statement(&mut self, _: &CompleteStatement, window: &mut Window, cx: &mut Context<Self>) {
        // With the completion list open the selected item goes in first
        // (IntelliJ's `COMPLETE_STATEMENT_SELECT_CHAR`).
        if self.state.read(cx).is_completion_list_open() {
            let enter = gpui_kit::component::input::Enter { secondary: false, shift: false };
            if self.state.update(cx, |state, cx| state.route_overlay_action(Box::new(enter), window, cx)) {
                // The list inserts after this key press is handled.
                return cx.defer_in(window, |this, window, cx| this.complete_current_statement(window, cx));
            }
        }
        self.complete_current_statement(window, cx);
    }

    pub(crate) fn complete_current_statement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, style)) = self.jvm_style() else {
            return self.start_new_line(&StartNewLine, window, cx);
        };
        self.edit_with(
            |t, s| Some(crate::domain::complete_statement::complete(style, t, s.end, &crate::domain::surround::indent_unit(t))),
            window,
            cx,
        );
    }

    /// Cut up to Line End (⌃K on macOS), IntelliJ's `CutLineEndAction`:
    /// `line_edit::cut_line_ends` at every caret, the selections left out.
    /// With one caret, cuts in a row at the same place of an otherwise
    /// unchanged file add up on the clipboard (IntelliJ's kill ring).
    pub(super) fn cut_line_end(&mut self, _: &CutLineEnd, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        let text = self.text(cx);
        let carets: Vec<usize> = self.state.read(cx).selections_with_carets().into_iter().map(|(_, caret)| caret).collect();
        let Some((mut clip, new, carets)) = line_edit::cut_line_ends(&text, &carets) else { return };
        let kill = match carets[..] {
            [caret] => {
                let on_clipboard = cx.read_from_clipboard().and_then(|c| c.text());
                let last = cx.try_global::<LastKill>().and_then(|k| k.0.as_ref());
                if let Some(last) = last.filter(|k| k.path == self.path && k.at == caret && k.after == text_hash(&text) && on_clipboard.as_deref() == Some(&k.text)) {
                    clip.insert_str(0, &last.text);
                }
                Some(Kill { path: self.path.clone(), at: caret, text: clip.clone(), after: text_hash(&new) })
            }
            _ => None,
        };
        cx.set_global(LastKill(kill));
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(clip));
        self.replace_text(&text, &new, carets[0], window, cx);
        self.state.update(cx, |state, cx| state.set_selection_ranges(carets.into_iter().map(|c| c..c).collect(), cx));
        cx.notify();
    }

    /// Paste as Plain Text (Ctrl+Alt+Shift+V), IntelliJ's `SimplePasteAction`:
    /// the clipboard goes in as Ctrl+V puts it (carets, whole lines), but
    /// without Reformat on paste and the imports it adds.
    pub(super) fn paste_plain(&mut self, _: &PastePlain, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        self.state.update(cx, |state, cx| state.paste_plain(window, cx));
    }

    /// Copy Reference (Ctrl+Alt+Shift+C), IntelliJ's `CopyReferenceAction`:
    /// the qualified name of the declaration at the caret or the one it
    /// refers to, else `file:line`, with "has been copied" in a hint.
    pub(super) fn copy_reference(&mut self, _: &CopyReference, window: &mut Window, cx: &mut Context<Self>) {
        let task = self.reference(cx);
        cx.spawn_in(window, async move |_, cx| {
            let (reference, qualified) = task.await;
            cx.update(|window, cx| {
                use gpui_kit::component::{notification::Notification, WindowExt as _};
                struct CopiedHint;
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(reference.clone()));
                let message = if qualified { format!("Reference to '{reference}' has been copied.") } else { format!("{reference} has been copied") };
                window.push_notification(Notification::info(message).id::<CopiedHint>(), cx);
            })
            .ok();
        })
        .detach();
    }

    /// What Copy Reference copies, and whether it is a qualified name:
    /// the declaration named at the caret, else the one Go to Declaration
    /// finds for it, else this file and the caret's line.
    pub fn reference(&self, cx: &gpui_kit::App) -> gpui_kit::Task<(String, bool)> {
        use crate::index::{reference, service::CodeIndex};
        use gpui_kit::AppContext as _;
        let text = self.text(cx);
        let (offset, line) = {
            let state = self.state.read(cx);
            (state.cursor(), state.cursor_position().line)
        };
        let path = self.path.clone();
        let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(std::path::Path::to_path_buf));
        let fallback = (format!("{}:{}", crate::ui::copy_path::file_fqn(root.as_deref(), &path), line + 1), false);
        let lang = CodeIndex::lang_of(&path, &text);
        if let Some(name) = lang.and_then(|lang| reference::qualified_name_at(&path, lang, &text, offset)) {
            return gpui_kit::Task::ready((name, true));
        }
        let Some(index) = self.code_index.as_ref().filter(|_| lang.is_some()) else { return gpui_kit::Task::ready(fallback) };
        let nav = index.read(cx).go_to(path.clone(), text.clone(), offset, cx);
        cx.background_spawn(async move {
            let found = match nav.await {
                crate::index::service::Nav::Targets(targets) => targets.first().and_then(|t| reference::qualified_name_of(root.as_deref(), t, (&path, &text))),
                crate::index::service::Nav::Declaration => None,
            };
            found.map(|name| (name, true)).unwrap_or(fallback)
        })
    }

    /// Find Word at Caret (Ctrl+F3), IntelliJ's `FindWordAtCaretAction`.
    pub(super) fn find_word_at_caret(&mut self, _: &FindWordAtCaret, window: &mut Window, cx: &mut Context<Self>) {
        self.find_word(true, window, cx);
    }

    /// Find Previous Word at Caret (Ctrl+Shift+F3).
    pub(super) fn find_prev_word_at_caret(&mut self, _: &FindPrevWordAtCaret, window: &mut Window, cx: &mut Context<Self>) {
        self.find_word(false, window, cx);
    }

    /// IntelliJ's `FindUtil.findWordAtCaret`: the selection or the word at
    /// the caret, found case-sensitively below (above) the caret and
    /// selected; an open find bar takes it as its text, so F3 goes on.
    fn find_word(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::{notification::Notification, WindowExt as _};
        struct NotFoundHint;
        let text = self.text(cx);
        let (selection, caret) = {
            let state = self.state.read(cx);
            (state.selected_range(), state.cursor())
        };
        let Some(range) = find_word::word_at_caret(&text, selection.clone(), caret) else { return };
        self.usages_in_file = None;
        let word = text[range].to_owned();
        if self.find.read(cx).open {
            self.find.update(cx, |f, cx| f.show(false, Some(word.clone()), window, cx));
            self.focus(window, cx);
        }
        let from = if forward || selection.is_empty() { caret } else { selection.start };
        match find_word::find(&text, &word, from, forward) {
            find_word::Found::At(found) => self.state.update(cx, |state, cx| state.set_selected_range(found, cx)),
            find_word::Found::NotFound { wraps } => {
                let shown: String = word.chars().take(80).collect();
                let mut message = format!("\"{shown}\" not found");
                let (action, from_end) = if forward { ("file_editor::FindNext", "top") } else { ("file_editor::FindPrevious", "bottom") };
                if let Some(keys) = wraps.then(|| crate::ui::keymap::first_shortcut(action, cx).flatten()).flatten() {
                    message.push_str(&format!(", press {keys} to search from the {from_end}"));
                }
                window.push_notification(Notification::info(message).id::<NotFoundHint>(), cx);
            }
        }
        cx.notify();
    }

    /// Cyclic Expand Word (Alt+/), IntelliJ's `HippieCompletionAction`.
    pub(super) fn cyclic_expand_word(&mut self, _: &CyclicExpandWord, window: &mut Window, cx: &mut Context<Self>) {
        self.cyclic_expand(true, window, cx);
    }

    /// Cyclic Expand Word (Backward) (Alt+Shift+/).
    pub(super) fn cyclic_expand_word_backward(&mut self, _: &CyclicExpandWordBackward, window: &mut Window, cx: &mut Context<Self>) {
        self.cyclic_expand(false, window, cx);
    }

    /// IntelliJ's `HippieWordCompletionHandler`: the part of the word before
    /// each caret becomes the next of the file's words starting with it
    /// (`word_expand::next`); a press right after the last one, with the
    /// text and carets as it left them, goes on from its word.
    fn cyclic_expand(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        let text = self.text(cx);
        let (primary, carets) = {
            let state = self.state.read(cx);
            let mut carets: Vec<usize> = state.selections_with_carets().into_iter().map(|(_, caret)| caret).collect();
            carets.sort_unstable();
            (state.cursor(), carets)
        };
        let going = cx
            .try_global::<LastExpand>()
            .and_then(|l| l.0.clone())
            .filter(|e| e.path == self.path && e.after == text_hash(&text) && e.carets == carets);
        let (prefix, start, last) = match going {
            Some(e) => (e.prefix, e.start, Some(e.last)),
            None => {
                let (start, prefix) = word_expand::prefix_at(&text, primary);
                (prefix.to_owned(), start, None)
            }
        };
        let variants = word_expand::variants(&text, &carets, primary, &prefix);
        let pick = word_expand::next(&variants, last.as_ref().map(|(w, after)| (w.as_str(), *after)), start, forward);
        let word = pick.map_or(prefix.as_str(), |ix| variants[ix].0.as_str());
        // Each caret's word part as long as the primary one's is replaced.
        let back = primary - start;
        let mut new = String::with_capacity(text.len() + carets.len() * word.len());
        let (mut at, mut new_carets, mut new_primary) = (0, Vec::with_capacity(carets.len()), 0);
        for &caret in &carets {
            let mut from = caret.saturating_sub(back).max(at);
            while !text.is_char_boundary(from) {
                from += 1;
            }
            new.push_str(&text[at..from]);
            new.push_str(word);
            new_carets.push(new.len());
            if caret == primary {
                new_primary = new.len();
            }
            at = caret;
        }
        new.push_str(&text[at..]);
        let after = text_hash(&new);
        let next = pick.map(|ix| Expand {
            path: self.path.clone(),
            after,
            carets: new_carets.clone(),
            prefix: prefix.clone(),
            start: new_primary - word.len(),
            last: (variants[ix].0.clone(), variants[ix].1 > start),
        });
        cx.set_global(LastExpand(next));
        self.replace_text(&text, &new, new_primary, window, cx);
        self.state.update(cx, |state, cx| state.set_selection_ranges(new_carets.into_iter().map(|c| c..c).collect(), cx));
        cx.notify();
    }

    /// Toggle Insert/Overwrite (Insert), IntelliJ's `ToggleInsertStateAction`:
    /// this editor's typing replaces the characters after the caret, which
    /// is drawn as a block.
    pub(super) fn toggle_insert_state(&mut self, _: &ToggleInsertState, _: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.toggle_overwrite(cx));
    }

    /// Paste from History… (Ctrl+Shift+V), IntelliJ's `PasteFromHistoryAction`:
    /// the clipboard history to choose from, pasted here with Paste or
    /// Paste as Plain Text.
    pub(super) fn paste_from_history(&mut self, _: &PasteFromHistory, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        let state = self.state.downgrade();
        crate::ui::clipboard_history::open(
            std::rc::Rc::new(move |plain, window, cx| {
                state.update(cx, |state, cx| state.paste_clipboard(plain, window, cx)).ok();
            }),
            window,
            cx,
        );
    }

    /// Increase / Decrease Font Size in All Editors, IntelliJ's
    /// `ChangeEditorFontSizeAction` (global): the editor font size in
    /// Settings one point up or down, saved; nothing past Settings' range.
    pub(super) fn increase_font_size_global(&mut self, _: &IncreaseFontSizeGlobal, _: &mut Window, cx: &mut Context<Self>) {
        step_editor_font(1, cx);
    }

    pub(super) fn decrease_font_size_global(&mut self, _: &DecreaseFontSizeGlobal, _: &mut Window, cx: &mut Context<Self>) {
        step_editor_font(-1, cx);
    }

    /// Reset Font Size in All Editors, IntelliJ's `EditorResetFontSizeGlobal`
    /// (`ResetFontSizeActionBase.AllEditorsStrategy`): the size before
    /// Increase / Decrease Font Size in All Editors changed it.
    pub(super) fn reset_font_size_global(&mut self, _: &ResetFontSizeGlobal, _: &mut Window, cx: &mut Context<Self>) {
        let settings = crate::settings::Settings::get(cx);
        if settings.editor_font_reset() != settings.editor_font_tenths {
            crate::settings::Settings::update(cx, |s| {
                s.editor_font_tenths = s.editor_font_reset();
                s.editor_font_reset_tenths = None;
            });
        }
    }

    /// IntelliJ's `ToggleCaseAction`: one direction for all the carets
    /// (lower case when any has an upper-case letter); Java and Kotlin
    /// string escapes keep their case.
    pub(super) fn toggle_case(&mut self, _: &ToggleCase, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let ranges = self.state.read(cx).selection_ranges();
        let lower = line_edit::toggle_to_lower(&text, ranges.into_iter().map(|r| line_edit::toggle_case_range(&text, r)));
        let lang = crate::index::lang::Lang::from_path(&self.path).filter(|l| matches!(l, crate::index::lang::Lang::Java | crate::index::lang::Lang::Kotlin));
        let strings = move |t: &str| -> Vec<Range<usize>> {
            let Some(lang) = lang else { return Vec::new() };
            // String literals and their parts after a template entry; raw
            // strings have no escapes.
            crate::index::nav::comments_and_strings(t, lang)
                .into_iter()
                .filter(|r| matches!(t.as_bytes()[r.start], b'"' | b'\'' | b'}') && !t[r.start..].starts_with("\"\"\""))
                .collect()
        };
        self.edit_each(false, |t, s| Some(line_edit::toggle_case(t, s, lower, &strings(t))), window, cx);
    }

    /// Edit › Column Selection Mode (Alt+Shift+Insert, ⌘⇧8 on macOS),
    /// IntelliJ's `EditorToggleColumnMode`: a drag and Shift+arrows select a
    /// block while it is on.
    pub(super) fn toggle_column_mode(&mut self, _: &ToggleColumnMode, _: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let on = !state.column_mode();
            state.set_column_mode(on, cx);
        });
    }

    /// Whether Column Selection Mode is on, for the Edit menu's check mark.
    pub(crate) fn column_mode(&self, cx: &gpui_kit::App) -> bool {
        self.state.read(cx).column_mode()
    }

    /// Whether Fill Paragraph works here (`FillParagraphAction.isValidForFile`):
    /// a plain text file, `.txt` or without an extension. The Edit menu
    /// greys it out elsewhere.
    pub(crate) fn can_fill_paragraph(&self) -> bool {
        let extension = std::path::Path::new(&self.path).extension().map(|e| e.to_ascii_lowercase());
        extension.is_none_or(|e| e == "txt")
    }

    /// Edit › Fill Paragraph: in a plain text file (IntelliJ's only
    /// `ParagraphFillHandler` file type), the paragraph at the caret
    /// refilled to Code Style › Hard wrap at.
    pub(super) fn fill_paragraph(&mut self, _: &FillParagraph, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_fill_paragraph() {
            return;
        }
        let margin = crate::settings::Settings::get(cx).code_style.hard_wrap;
        self.edit_with(|t, s| crate::domain::fill_paragraph::fill_paragraph(t, s.start, margin), window, cx);
    }

    /// Whether Sort / Reverse Lines has at least two lines to work on; the
    /// Edit menu greys them out otherwise, as IntelliJ.
    pub(crate) fn can_permute_lines(&self, cx: &gpui_kit::App) -> bool {
        let state = self.state.read(cx);
        let text = state.text();
        line_edit::permutes_lines(state.selected_range(), text.len(), |offset| {
            let point = text.offset_to_point(offset);
            (point.row, point.column)
        })
    }

    /// Edit › Sort Lines: the selected lines, or the whole file.
    pub(super) fn sort_lines(&mut self, _: &SortLines, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_with(|t, s| line_edit::permute_lines(t, s, false), window, cx);
    }

    /// Edit › Reverse Lines.
    pub(super) fn reverse_lines(&mut self, _: &ReverseLines, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_with(|t, s| line_edit::permute_lines(t, s, true), window, cx);
    }

    /// Edit › Transpose (⌃T on macOS): swaps the characters around every
    /// caret, or rotates the texts of several selections.
    pub(super) fn transpose(&mut self, _: &Transpose, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_carets(
            line_edit::transpose,
            |t, s| line_edit::transpose(t, std::slice::from_ref(&s)).map(|(text, r)| Edited { text, selection: r[0].clone() }),
            window,
            cx,
        );
    }

    /// Every caret's selection, sorted: what Extend Selection's steps
    /// keep.
    fn selection_snapshot(&self, cx: &Context<Self>) -> Vec<Range<usize>> {
        let state = self.state.read(cx);
        let mut ranges = state.selection_ranges();
        if ranges.len() <= 1 {
            return vec![state.selected_range()];
        }
        ranges.sort_by_key(|r| (r.start, r.end));
        ranges
    }

    /// Back to `ranges`, each caret left where Extend Selection started
    /// (IntelliJ only changes each caret's selection).
    fn restore_selection(&mut self, ranges: Vec<Range<usize>>, cx: &mut Context<Self>) {
        let caret_in = |r: &Range<usize>| self.selection_carets.iter().copied().find(|c| r.start <= *c && *c <= r.end);
        let with_carets: Vec<(Range<usize>, usize)> = ranges.iter().map(|r| (r.clone(), caret_in(r).unwrap_or(r.end))).collect();
        self.state.update(cx, |state, cx| match with_carets.as_slice() {
            [(one, caret)] => state.set_selected_range_with_caret(one.clone(), *caret, cx),
            _ => state.set_selection_ranges_with_carets(with_carets, cx),
        });
        cx.notify();
    }

    /// Ctrl+W: the next larger syntax around the selection (around every
    /// caret's); the steps are kept for Shrink Selection.
    pub(super) fn extend_selection(&mut self, _: &ExtendSelection, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let current = self.selection_snapshot(cx);
        if self.selection_steps.last() != Some(&current) {
            self.selection_steps.clear();
        }
        if self.selection_steps.is_empty() {
            // Each selection's own caret.
            let carets = self.state.read(cx).selections_with_carets();
            self.selection_carets = current.iter().map(|r| carets.iter().find(|(s, _)| s == r).map_or(r.end, |(_, c)| *c)).collect();
        }
        let lang = crate::index::lang::Lang::from_path(&self.path);
        // Kotlin and Java follow IntelliJ's PSI and selectioners; the caret stays.
        use crate::index::lang::Lang;
        let psi_lang = lang.filter(|l| matches!(l, Lang::Kotlin | Lang::Java));
        let tree = psi_lang.and_then(|l| crate::index::symbols::parse(l, &text));
        let carets = self.selection_carets.clone();
        let grown: Vec<Range<usize>> = current
            .iter()
            .map(|r| {
                let caret = || carets.iter().copied().find(|c| r.start <= *c && *c <= r.end).unwrap_or(r.end);
                let next = match (&tree, psi_lang) {
                    (Some(tree), Some(Lang::Kotlin)) => crate::index::kotlin_selection::extend(tree, &text, r.clone(), caret()),
                    (Some(tree), Some(Lang::Java)) => crate::index::java_selection::extend(tree, &text, r.clone(), caret()),
                    _ => crate::index::selection::extend(lang, &text, r.clone()),
                };
                next.unwrap_or_else(|| r.clone())
            })
            .collect();
        if grown == current {
            return;
        }
        if self.selection_steps.is_empty() {
            self.selection_steps.push(current);
        }
        self.restore_selection(grown, cx);
        // Carets that grew into one are one selection now.
        let next = self.selection_snapshot(cx);
        self.selection_steps.push(next);
    }

    /// Ctrl+Shift+W: back one Extend Selection step (for every caret).
    pub(super) fn shrink_selection(&mut self, _: &ShrinkSelection, _: &mut Window, cx: &mut Context<Self>) {
        let current = self.selection_snapshot(cx);
        if self.selection_steps.last() != Some(&current) || self.selection_steps.len() < 2 {
            self.selection_steps.clear();
            return;
        }
        self.selection_steps.pop();
        let previous = self.selection_steps.last().cloned().unwrap_or(current);
        self.restore_selection(previous, cx);
    }
}

/// The last Cut up to Line End with one caret, for the kill ring: where in
/// which file, what the clipboard got and the text it left.
struct Kill {
    path: String,
    at: usize,
    text: String,
    after: u64,
}

#[derive(Default)]
struct LastKill(Option<Kill>);

/// Where Cyclic Expand Word left off: the text and carets after it, the
/// prefix being expanded and the word it put in.
#[derive(Clone)]
struct Expand {
    path: String,
    after: u64,
    carets: Vec<usize>,
    prefix: String,
    start: usize,
    last: (String, bool),
}

#[derive(Default)]
struct LastExpand(Option<Expand>);

impl gpui_kit::Global for LastExpand {}

impl gpui_kit::Global for LastKill {}

fn text_hash(text: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn step_editor_font(step: i32, cx: &mut Context<FileEditor>) {
    let tenths = crate::settings::Settings::get(cx).editor_font_tenths;
    if let Some(next) = stepped_font_tenths(tenths, step) {
        crate::settings::Settings::update(cx, |s| {
            // The size before the first step is the one to reset to.
            s.editor_font_reset_tenths.get_or_insert(tenths);
            s.editor_font_tenths = next;
        });
    }
}

/// A font size in tenths of a point `step` points away, `None` outside the
/// 8–32 points Settings › Editor › Font allows (IntelliJ ignores a step
/// past its limits the same way).
fn stepped_font_tenths(tenths: u32, step: i32) -> Option<u32> {
    let next = tenths as i64 + step as i64 * 10;
    (80..=320).contains(&next).then_some(next as u32)
}

#[cfg(test)]
mod font_tests {
    #[test]
    fn steps_the_font_a_point_within_settings_range() {
        assert_eq!(super::stepped_font_tenths(125, 1), Some(135));
        assert_eq!(super::stepped_font_tenths(125, -1), Some(115));
        assert_eq!(super::stepped_font_tenths(85, -1), None);
        assert_eq!(super::stepped_font_tenths(90, -1), Some(80));
        assert_eq!(super::stepped_font_tenths(315, 1), None);
    }
}
