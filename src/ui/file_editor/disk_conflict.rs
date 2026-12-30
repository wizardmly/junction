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
use gpui_kit::{App, Context, Entity, Global, ParentElement as _, Styled as _, Window, div, px};

use super::FileEditor;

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
        let disk = String::from_utf8_lossy(&std::fs::read(self.disk_path()).ok()?).into_owned();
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
                editor.saved = disk;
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
        dialog
            .title("File Cache Conflict")
            .w(px(520.))
            .overlay_closable(false)
            .child(div().text_sm().child(message.clone()))
            .footer(crate::ui::dialogs::ok_cancel(DialogFooter::new().gap_2(), ok, cancel))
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
