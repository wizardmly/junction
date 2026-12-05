//! Show Usages from the keyboard, as IntelliJ's Ctrl+Alt+F7 (⌥⌘F7 on
//! macOS, Ctrl+Alt+7 on Linux): the usages of the symbol at the caret in a popup under it, from
//! a declaration or from any of its usages. One usage jumps straight there.

use gpui_kit::{point, px, Context};

use super::{FileEditor, FileEditorEvent};

/// IntelliJ's keymap for this platform. On Linux ("Default for XWin") it
/// is Ctrl+Alt+7, as X turns Ctrl+Alt+F7 into a virtual terminal switch.
pub(crate) const KEYSTROKE: &str = if cfg!(target_os = "macos") {
    "cmd-alt-f7"
} else if cfg!(target_os = "windows") {
    "ctrl-alt-f7"
} else {
    "ctrl-alt-7"
};

/// [`KEYSTROKE`] as menus show it, before macOS symbols.
pub(crate) const LABEL: &str = if cfg!(target_os = "windows") || cfg!(target_os = "macos") { "Ctrl+Alt+F7" } else { "Ctrl+Alt+7" };

impl FileEditor {
    pub(crate) fn show_usages(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let at = self.state.read(cx).range_to_bounds(&(offset..offset)).map(|b| b.bottom_left() + point(px(0.), px(4.)));
        cx.emit(FileEditorEvent::ShowUsages { text, offset, at });
    }
}
