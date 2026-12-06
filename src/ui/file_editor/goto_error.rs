//! Next / Previous Highlighted Error (F2 / Shift+F2): moves the caret to
//! the next problem in the file and shows its description there, as
//! IntelliJ does.

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::{Context, KeyBinding, Window, actions};

use super::FileEditor;

actions!(file_editor, [GotoNextError, GotoPreviousError]);

pub fn bindings(context: &'static str) -> [KeyBinding; 2] {
    [KeyBinding::new("f2", GotoNextError, Some(context)), KeyBinding::new("shift-f2", GotoPreviousError, Some(context))]
}

impl FileEditor {
    pub(crate) fn goto_error(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let problems = self.problems();
        let at: Vec<_> = problems.iter().map(|p| (p.start, p.severity)).collect();
        let caret = self.state.read(cx).cursor_position();
        let caret = crate::domain::diagnostics::Pos::new(caret.line, caret.character);
        let Some(ix) = crate::domain::goto_error::target(&at, caret, forward) else {
            Self::hint("Problems", "No errors found in this file", window, cx);
            return;
        };
        let start = problems[ix].start;
        self.go_to(start.line, start.col, window, cx);
        // The problem's description at the caret, like hovering it.
        self.state.update(cx, |state, cx| {
            let text = state.text().clone();
            let offset = text.position_to_offset(&gpui_kit::component::input::Position::new(start.line, start.col));
            let entry = state.diagnostics().and_then(|set| set.for_offset(offset)).cloned();
            if let Some(entry) = entry {
                state.present_diagnostic(entry, cx);
            }
        });
        self.error_popup_at = Some(self.state.read(cx).cursor_position());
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
