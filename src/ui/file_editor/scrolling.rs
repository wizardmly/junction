//! Editor Actions › Scroll Up / Scroll Down (Ctrl+↑ / Ctrl+↓; no default
//! key on macOS, where ⌃↑ / ⌃↓ are Previous / Next Method), IntelliJ's
//! `ScrollUpAction` / `ScrollDownAction`: the view moves one line and the
//! caret stays. And Move Caret to Page Top / Bottom (Ctrl+PgUp /
//! Ctrl+PgDn, ⌘PgUp / ⌘PgDn on macOS; Shift extends the selection),
//! IntelliJ's `PageTopAction` / `PageBottomAction`. And Scroll to Center
//! (Ctrl+M, ⌃L on macOS), IntelliJ's `ScrollToCenterAction`.

use gpui_kit::{Context, KeyBinding, Window, actions};

use super::FileEditor;

actions!(
    file_editor,
    [ScrollUp, ScrollDown, PageTop, PageBottom, PageTopWithSelection, PageBottomWithSelection, ScrollToCenter]
);

pub fn bindings(context: &'static str) -> Vec<KeyBinding> {
    let mac = cfg!(target_os = "macos");
    let mut keys = vec![
        KeyBinding::new(if mac { "cmd-pageup" } else { "ctrl-pageup" }, PageTop, Some(context)),
        KeyBinding::new(if mac { "cmd-pagedown" } else { "ctrl-pagedown" }, PageBottom, Some(context)),
        KeyBinding::new(if mac { "cmd-shift-pageup" } else { "ctrl-shift-pageup" }, PageTopWithSelection, Some(context)),
        KeyBinding::new(if mac { "cmd-shift-pagedown" } else { "ctrl-shift-pagedown" }, PageBottomWithSelection, Some(context)),
        KeyBinding::new(if mac { "ctrl-l" } else { "ctrl-m" }, ScrollToCenter, Some(context)),
    ];
    if !mac {
        keys.push(KeyBinding::new("ctrl-up", ScrollUp, Some(context)));
        keys.push(KeyBinding::new("ctrl-down", ScrollDown, Some(context)));
    }
    keys
}

impl FileEditor {
    pub(crate) fn scroll_lines(&mut self, lines: isize, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.scroll_by_lines(lines, cx));
    }

    pub(crate) fn scroll_to_center(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.scroll_caret_to_center(cx));
    }

    pub(crate) fn page_edge(&mut self, bottom: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.move_caret_to_page_edge(bottom, select, window, cx));
    }
}
