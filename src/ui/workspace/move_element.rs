//! Refactor › Move (F6) in an editor: a Kotlin file's top-level
//! declarations into another file or package, as Android Studio's Move
//! dialog; elsewhere the file's own Move.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, AppContext as _, Context, ParentElement as _, Styled as _, Window, div, px};

use crate::index::move_declarations::{self, Moved, Request};
use crate::infra::project_files::DiskFiles;
use crate::ui::dialogs;
use crate::usecase::rename_symbol::Renamed;

use super::files::{RenamedInPlace, problems_detected};
use super::{Front, Workspace};

impl Workspace {
    /// F6 with the caret at `offset` of `text`, the editor's `path`.
    pub(super) fn move_element(&mut self, path: String, text: String, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        if std::path::Path::new(&path).is_absolute() {
            return;
        }
        let declarations = if path.ends_with(".kt") { move_declarations::declarations(&text) } else { Vec::new() };
        let Some(at) = move_declarations::declaration_at(&declarations, offset) else {
            // Anywhere else F6 moves the file.
            let Front::Editor(ix) = self.front else { return };
            if let Some(target) = self.tab_target(ix, cx.entity().downgrade(), cx) {
                crate::ui::file_menus::move_or_copy(&target, false, window, cx);
            }
            return;
        };
        self.save_all_editors(cx);
        let package = crate::domain::imports::header(&text).package;
        let mut name = declarations[at].name.clone();
        if let Some(first) = name.chars().next() {
            name.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
        }
        let package_input = cx.new(|cx| InputState::new(window, cx).default_value(package.clone()));
        let name_input = cx.new(|cx| InputState::new(window, cx).default_value(format!("{name}.kt")));
        let picked = Rc::new(RefCell::new((0..declarations.len()).map(|i| i == at).collect::<Vec<_>>()));
        let labels: Vec<String> = declarations.iter().map(|d| d.label()).collect();
        let workspace = cx.entity().downgrade();
        let handle = window.window_handle();
        let focus = package_input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let label = |text: &'static str| div().w(px(90.)).flex_none().text_sm().child(text);
            let row = |text: &'static str, input: &gpui_kit::Entity<InputState>| gpui_kit::component::h_flex().gap_2().child(label(text)).child(div().flex_1().child(Input::new(input)));
            let list = labels.iter().enumerate().map(|(i, text)| {
                let toggle = picked.clone();
                Checkbox::new(("move-declaration", i)).label(text.clone()).checked(picked.borrow().get(i) == Some(&true)).on_click(move |checked: &bool, window, _| {
                    if let Some(slot) = toggle.borrow_mut().get_mut(i) {
                        *slot = *checked;
                    }
                    window.refresh();
                })
            });
            let body = gpui_kit::component::v_flex()
                .gap_2()
                .child(row("Package:", &package_input))
                .child(row("File name:", &name_input))
                .child(div().text_sm().child("Move declarations:"))
                .child(gpui_kit::component::v_flex().gap_1().pl_2().children(list));
            let (package_input, name_input, picked) = (package_input.clone(), name_input.clone(), picked.clone());
            let (workspace, root, path, text) = (workspace.clone(), root.clone(), path.clone(), text.clone());
            dialog.title("Move").w(px(520.)).child(body).footer(dialogs::footer("Refactor")).on_ok(move |_, _, cx| {
                let package = package_input.read(cx).value().trim().trim_matches('.').to_owned();
                let mut name = name_input.read(cx).value().trim().to_owned();
                if !name.is_empty() && !name.ends_with(".kt") {
                    name.push_str(".kt");
                }
                let picked: Vec<usize> = picked.borrow().iter().enumerate().filter_map(|(i, on)| on.then_some(i)).collect();
                if picked.is_empty() || name.is_empty() || name.contains(['/', '\\']) || package.contains(['/', '\\', ' ']) {
                    return false;
                }
                let old = crate::domain::imports::header(&text).package;
                let target = move_declarations::target_file(&path, &old, &package, &name);
                if target == path {
                    return false;
                }
                // An existing file keeps its own package.
                let package = std::fs::read_to_string(root.join(&target)).map_or(package, |t| crate::domain::imports::header(&t).package);
                let request = Request { path: path.clone(), text: text.clone(), picked, target, package };
                let workspace = workspace.clone();
                // The dialog's OK runs while its window is being updated; act once that's done.
                cx.defer(move |cx| {
                    handle.update(cx, |_, window, cx| workspace.update(cx, |this, cx| this.move_picked(request, window, cx)).ok()).ok();
                });
                true
            })
        });
        dialogs::focus_input(&focus, window, cx);
    }

    fn move_picked(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let everything = request.picked.len() == move_declarations::declarations(&request.text).len();
        // The whole file under its own name: the file itself moves.
        if everything && request.path.rsplit('/').next() == request.target.rsplit('/').next() && !root.join(&request.target).exists() {
            if let Some(dir) = root.join(&request.target).parent() {
                std::fs::create_dir_all(dir).ok();
            }
            return self.move_code(vec![(request.path, request.target)], window, cx);
        }
        let label = move_declarations::declarations(&request.text).get(request.picked[0]).map(|d| d.name.clone()).unwrap_or_default();
        let what = match request.picked.len() {
            1 => format!("\u{2018}{label}\u{2019}"),
            many => format!("{many} declarations"),
        };
        let (source, target) = (request.path.clone(), request.target.clone());
        let task = self.code_index.read(cx).move_declarations(request, cx);
        cx.spawn_in(window, async move |this, cx| {
            let moved = task.await;
            this.update_in(cx, |this, window, cx| {
                if moved.conflicts.is_empty() {
                    return this.write_moved(moved, source, target, what, window, cx);
                }
                let conflicts = moved.conflicts.clone();
                let workspace = cx.entity().downgrade();
                let moved = RefCell::new(Some((moved, source, target, what)));
                let run = Rc::new(move |window: &mut Window, cx: &mut App| {
                    let Some((moved, source, target, what)) = moved.borrow_mut().take() else { return };
                    workspace.update(cx, |this, cx| this.write_moved(moved, source, target, what, window, cx)).ok();
                });
                problems_detected(conflicts, run, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn write_moved(&mut self, moved: Moved, source: String, target: String, what: String, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let Some(root) = model.project_root().map(|r| r.to_path_buf()) else { return };
        let files = DiskFiles { root, repository: model.project_repository().cloned() };
        self.save_all_editors(cx);
        let renamed = match crate::usecase::rename_symbol::move_declarations(&files, moved.edits, moved.created, moved.deleted) {
            Ok(renamed) => renamed,
            Err(message) => return window.push_notification(Notification::error(message).title("Move"), cx),
        };
        let emptied = renamed.deleted.contains(&source);
        self.follow_created(&renamed, false, window, cx);
        // An emptied file's declarations went into one there already.
        if emptied && !renamed.created.contains(&target) && self.close_tabs_of(&source, cx) {
            self.open_file(target.clone(), None, window, cx);
        }
        let changed = renamed.changed.clone();
        self.files_changed(changed.clone(), window, cx);
        self.code_index.update(cx, |index, cx| index.refresh(cx));
        // Ctrl+Z in an editor the move rewrote undoes all of it.
        if let Some(editor) = self.editor().cloned() {
            let path = editor.read(cx).path().to_owned();
            if changed.contains(&path) {
                editor.update(cx, |e, cx| e.expect_undo_rename(cx));
                self.renamed_in_place = Some(RenamedInPlace { path, before: None, after: None, label: format!("Moving {what}"), files: files.clone(), renamed: renamed.clone() });
                self.undone_rename = None;
            }
        }
        self.offer_refactoring_undo(files, renamed, "Move", format!("Moved {what}"), window, cx);
    }

    /// The tabs of a file Move made from the one it emptied: on to the new
    /// one, or, undoing, back; a new file's own tabs go when it is undone.
    pub(super) fn follow_created(&mut self, renamed: &Renamed, undo: bool, window: &mut Window, cx: &mut Context<Self>) {
        for (ix, made) in renamed.created.iter().enumerate() {
            match renamed.deleted.get(ix) {
                Some(emptied) if undo => self.retarget_tabs(made, emptied, window, cx),
                Some(emptied) => self.retarget_tabs(emptied, made, window, cx),
                None if undo => {
                    self.close_tabs_of(made, cx);
                }
                None => {}
            }
        }
    }

    /// Closes the file's tabs without writing it; whether there were any.
    fn close_tabs_of(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        let open: Vec<usize> = (0..self.editors.len()).filter(|&i| {
            let e = self.editors[i].view.read(cx);
            e.revision().is_none() && e.path() == path
        }).collect();
        for &ix in open.iter().rev() {
            self.remove_tab(ix, cx);
        }
        !open.is_empty()
    }
}
