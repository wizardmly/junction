//! The editor area with no file open: IntelliJ's `EditorEmptyTextPainter`
//! hints (`DefaultEditorEmptyTextProvider`), and files dropped on it open.

use super::*;

/// The hints, as IntelliJ lists them: the action and its shortcut. Project
/// View only while the Project tool window is hidden.
pub(super) fn hints(project_visible: bool) -> Vec<(&'static str, &'static str)> {
    let mac = cfg!(target_os = "macos");
    let mut lines = vec![("Search Everywhere", if mac { "Double ⇧" } else { "Double Shift" })];
    if !project_visible {
        lines.push(("Project View", if mac { "⌘1" } else { "Alt+1" }));
    }
    lines.push(("Go to File", if mac { "⇧⌘O" } else { "Ctrl+Shift+N" }));
    lines.push(("Recent Files", if mac { "⌘E" } else { "Ctrl+E" }));
    lines
}

impl Workspace {
    pub(super) fn render_empty_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.palette().dark;
        // `EditorEmptyTextPainter.createTextPainter`: Editor.foreground's
        // fallback and Editor.shortcutForeground's, 16px, 1.8 line spacing.
        let (text, shortcut): (gpui_kit::Hsla, gpui_kit::Hsla) =
            if dark { (gpui_kit::rgb(0xa0a0a0).into(), gpui_kit::rgb(0x589df6).into()) } else { (gpui_kit::rgb(0x505050).into(), gpui_kit::rgb(0x52639b).into()) };
        let mut lines = v_flex().text_size(px(16.)).line_height(px(16. * 1.8)).text_color(text);
        for (action, keys) in hints(self.tools.is_open(ToolWindow::Project)) {
            // The active keymap's shortcut; no line for an action without one.
            let bound = match action {
                "Project View" => "workspace::ToggleProjectWindow",
                "Go to File" => "workspace::GotoFile",
                "Recent Files" => "workspace::RecentFiles",
                _ => "",
            };
            let keys = match crate::ui::keymap::first_shortcut(bound, cx) {
                Some(Some(keys)) => keys,
                Some(None) => continue,
                None => keys.to_owned(),
            };
            lines = lines.child(h_flex().gap(px(5.)).child(action).child(div().text_color(shortcut).child(keys)));
        }
        lines = lines.child("Drop files here to open them");
        div()
            .id("empty-editor")
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            // The block's top at 3/8 of the height, as IntelliJ places it.
            .child(div().h(gpui_kit::relative(0.375)).flex_shrink_0())
            .child(lines)
            .on_drop(cx.listener(|this, paths: &gpui_kit::ExternalPaths, window, cx| {
                let root = this.model.read(cx).repository().map(|r| r.root().to_path_buf());
                for path in paths.paths().iter().filter(|p| p.is_file()) {
                    let path = match root.as_deref().and_then(|r| path.strip_prefix(r).ok()) {
                        Some(inside) => inside.to_string_lossy().replace('\\', "/"),
                        None => path.to_string_lossy().into_owned(),
                    };
                    this.open_file(path, None, window, cx);
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::hints;

    #[test]
    fn project_view_only_while_hidden() {
        assert_eq!(hints(true).iter().map(|h| h.0).collect::<Vec<_>>(), ["Search Everywhere", "Go to File", "Recent Files"]);
        assert_eq!(hints(false)[1].0, "Project View");
    }
}
