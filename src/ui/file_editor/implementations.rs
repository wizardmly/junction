//! Go to Implementation(s), as IntelliJ's Ctrl+Alt+B (⌥⌘B on macOS): from
//! an interface, class or method (its declaration or a use), straight to
//! its one implementation, or a "Choose Implementation of …" popup under
//! the caret listing them, the gutter markers' popup.

use gpui_kit::{point, px, Context, Window};

use super::{FileEditor, FileEditorEvent};

impl FileEditor {
    pub(crate) fn goto_implementation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let task = index.read(cx).implementations(self.path.clone(), text, offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let found = task.await;
            this.update_in(cx, |this, window, cx| match found {
                Some((title, targets)) if !targets.is_empty() => {
                    let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map_or_else(|| window.mouse_position(), |b| b.bottom_left() + point(px(0.), px(4.)));
                    cx.emit(FileEditorEvent::ChooseTargets { title, targets, at });
                }
                Some(_) => Self::hint("Go to Implementation", "No implementations found", window, cx),
                None => Self::hint("Go to Implementation", "Cannot find declaration to go to", window, cx),
            })
            .ok();
        })
        .detach();
    }
}
