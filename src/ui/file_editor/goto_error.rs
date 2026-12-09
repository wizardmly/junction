//! Next / Previous Highlighted Error (F2 / Shift+F2): moves the caret to
//! the next problem in the file and shows its description there, as
//! IntelliJ does; Show Error Description (Ctrl+F1, ⌘F1 on macOS) shows the
//! description of the problem at the caret.

use gpui_kit::{Context, KeyBinding, Window, actions};

use super::FileEditor;

actions!(file_editor, [GotoNextError, GotoPreviousError, ShowErrorDescription]);

pub fn bindings(context: &'static str) -> [KeyBinding; 3] {
    [
        KeyBinding::new("f2", GotoNextError, Some(context)),
        KeyBinding::new("shift-f2", GotoPreviousError, Some(context)),
        KeyBinding::new("secondary-f1", ShowErrorDescription, Some(context)),
    ]
}

impl FileEditor {
    pub(crate) fn goto_error(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let problems = self.problems();
        let at: Vec<_> = problems.iter().map(|p| (p.start, p.severity)).collect();
        let caret = self.state.read(cx).cursor_position();
        let caret = crate::domain::diagnostics::Pos::new(caret.line, caret.character);
        let Some(ix) = crate::domain::goto_error::target(&at, caret, forward, crate::settings::Settings::get(cx).diff.next_error_errors_first) else {
            Self::hint("Problems", "No errors found in this file", window, cx);
            return;
        };
        let start = problems[ix].start;
        self.go_to(start.line, start.col, window, cx);
        self.show_error_description(cx);
    }

    /// The description of the problem at the caret (or just before it, at
    /// a problem's end), in the popup hovering it shows; until the caret
    /// moves. Nothing when there's no problem there, as in IntelliJ.
    pub(crate) fn show_error_description(&mut self, cx: &mut Context<Self>) {
        let shown = self.state.update(cx, |state, cx| {
            let offset = state.cursor();
            let entry = state.diagnostics().and_then(|set| set.for_offset(offset).or_else(|| offset.checked_sub(1).and_then(|o| set.for_offset(o)))).cloned();
            let Some(entry) = entry else { return false };
            state.present_diagnostic(entry, cx);
            true
        });
        if shown {
            self.error_popup_at = Some(self.state.read(cx).cursor_position());
        }
    }

    /// Hides the description F2 showed once the caret leaves it.
    pub(super) fn follow_error_popup(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.error_popup_at else { return };
        if self.state.read(cx).cursor_position() != at {
            self.error_popup_at = None;
            self.state.update(cx, |state, cx| state.clear_diagnostic_popover(cx));
        }
    }
}
