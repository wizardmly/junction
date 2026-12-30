//! Rename in the editor, IntelliJ's in-place rename (`VariableInplaceRenamer`,
//! Settings › Editor › Code Editing › Refactorings › In the editor): Shift+F6
//! on a local variable or a parameter whose uses are all in this file, or
//! on a member whose uses in code are (`MemberInplaceRenamer`), selects its
//! name, and every use follows as it's typed. A member used in other files
//! too is renamed there once the rename here finishes (Enter, Tab, or an
//! edit elsewhere), as `MemberInplaceRenamer.performRefactoringRename`. Enter (or the
//! caret leaving the name) finishes; an invalid name is put back with
//! IntelliJ's "Inserted identifier is not valid"; Escape puts the old name
//! back (`InplaceRefactoring.revertState`); Shift+F6 again opens the Rename
//! dialog for more options. A name that collides with another is put back,
//! and renamed to only on "Continue" in "Problems Detected". Under the name, the names IntelliJ suggests
//! (`MyLookupExpression`, `KotlinNameSuggestionProvider`) to pick with Up /
//! Down or a click.

use gpui_kit::{Context, Window};

use super::FileEditor;
use crate::domain::live_templates::Session;

/// A rename in place: the text before it, and the name it had.
pub(super) struct RenameInPlace {
    original: String,
    name: String,
    /// Undo's steps before it, and where the caret was: one Undo takes all
    /// of the rename back.
    undo_depth: usize,
    caret: usize,
}

impl RenameInPlace {
    /// The name it had.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn is_original(&self, text: &str) -> bool {
        self.original == text
    }

    /// Whether `typed` can be the new name where the old one is: in Kotlin's
    /// backticks nearly anything can.
    fn accepts(&self, path: &str, typed: &str) -> bool {
        let extension = path.rsplit('.').next().unwrap_or_default();
        let quoted = self.original.contains(&format!("`{}`", self.name));
        if quoted { crate::domain::rename::check_new_name(extension, typed).is_ok() } else { crate::domain::rename::check_name(extension, typed).is_ok() }
    }
}

impl FileEditor {
    /// Starts renaming `name` in place at `occurrences` (0-based line,
    /// UTF-16 column). False when they no longer find the name in the text
    /// (it changed meanwhile): the dialog renames then.
    pub(crate) fn rename_in_place(&mut self, name: &str, occurrences: &[(u32, u32)], cx: &mut Context<Self>) -> bool {
        if self.read_only() || occurrences.is_empty() {
            return false;
        }
        let text = self.text(cx);
        let mut ranges = Vec::new();
        for &(line, col) in occurrences {
            let Some(start) = crate::domain::rename::offset_of(&text, line, col) else { return false };
            let range = start..start + name.len();
            if text.get(range.clone()) != Some(name) {
                return false;
            }
            ranges.push(range);
        }
        ranges.sort_by_key(|r| r.start);
        ranges.dedup();
        // The name at the caret is the one edited; the rest follow it.
        let cursor = self.state.read(cx).cursor();
        let primary = ranges.iter().position(|r| r.start <= cursor && cursor <= r.end).unwrap_or(0);
        let first = ranges.remove(primary);
        ranges.insert(0, first.clone());
        // The names to pick from (Up / Down), as IntelliJ's lookup of suggested names.
        let names = match self.jvm_style() {
            Some((lang, _)) => crate::index::name_suggestions::suggestions(lang, &text, &ranges, &|n| self.class_texts(n, false, cx)),
            None => Vec::new(),
        };
        let undo_depth = self.state.read(cx).undo_depth();
        self.state.update(cx, |state, cx| state.set_selected_range_with_caret(first.clone(), cursor.clamp(first.start, first.end), cx));
        self.start_template_with_lookup(Session { stops: vec![ranges], current: 0, end: first.end }, vec![names], cx);
        self.renaming = Some(RenameInPlace { original: text, name: name.to_owned(), undo_depth, caret: cursor });
        true
    }

    /// The name was typed on: one step of Undo with the typing before.
    pub(super) fn join_rename(&mut self, cx: &mut Context<Self>) {
        if let Some(rename) = &self.renaming {
            let (depth, caret) = (rename.undo_depth, rename.caret);
            self.state.update(cx, |state, _| state.join_undo_since(depth, caret));
        }
    }

    /// Whether a name is being renamed in place.
    pub(super) fn renaming(&self) -> bool {
        self.renaming.is_some() && self.template.is_some()
    }

    /// The old name back everywhere: the text as it was, in one edit.
    pub(super) fn revert_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.renaming.take() else { return };
        self.template = None;
        self.set_text_back(&rename.original, window, cx);
    }

    /// The text back to `target`, in one edit of what differs.
    pub(crate) fn set_text_back(&mut self, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let prefix = current.bytes().zip(target.bytes()).take_while(|(a, b)| a == b).count();
        let mut prefix = prefix;
        while !current.is_char_boundary(prefix) || !target.is_char_boundary(prefix) {
            prefix -= 1;
        }
        let mut suffix = current.bytes().rev().zip(target.bytes().rev()).take_while(|(a, b)| a == b).count().min(current.len() - prefix).min(target.len() - prefix);
        while suffix > 0 && (!current.is_char_boundary(current.len() - suffix) || !target.is_char_boundary(target.len() - suffix)) {
            suffix -= 1;
        }
        let caret = cursor.min(prefix + target.len() - prefix - suffix);
        self.state.update(cx, |state, cx| {
            state.set_selected_range(prefix..current.len() - suffix, cx);
            state.replace(&target[prefix..target.len() - suffix], window, cx);
            state.set_selected_range(caret..caret, cx);
        });
        cx.notify();
    }

    /// Escape while renaming: the old name back.
    pub(super) fn rename_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.renaming() {
            return false;
        }
        self.revert_rename(window, cx);
        true
    }

    /// Enter while renaming: done, the caret where it is; a name that isn't
    /// one goes back to the old.
    pub(super) fn rename_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.renaming() {
            return false;
        }
        if let Some(name) = self.rename_lookup_choice(cx) {
            self.pick_lookup(name, window, cx);
        }
        let typed = self.renamed_name(cx);
        if self.renaming.as_ref().is_some_and(|r| r.name != typed && !r.accepts(&self.path, &typed)) {
            self.revert_rename(window, cx);
            Self::hint("Rename", "Inserted identifier is not valid", window, cx);
            return true;
        }
        self.template = None;
        self.finish_rename(typed, cx);
        cx.notify();
        true
    }

    /// The rename here is done with `typed`: the other files' uses follow.
    fn finish_rename(&mut self, typed: String, cx: &mut Context<Self>) {
        let Some(rename) = self.renaming.take() else { return };
        if rename.name != typed {
            cx.emit(super::FileEditorEvent::RenamedInPlace { old: rename.name, new: typed, before: rename.original });
        }
    }

    /// After a rename here reached other files (the workspace calls this
    /// once they are renamed), Undo while the text is as it is now undoes
    /// the whole rename, as IntelliJ's global undo of the refactoring.
    pub(crate) fn expect_undo_rename(&mut self, cx: &Context<Self>) {
        self.global_undo = Some(self.text(cx));
    }

    /// Undo: the rename the text is right after, undone everywhere (asked
    /// first, by the workspace). False when this is an ordinary undo.
    pub(super) fn undo_rename(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(after) = &self.global_undo else { return false };
        if *after != self.text(cx) {
            return false;
        }
        cx.emit(super::FileEditorEvent::UndoRename);
        true
    }

    /// After that rename was undone everywhere, Redo while the text is as
    /// it is now redoes it, as IntelliJ's redo of a global command.
    pub(crate) fn expect_redo_rename(&mut self, cx: &Context<Self>) {
        self.global_redo = Some(self.text(cx));
    }

    /// Redo: the undone rename the text is right after, redone everywhere
    /// (asked first, by the workspace). False when this is an ordinary redo.
    pub(super) fn redo_rename(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(after) = &self.global_redo else { return false };
        if *after != self.text(cx) {
            return false;
        }
        cx.emit(super::FileEditorEvent::RedoRename);
        true
    }

    /// The name as typed so far.
    pub(super) fn renamed_name(&self, cx: &Context<Self>) -> String {
        self.template_places().and_then(|p| p.first().cloned()).and_then(|r| self.state.read(cx).value().get(r).map(str::to_owned)).unwrap_or_default()
    }

    /// The template ended another way while renaming (Tab, or an edit
    /// elsewhere): IntelliJ finishes the rename as Enter does. `typed` is
    /// the name the template last had; one that isn't valid renames nothing
    /// more.
    pub(super) fn rename_ended(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.renaming.as_ref() else { return };
        if rename.name != typed && !rename.accepts(&self.path, &typed) {
            self.renaming = None;
            Self::hint("Rename", "Inserted identifier is not valid", window, cx);
            return;
        }
        self.finish_rename(typed, cx);
    }
}
