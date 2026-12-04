//! A collapsed region the caret moves into opens, as in IntelliJ: Go to
//! Line, Go to Declaration or a search hit inside the folded imports shows
//! the line instead of leaving the caret hidden. Folding a region around a
//! caret that stays put (a click on the gutter arrow) keeps it folded.

use gpui_kit::Context;

use super::FileEditor;

impl FileEditor {
    pub(super) fn follow_folds(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let caret = state.cursor();
        if self.fold_caret == caret {
            return;
        }
        self.fold_caret = caret;
        let position = state.cursor_position();
        self.state.update(cx, |state, cx| {
            state.unfold_at(position, cx);
        });
    }
}
