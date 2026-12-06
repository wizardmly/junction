//! IntelliJ's `FileDocumentManager.saveAllDocuments()`: every open editor's
//! unsaved text written to disk, before a build, a run, a test run or a
//! commit, and when the window loses focus ("Save files when switching to
//! a different application", on by default).

use gpui_kit::{App, Global, WeakEntity};

use super::FileEditor;

#[derive(Default)]
struct OpenDocuments(Vec<WeakEntity<FileEditor>>);

impl Global for OpenDocuments {}

/// Keeps track of an editor for [`save_all_documents`].
pub(super) fn register(editor: WeakEntity<FileEditor>, cx: &mut App) {
    let open = cx.default_global::<OpenDocuments>();
    open.0.retain(|e| e.upgrade().is_some());
    open.0.push(editor);
}

/// Saves every open editor now. Not from inside an editor's own update
/// (a click in its gutter): use [`save_all_documents`] there.
pub fn save_all_documents_now(cx: &mut App) {
    let editors: Vec<_> = cx.try_global::<OpenDocuments>().map(|o| o.0.iter().filter_map(|e| e.upgrade()).collect()).unwrap_or_default();
    for editor in editors {
        editor.update(cx, |e, cx| e.save_now(cx));
    }
}

/// Saves every open editor once the current update is done, so it can be
/// called from anywhere, an editor's own handlers included. A build or a
/// test run started meanwhile takes seconds before it reads a source.
pub fn save_all_documents(cx: &mut App) {
    cx.defer(save_all_documents_now);
}
