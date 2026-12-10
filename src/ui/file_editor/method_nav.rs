//! Navigate › Navigate in File › Next / Previous Method (Alt+↓ / Alt+↑,
//! ⌃↓ / ⌃↑ on macOS), as IntelliJ's MethodDownHandler / MethodUpHandler;
//! the stops come from `index::method_nav`. A jump goes into the
//! navigation history, so Back returns.

use gpui_kit::{AppContext as _, Context, KeyBinding, Window, actions};

use super::{FileEditor, FileEditorEvent};

actions!(file_editor, [MethodDown, MethodUp]);

pub fn bindings(context: &'static str) -> [KeyBinding; 2] {
    let mac = cfg!(target_os = "macos");
    [
        KeyBinding::new(if mac { "ctrl-down" } else { "alt-down" }, MethodDown, Some(context)),
        KeyBinding::new(if mac { "ctrl-up" } else { "alt-up" }, MethodUp, Some(context)),
    ]
}

impl FileEditor {
    pub(crate) fn method_up_down(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(lang) = crate::index::lang::Lang::from_path(&self.path) else { return };
        let text = self.text(cx);
        let caret_line = self.state.read(cx).cursor_position().line;
        let path = self.path.clone();
        let stops = cx.background_spawn(async move { crate::index::method_nav::stops(lang, &text) });
        cx.spawn_in(window, async move |this, cx| {
            let stops = stops.await;
            let Some((line, col)) = crate::index::method_nav::target(&stops, caret_line, down) else { return };
            this.update(cx, |_, cx| {
                let target = crate::index::nav::Target { path, line, col, name: String::new(), label: String::new(), container: None };
                cx.emit(FileEditorEvent::Navigate { targets: vec![target], at: None });
            })
            .ok();
        })
        .detach();
    }
}
