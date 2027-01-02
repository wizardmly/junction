//! IntelliJ's `MemoryDiskConflictResolver`: a file with unsaved text that
//! another program (a terminal, git, an agent) also wrote asks which to
//! keep, "File Cache Conflict", instead of one silently replacing the other.

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogAction, DialogClose, DialogFooter},
};
use gpui_kit::{App, AppContext as _, Context, Entity, Global, ParentElement as _, Styled as _, Window, div, px};

use super::FileEditor;
use crate::domain::line_edit::into_lf;
use crate::ui::diff_view::{DiffSource, DiffView};

/// The files being asked about: their editors in both splits, and every
/// save while the dialog is up, ask once.
#[derive(Default)]
struct Asking(HashSet<PathBuf>);

impl Global for Asking {}

impl FileEditor {
    /// What another program wrote over the file while it has unsaved changes
    /// here: neither the text that was loaded nor the one shown.
    pub(super) fn disk_conflict(&self, cx: &App) -> Option<String> {
        if !self.is_dirty(cx) || self.error.is_some() {
            return None;
        }
        let disk = into_lf(String::from_utf8_lossy(&std::fs::read(self.disk_path()).ok()?).into_owned());
        (disk != self.saved && *self.state.read(cx).text() != disk.as_str()).then_some(disk)
    }

    /// Shows the dialog, unless it is up for this file. Nothing is written
    /// meanwhile.
    pub(super) fn ask_about_disk(&mut self, cx: &mut Context<Self>) {
        if !cx.default_global::<Asking>().0.insert(self.disk_path()) {
            return;
        }
        let editor = cx.entity();
        cx.defer(move |cx| {
            let window = cx.active_window().or_else(|| cx.windows().into_iter().next());
            let shown = window.is_some_and(|window| window.update(cx, |_, window, cx| open(editor.clone(), window, cx)).is_ok());
            if !shown {
                let path = editor.read(cx).disk_path();
                cx.default_global::<Asking>().0.remove(&path);
            }
        });
    }
}

/// `load`: the file system's text replaces the editor's (Undo brings it
/// back). Else the editor's is written over the file.
fn answer(editor: &Entity<FileEditor>, load: bool, window: &mut Window, cx: &mut App) {
    let path = editor.read(cx).disk_path();
    cx.default_global::<Asking>().0.remove(&path);
    let disk = std::fs::read(&path).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    editor.update(cx, |editor, cx| match disk {
        Some(disk) if load => editor.take_from_disk(disk, true, window, cx),
        disk => {
            // What is on disk now is known and given up: written at once, as
            // the tab may be gone.
            if let Some(disk) = disk {
                editor.saved = into_lf(disk);
            }
            editor.save_now(cx);
        }
    });
    editor.update(cx, |_, cx| cx.emit(super::FileEditorEvent::TextChanged));
}

fn open(editor: Entity<FileEditor>, window: &mut Window, cx: &mut App) {
    let path = editor.read(cx).disk_path();
    let message = format!("Changes have been made to '{}' in memory and on disk.", path.display());
    window.open_dialog(cx, move |dialog, _, _| {
        let (load, keep) = (editor.clone(), editor.clone());
        let ok = DialogAction::new().child(Button::new("conflict-load").label("Load File System Changes").primary());
        let cancel = DialogClose::new().child(Button::new("conflict-keep").label("Keep Memory Changes").outline());
        let shown = editor.clone();
        let difference = Button::new("conflict-diff")
            .label("Show Difference")
            .outline()
            .on_click(move |_, window, cx| show_difference(&shown, window, cx));
        // After the other two, as IntelliJ's `DialogBuilder` adds it.
        let footer = DialogFooter::new().gap_2();
        let footer = if crate::ui::dialogs::CANCEL_LAST {
            crate::ui::dialogs::ok_cancel(footer, ok, cancel).child(difference)
        } else {
            crate::ui::dialogs::ok_cancel(footer.child(difference), ok, cancel)
        };
        dialog
            .title("File Cache Conflict")
            .w(px(520.))
            .overlay_closable(false)
            .child(div().text_sm().child(message.clone()))
            .footer(footer)
            .on_ok(move |_, window, cx| {
                answer(&load, true, window, cx);
                true
            })
            .on_cancel(move |_, window, cx| {
                answer(&keep, false, window, cx);
                true
            })
    });
}

/// Show Difference: the file system's text against the editor's, over the
/// conflict dialog. Save Memory Content keeps the editor's and closes both;
/// Cancel goes back to the question.
fn show_difference(editor: &Entity<FileEditor>, window: &mut Window, cx: &mut App) {
    let file = editor.read(cx);
    let path = file.disk_path();
    let (repository, own) = file.source();
    let memory = file.state.read(cx).text().to_string();
    let disk = into_lf(std::fs::read(&path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default());
    let source = DiffSource::Texts {
        path: own,
        old: disk,
        new: memory,
        old_title: "File system content".to_owned(),
        new_title: "Memory content".to_owned(),
    };
    let diff = cx.new(DiffView::new);
    diff.update(cx, |view, cx| {
        view.set_in_window();
        view.show(repository, source, cx);
    });
    let title = format!("File Cache Conflict {}", path.display());
    let editor = editor.clone();
    let size = window.viewport_size();
    let (width, height) = (size.width - px(160.), size.height - px(240.));
    window.open_dialog(cx, move |dialog, _, _| {
        let keep = editor.clone();
        let ok = DialogAction::new().child(Button::new("conflict-save").label("Save Memory Content").primary());
        let cancel = DialogClose::new().child(Button::new("conflict-diff-cancel").label("Cancel").outline());
        dialog
            .title(title.clone())
            .w(width)
            .overlay_closable(false)
            .child(div().h(height).child(diff.clone()))
            .footer(crate::ui::dialogs::ok_cancel(DialogFooter::new().gap_2(), ok, cancel))
            .on_ok(move |_, window, cx| {
                let keep = keep.clone();
                // This dialog closes on return; then the question under it.
                window.defer(cx, move |window, cx| {
                    window.close_dialog(cx);
                    answer(&keep, false, window, cx);
                });
                true
            })
    });
}
