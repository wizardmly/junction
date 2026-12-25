//! Quick Documentation from the keyboard, as IntelliJ's Ctrl+Q (F1 on
//! macOS): the hover's documentation for the symbol at the caret, shown at
//! once and kept open while the pointer moves. It goes on Escape, a click
//! elsewhere, focus leaving the editor or the caret moving. With the
//! completion list open it is the selected item's, beside the list.

use gpui_kit::{Context, Window};

use super::FileEditor;

impl FileEditor {
    pub(super) fn show_quick_doc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // In the completion list: the selected item's documentation beside
        // it (IntelliJ's `LookupPopupContext`).
        if self.state.update(cx, |state, cx| state.show_completion_docs(cx)) {
            return;
        }
        let caret = self.state.read(cx).cursor();
        self.quick_doc_caret = Some(caret);
        self.state.update(cx, |state, cx| state.show_hover_at(caret, window, cx));
    }

    /// Follows the editor: a moved caret closes the documentation.
    pub(super) fn follow_quick_doc(&mut self, cx: &mut Context<Self>) {
        let Some(caret) = self.quick_doc_caret else {
            return;
        };
        let state = self.state.read(cx);
        if !state.is_hover_pinned() {
            // Closed by a click, by blur, or nothing was found.
            self.quick_doc_caret = None;
        } else if state.cursor() != caret {
            self.quick_doc_caret = None;
            self.state.update(cx, |state, cx| state.clear_hover_state(cx));
        }
    }

    /// Escape closes the documentation first.
    pub(super) fn close_quick_doc(&mut self, cx: &mut Context<Self>) -> bool {
        if self.quick_doc_caret.take().is_none() || !self.state.read(cx).is_hover_pinned() {
            // The mouse's popup goes too, and Escape does what it does.
            self.state.update(cx, |state, cx| state.close_hover_popup(cx));
            return false;
        }
        self.state.update(cx, |state, cx| state.clear_hover_state(cx));
        true
    }
}
