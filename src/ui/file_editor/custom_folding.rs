//! Navigate › Navigate in File › Custom Folding… (Ctrl+Alt+., ⌥⌘. on
//! macOS), as IntelliJ's `GotoCustomRegionAction`: a popup of the file's
//! custom regions (`//region Name`, `//<editor-fold desc="Name">`); the one
//! chosen puts the caret at its opening comment, centered, and goes into
//! the navigation history. A file without any says so.

use gpui_kit::{Context, KeyBinding, Window, actions};

use super::FileEditor;

actions!(file_editor, [GotoCustomRegion]);

pub fn bindings(context: &'static str) -> [KeyBinding; 1] {
    let mac = cfg!(target_os = "macos");
    [KeyBinding::new(if mac { "alt-cmd-." } else { "ctrl-alt-." }, GotoCustomRegion, Some(context))]
}

impl FileEditor {
    pub(crate) fn goto_custom_region(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let text = state.text();
        let regions: Vec<_> = gpui_kit::component::input::custom_regions_with_names(text)
            .into_iter()
            .map(|(fold, name)| (fold.start_line, fold.end_line, name))
            .collect();
        if regions.is_empty() {
            Self::hint("Go to Custom Folding", "There are no custom foldings in the current file.", window, cx);
            return;
        }
        // The opening comment's first character.
        let rows = crate::domain::custom_folding::popup_rows(&regions)
            .into_iter()
            .map(|(line, label)| {
                use gpui_kit::component::input::RopeExt as _;
                let start = text.line_start_offset(line);
                let indent = text.slice_line(line).to_string().chars().take_while(|c| c.is_whitespace()).map(char::len_utf8).sum::<usize>();
                (start + indent, label)
            })
            .collect();
        self.choose_custom_region(rows, window, cx);
    }

    /// The chosen region: the caret at `offset` alone, no selection, the
    /// line centered (`navigateTo`), and the place left in the history.
    pub(super) fn go_to_custom_region(&mut self, offset: usize, _: &mut Window, cx: &mut Context<Self>) {
        let (line, col) = self.cursor(cx);
        cx.emit(super::FileEditorEvent::JumpedFrom { line, col });
        self.state.update(cx, |state, cx| {
            state.set_selected_range(offset..offset, cx);
            state.scroll_caret_on_layout(gpui_kit::component::input::CaretScroll::Center, cx);
        });
        cx.notify();
    }
}
