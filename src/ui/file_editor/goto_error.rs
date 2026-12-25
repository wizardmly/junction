//! Next / Previous Highlighted Error (F2 / Shift+F2): moves the caret to
//! the next problem in the file and shows its description there, as
//! IntelliJ does; Show Error Description (Ctrl+F1, ⌘F1 on macOS) shows the
//! description of the problem at the caret.

use gpui_kit::component::input::CaretScroll;
use gpui_kit::{Context, KeyBinding, Window, actions};

use super::{FileEditor, lsp_position};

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
        self.go_to_problem(start.line, start.col, forward, window, cx);
        self.show_error_description(cx);
    }

    /// The caret to a problem as `GotoNextErrorHandler.navigateToError`:
    /// when it moves, the view scrolls `CENTER_DOWN` going forward
    /// (`CENTER_UP` going back), so a problem below the third of the view
    /// comes up to it, and a collapsed fold hiding the problem opens.
    fn go_to_problem(&mut self, line: u32, col: u32, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let to = lsp_position(line, col);
        self.state.update(cx, |state, cx| {
            if state.cursor_position() == to {
                return;
            }
            state.set_cursor_position(to, window, cx);
            state.unfold_at(to, cx);
            state.scroll_caret_on_layout(if forward { CaretScroll::CenterDown } else { CaretScroll::CenterUp }, cx);
        });
    }

    /// The description of the problem at the caret (or just before it, at
    /// a problem's end), in the popup hovering it shows; until the caret
    /// moves. Nothing when there's no problem there, as in IntelliJ.
    pub(crate) fn show_error_description(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let caret = state.cursor();
        let at = |offset: usize| state.diagnostics().map(|set| set.most_severe_at(offset)).filter(|d| !d.is_empty()).map(|d| (offset, d));
        let Some((offset, entries)) = at(caret).or_else(|| at(caret.checked_sub(1)?)) else { return };
        let text = self.text(cx);
        let mut fix = self.hover_actions(cx.weak_entity(), &text, offset, &entries, cx);
        // Known at once, unless a language server is asked.
        let actions = futures::FutureExt::now_or_never(&mut fix);
        self.state.update(cx, |state, cx| state.present_diagnostic(entries.clone(), offset, actions.clone().flatten(), cx));
        self.error_popup_at = Some(self.state.read(cx).cursor_position());
        self.error_popup_fix = actions.is_none().then(|| {
            cx.spawn(async move |this, cx| {
                let Some(actions) = fix.await else { return };
                this.update(cx, |this, cx| {
                    this.state.update(cx, |state, cx| {
                        if state.diagnostic_popover().is_some_and(|shown| shown.entries == entries) {
                            state.present_diagnostic(entries, offset, Some(actions), cx);
                        }
                    })
                })
                .ok();
            })
        });
    }

    /// Hides the description F2 showed once the caret leaves it.
    pub(super) fn follow_error_popup(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.error_popup_at else { return };
        if self.state.read(cx).cursor_position() != at {
            self.error_popup_at = None;
            self.error_popup_fix = None;
            self.state.update(cx, |state, cx| state.close_hover_popup(cx));
        }
    }
}
