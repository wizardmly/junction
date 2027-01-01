//! Opening files, diffs and annotations, file actions from the Project and
//! Commit tool windows, and opening repositories.

use super::*;

impl Workspace {
    /// Annotate with Git Blame: opens the file (at `revision`, read-only)
    /// with the annotations in its gutter, as IntelliJ does.
    pub fn annotate(&mut self, path: String, revision: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file(path, revision, window, cx);
        if let Some(editor) = self.editor() {
            editor.update(cx, |editor, cx| editor.show_annotations(cx));
        }
    }

    /// Show History: a Log tab for one file, following renames, as IntelliJ's "History: name" tab.
    /// Opens a file in the editor: the working tree (`None`) or a revision, read-only.
    pub fn open_file(&mut self, path: String, revision: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.read(cx).repository().is_none() {
            return;
        }
        // An APK or app bundle opens in the APK Analyzer, as in Android Studio.
        if revision.is_none() && (path.ends_with(".apk") || path.ends_with(".aab")) {
            if let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) {
                return self.open_apk(root.join(&path), cx);
            }
        }
        // A saved Logcat opens in a Logcat tab, as Android Studio imports it.
        if revision.is_none() && path.ends_with(".logcat") {
            if let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) {
                self.tools.open(ToolWindow::Logcat);
                self.logcat_view.update(cx, |l, cx| l.open_file(root.join(&path), window, cx));
                cx.notify();
                return;
            }
        }
        if revision.is_none() {
            self.recent_files.touch(&path);
            // Leaving a file: where we were is a recent location.
            if let Some(here) = self.current_position(cx).filter(|(p, _, _)| *p != path) {
                self.recent_places.visit(here);
            }
        }
        self.open_tab(path, revision, window, cx);
    }

    /// The implementation choosers' popup (with "Open in Find Tool
    /// Window"), and an action after the targets.
    #[allow(clippy::type_complexity)]
    fn choose_targets(
        &mut self,
        title: &str,
        targets: &[crate::index::nav::Target],
        at: gpui_kit::Point<gpui_kit::Pixels>,
        action: Option<(&str, std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.symbol_rows(targets, cx);
        // "Open in Find Tool Window": the same list there.
        let items: Vec<crate::ui::find_view::FoundItem> = targets
            .iter()
            .zip(&rows)
            .map(|(t, r)| crate::ui::find_view::FoundItem {
                title: r.name.clone(),
                deprecated: false,
                detail: [r.package.clone().map(|p| format!("({p})")), Some(r.location.clone())].into_iter().flatten().collect::<Vec<_>>().join("  "),
                icon: r.icon.clone(),
                target: t.clone(),
            })
            .collect();
        let workspace = cx.entity().downgrade();
        let find_title = title.split(" (").next().unwrap_or(title).trim_start_matches("Choose ").to_owned();
        let on_find: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |window, cx| {
            let items = items.clone();
            let find_title = find_title.clone();
            workspace
                .update(cx, |this, cx| {
                    this.find.update(cx, |view, cx| view.show_items(find_title, items, cx));
                    this.show_find_window(window, cx);
                    cx.notify();
                })
                .ok();
        });
        let (mut targets, mut rows) = (targets.to_vec(), rows);
        let mut on_pick = self.picker_callback(cx);
        if let Some((name, run)) = action {
            // A row of its own, picked by its empty path.
            targets.push(crate::index::nav::Target { path: String::new(), line: 0, col: 0, name: name.to_owned(), label: String::new(), container: None });
            rows.push(crate::ui::navigate::SymbolRow {
                name: name.to_owned(),
                package: None,
                icon: crate::ui::as_icons::INTENTION_BULB.into(),
                visibility: None,
                location: String::new(),
                library: false,
                action: true,
            });
            let go = on_pick;
            on_pick = std::rc::Rc::new(move |target, window, cx| if target.path.is_empty() { run(window, cx) } else { go(target, window, cx) });
        }
        crate::ui::navigate::choose_symbol(title.to_owned(), targets, rows, Some(at), on_pick, on_find, window, cx);
    }

    pub(crate) fn on_file_editor_event(&mut self, view: &Entity<FileEditor>, event: &FileEditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FileEditorEvent::TextChanged => self.mirror_to_twin(view, window, cx),
            FileEditorEvent::RunMain { path, class, debug } => {
                let (path, class, debug) = (path.clone(), class.clone(), *debug);
                self.run.update(cx, |r, cx| r.run_main(&path, &class, debug, cx));
            }
            FileEditorEvent::Edited => {
                self.keep_tab(view, cx);
                let editor = view.read(cx);
                if editor.revision().is_none() {
                    let (line, col) = editor.cursor(cx);
                    let path = editor.path().to_owned();
                    // The places in the file move with its lines (a line diff
                    // against the text before, as breakpoints follow).
                    let text = editor.text(cx);
                    if let Some(before) = self.line_texts.insert(path.clone(), text.clone()) {
                        self.recent_places.follow(&path, &before, &text);
                    }
                    self.recent_places.change((path, line, col));
                }
                self.schedule_session_save(cx);
            }
            FileEditorEvent::CopyPathReference => {
                // Copy Reference last, as IntelliJ's popup has it.
                let editor = view.read(cx);
                let (path, lines, reference) = (editor.path().to_owned(), editor.url_lines(cx), editor.reference(cx));
                let model = self.model.clone();
                cx.spawn_in(window, async move |_, cx| {
                    let (reference, _) = reference.await;
                    cx.update(|window, cx| {
                        let mut entries = crate::ui::copy_path::entries(model.read(cx), &[path], Some(lines));
                        entries.push(crate::ui::copy_path::reference_entry(reference));
                        crate::ui::copy_path::open(entries, None, window, cx);
                    })
                    .ok();
                })
                .detach();
            }
            FileEditorEvent::Deleted => {
                // Closed without saving: saving would bring the file back.
                if let Some(ix) = self.editors.iter().position(|t| t.view == *view) {
                    self.remove_tab(ix, cx);
                }
            }
            FileEditorEvent::Navigate { targets, at } => self.navigate(targets.clone(), *at, window, cx),
            FileEditorEvent::JumpedFrom { line, col } => {
                let here = Some((view.read(cx).path().to_owned(), *line, *col));
                self.remember_place(here);
            }
            FileEditorEvent::ChooseTargets { title, targets, at } => {
                if let [target] = targets.as_slice() {
                    self.go_to_target(target.clone(), window, cx);
                } else {
                    self.choose_targets(title, targets, *at, None, window, cx);
                }
            }
            // Go to Test: Create New Test… after the tests, IntelliJ's
            // additional action, alone when there is none.
            FileEditorEvent::ChooseTests { title, targets, at } => {
                let editor = view.downgrade();
                let create: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |window, cx| {
                    editor.update(cx, |e, cx| e.create_test(window, cx)).ok();
                });
                self.choose_targets(title, targets, *at, Some(("Create New Test…", create)), window, cx);
            }
            FileEditorEvent::NoDeclaration { text, offset, at, declaration } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                if *declaration {
                    self.show_usages_popup(path, text.clone(), *offset, *at, window, cx);
                } else {
                    Self::nav_hint("Cannot find declaration to go to", window, cx);
                }
            }
            FileEditorEvent::ShowUsages { text, offset, at } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                self.show_usages_popup(path, text.clone(), *offset, *at, window, cx);
            }
            FileEditorEvent::FindUsages { text, offset } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                let (index, text, offset) = (self.code_index.clone(), text.clone(), *offset);
                let _ = index;
                self.find.update(cx, |view, cx| view.find_usages(path, text, offset, cx));
                self.show_find_window(window, cx);
                cx.notify();
            }
            FileEditorEvent::PreviewRefactoring { word, header, occurrences, run } => {
                let (word, header, occurrences, run) = (word.clone(), header.clone(), occurrences.clone(), run.clone());
                self.find.update(cx, |find, cx| find.show_refactoring(word, header, occurrences, run, cx));
                self.show_find_window(window, cx);
            }
            FileEditorEvent::ShowItems { title, items } => {
                let (title, items) = (title.clone(), items.clone());
                self.find.update(cx, |view, cx| view.show_items(title, items, cx));
                self.show_find_window(window, cx);
                cx.notify();
            }
            FileEditorEvent::ReplaceEverywhere { first } => self.replace_everywhere(first.clone(), window, cx),
            FileEditorEvent::Copy => {
                let Some(ix) = self.editors.iter().position(|t| t.view == *view) else { return };
                if let Some(target) = self.tab_target(ix, cx.entity().downgrade(), cx) {
                    crate::ui::file_menus::move_or_copy(&target, true, window, cx);
                }
            }
            FileEditorEvent::Move { text, offset } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                self.move_element(path, text.clone(), *offset, window, cx);
            }
            FileEditorEvent::Rename { text, offset, dialog } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                self.rename_symbol(path, text.clone(), *offset, *dialog, window, cx);
            }
            FileEditorEvent::RenamedInPlace { old, new, before } => {
                let path = view.read(cx).path().to_owned();
                if !self.in_place_conflicts(&view, &path, old, new, before, window, cx) {
                    self.rename_elsewhere(&path, old, new, before, window, cx);
                }
            }
            FileEditorEvent::UndoRename => {
                let path = view.read(cx).path().to_owned();
                self.undo_rename_in_place(&path, window, cx);
            }
            FileEditorEvent::RedoRename => {
                let path = view.read(cx).path().to_owned();
                self.redo_rename_in_place(&path, window, cx);
            }
            FileEditorEvent::FilesWritten(paths) => {
                let paths = paths.clone();
                self.files_changed(paths, window, cx);
            }
            FileEditorEvent::FilesMoved(moves) => {
                for (from, to) in moves.clone() {
                    self.retarget_tabs(&from, &to, window, cx);
                    self.files_changed(vec![from, to], window, cx);
                }
            }
            FileEditorEvent::CallHierarchy { text, offset } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                let (text, offset) = (text.clone(), *offset);
                match self.hierarchy.update(cx, |view, cx| view.call_hierarchy(path, text, offset, cx)) {
                    Ok(()) => self.tools.open(ToolWindow::Hierarchy),
                    Err(message) => {
                        use gpui_kit::component::WindowExt as _;
                        window.push_notification(gpui_kit::component::notification::Notification::info(message).title("Call Hierarchy"), cx);
                    }
                }
                cx.notify();
            }
            FileEditorEvent::MethodHierarchy { text, offset } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                match self.hierarchy.update(cx, |view, cx| view.method_hierarchy(&path, text, *offset, cx)) {
                    Ok(()) => self.tools.open(ToolWindow::Hierarchy),
                    Err(message) => {
                        use gpui_kit::component::WindowExt as _;
                        window.push_notification(gpui_kit::component::notification::Notification::info(message).title("Method Hierarchy"), cx);
                    }
                }
                cx.notify();
            }
            FileEditorEvent::TypeHierarchy { text, offset } => {
                let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
                match self.code_index.read(cx).type_at(&path, text, *offset) {
                    Some(name) => {
                        let at = self.code_index.read(cx).declaration_at(&path, text, *offset, &name);
                        self.hierarchy.update(cx, |view, cx| view.type_hierarchy(name, at, cx));
                        self.tools.open(ToolWindow::Hierarchy);
                    }
                    None => {
                        use gpui_kit::component::WindowExt as _;
                        window.push_notification(gpui_kit::component::notification::Notification::info("No type at the caret").title("Type Hierarchy"), cx);
                    }
                }
                cx.notify();
            }
            FileEditorEvent::OpenTranslations(path) => {
                let path = path.clone();
                self.open_translations(&path, window, cx);
            }
            FileEditorEvent::Saved(path) => {
                self.mirror_to_twin(view, window, cx);
                let path = path.clone();
                self.reload_translations(&path, cx);
                self.recently_changed.touch(&path);
                self.code_index.update(cx, |index, cx| index.refresh_file(&path, cx));
                if let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) {
                    if self.history_pruned.as_ref() != Some(&root) {
                        self.history_pruned = Some(root.clone());
                        crate::ui::local_history_window::prune(root.clone());
                    }
                    crate::ui::local_history_window::record_file(root.clone(), path.clone(), false);
                    let file = if std::path::Path::new(&path).is_absolute() { std::path::PathBuf::from(&path) } else { root.join(&path) };
                    crate::ui::debug_service::DebugService::global(cx).update(cx, |debug, cx| debug.source_saved(file.clone(), cx));
                    crate::ui::compile_service::CompileService::global(cx).update(cx, |service, cx| service.file_saved(file, cx));
                }
            }
            FileEditorEvent::CreateGist { name, content } => {
                crate::ui::github_dialogs::create_gist(self.model.clone(), vec![(name.clone(), content.clone())], window, cx)
            }
            FileEditorEvent::Annotate { path, revision } => self.annotate(path.clone(), revision.clone(), window, cx),
            FileEditorEvent::ShowHistory(path) => self.show_history(path.clone(), cx),
            FileEditorEvent::LocalSelectionHistory { path, lines } => {
                use crate::ui::local_history_window::{self as lh, Scope};
                let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
                let current = view.read(cx).current_text(cx);
                let scope = Scope::Selection { path: path.clone(), start: lines.0.saturating_sub(1), end: lines.1, current };
                lh::open(root, scope, None, self.model.clone(), cx.entity().downgrade(), window.window_handle(), cx);
            }
            FileEditorEvent::SelectionHistory { path, lines } => {
                let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
                let filter = crate::git::LogFilter {
                    paths: vec![path.clone()],
                    lines: Some(*lines),
                    branches: vec!["HEAD".into()],
                    ..Default::default()
                };
                self.open_log_tab(format!("History for Selection: {name}:{}-{}", lines.0, lines.1), filter, cx);
            }
            FileEditorEvent::SelectCommit(hash) => {
                self.tools.open(ToolWindow::Git);
                self.bottom_tab = BottomTab::Log;
                let hash = hash.clone();
                self.model.update(cx, |m, cx| m.select_hash(Some(hash), cx));
                cx.notify();
            }
            FileEditorEvent::OpenDiff(source) => self.open_diff(source.clone(), cx),
            FileEditorEvent::FilesChanged => self.model.update(cx, |m, cx| m.reload(cx)),
        }
    }

    /// Files changed on disk by Replace: re-index, refresh VCS, reload an unmodified editor.
    /// Files written outside the editors (Local History's Revert).
    pub fn files_changed_on_disk(&mut self, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.files_changed(paths, window, cx);
    }

    /// Android Studio's Translations Editor of the res folder holding a
    /// values file (a project path), else of the project's first module:
    /// every open file saved first, as its edits go to disk.
    pub(super) fn open_translations(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::translations_editor::{TranslationsEditor, TranslationsEvent, res_of};
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let res = res_of(&root.join(path)).or_else(|| first_res(&root));
        let Some(res) = res else {
            window.push_notification(Notification::info("No string resources in this project").title("Translations Editor"), cx);
            return;
        };
        let editors: Vec<_> = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).collect();
        for editor in editors {
            editor.update(cx, |e, cx| e.save_now(cx));
        }
        match &self.translations {
            Some((view, _)) if view.read(cx).covers(&res) => view.update(cx, |v, cx| v.reload(cx)),
            _ => {
                // Every res folder with values, this one first.
                let mut others: Vec<std::path::PathBuf> = crate::infra::resource_scanner::ResFolders { root: root.clone() }
                    .res_dirs()
                    .into_iter()
                    .filter(|r| *r != res && std::fs::read_dir(r).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("values"))))
                    .collect();
                others.sort();
                let label = |r: &std::path::Path| r.strip_prefix(&root).unwrap_or(r).to_string_lossy().replace('\\', "/");
                let folders = std::iter::once(res).chain(others).map(|r| {
                    let l = label(&r);
                    (r, l)
                }).collect();
                let view = cx.new(|cx| TranslationsEditor::new(root.clone(), folders, window, cx));
                let subscription = cx.subscribe_in(&view, window, move |this, _, event: &TranslationsEvent, window, cx| match event {
                    TranslationsEvent::FilesChanged(paths) => {
                        let Some(root) = this.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
                        let paths = paths.iter().filter_map(|p| p.strip_prefix(&root).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).collect();
                        this.files_changed(paths, window, cx);
                    }
                    TranslationsEvent::GoTo(path, line, col) => {
                        let Some(root) = this.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
                        let Ok(path) = path.strip_prefix(&root) else { return };
                        this.open_at(path.to_string_lossy().replace('\\', "/"), *line, *col, window, cx);
                    }
                });
                self.translations = Some((view, subscription));
            }
        }
        self.focus_group(0, cx);
        self.front = Front::Translations;
        cx.notify();
    }

    /// A values file saved in an editor: the Translations Editor follows.
    fn reload_translations(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some((view, _)) = &self.translations else { return };
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        if crate::ui::translations_editor::res_of(&root.join(path)).is_some_and(|res| view.read(cx).covers(&res)) {
            view.update(cx, |v, cx| v.reload(cx));
        }
    }

    /// Local History › Show History for the open file.
    pub(super) fn show_local_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.editor().map(|e| e.read(cx).path().to_owned()) else { return };
        self.show_local_history_of(path, window, cx);
    }

    /// Reformat Code / Optimize Imports on files: an open file's editor
    /// takes the new text as an undoable edit, the others are written.
    pub(super) fn clean_up_files(&mut self, items: &[(String, bool)], clean_up: crate::usecase::clean_up_files::CleanUp, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::project_files::ProjectFiles as _;
        use crate::usecase::clean_up_files as usecase;
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let files = crate::infra::project_files::DiskFiles { root, repository: None };
        let open: Vec<Entity<FileEditor>> = self.open_editors(cx);
        let mut changed = 0;
        let mut by_server = Vec::new();
        for path in usecase::targets(&files, items, clean_up, &server_organizes) {
            if !usecase::built_in(&path) {
                by_server.push(path);
                continue;
            }
            let (editorconfig, max_line) = crate::infra::editorconfig::style_for(&files.root, &files.root.join(&path));
            let indent = &crate::domain::code_style::StyleLang::of_path(&path).map(|l| crate::settings::Settings::get(cx).code_style.indents(l, editorconfig, max_line)).unwrap_or_default();
            if let Some(editor) = open.iter().find(|v| v.read(cx).path() == path) {
                let (text, saved) = editor.read(cx).buffer(cx);
                if let Some(new) = usecase::cleaned(&path, &text, clean_up, indent, &crate::settings::Settings::get(cx).code_style) {
                    editor.update(cx, |e, cx| e.mirror(&new, &saved, window, cx));
                    changed += 1;
                }
            } else if let Some(new) = files.read(&path).ok().and_then(|text| usecase::cleaned(&path, &text, clean_up, indent, &crate::settings::Settings::get(cx).code_style)) {
                if files.write(&path, &new).is_ok() {
                    changed += 1;
                }
            }
        }
        if by_server.is_empty() {
            window.push_notification(Notification::info(usecase::summary(clean_up, changed)).title(clean_up.title()), cx);
            self.file_action(crate::ui::file_menus::FileAction::FilesChanged, window, cx);
            return;
        }
        // The other files one by one through their language servers; a
        // language whose server can't is skipped after its first file.
        cx.spawn_in(window, async move |this, cx| {
            let mut skipped: Vec<(crate::index::lang::Lang, String)> = Vec::new();
            for path in by_server {
                let Some(lang) = crate::index::lang::Lang::from_path(&path) else { continue };
                if skipped.iter().any(|(l, _)| *l == lang) {
                    continue;
                }
                let Ok(Some((text, task))) = this.update(cx, |this, cx| {
                    let text = this.open_editors(cx).iter().find(|v| v.read(cx).path() == path).map(|v| v.read(cx).buffer(cx).0).or_else(|| files.read(&path).ok())?;
                    Some((text.clone(), this.code_index.read(cx).organize_imports(path.clone(), text, cx)))
                }) else {
                    continue;
                };
                let edits = match task.await {
                    Ok(edits) if edits.is_empty() => continue,
                    Ok(edits) => edits,
                    Err(message) => {
                        skipped.push((lang, message));
                        continue;
                    }
                };
                let (new, _) = crate::ui::file_editor::apply_text_edits(&text, &edits, 0);
                if new == text {
                    continue;
                }
                // Only onto the text the server saw.
                let done = this
                    .update_in(cx, |this, window, cx| match this.open_editors(cx).into_iter().find(|v| v.read(cx).path() == path) {
                        Some(editor) => {
                            let (now, saved) = editor.read(cx).buffer(cx);
                            (now == text).then(|| editor.update(cx, |e, cx| e.mirror(&new, &saved, window, cx))).is_some()
                        }
                        None => files.read(&path).ok().as_deref() == Some(text.as_str()) && files.write(&path, &new).is_ok(),
                    })
                    .unwrap_or(false);
                changed += usize::from(done);
            }
            this.update_in(cx, |this, window, cx| {
                window.push_notification(Notification::info(usecase::summary(clean_up, changed)).title(clean_up.title()), cx);
                for (lang, message) in skipped {
                    window.push_notification(Notification::warning(format!("{} files skipped: {message}", lang.name())).title(clean_up.title()), cx);
                }
                this.file_action(crate::ui::file_menus::FileAction::FilesChanged, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The open editors of both splits, past revisions left out.
    fn open_editors(&self, cx: &App) -> Vec<Entity<FileEditor>> {
        self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).filter(|v| v.read(cx).revision().is_none()).collect()
    }

    /// Analyze › Inspect Code… on a scope: every open file saved first, the
    /// inspections run in the background, the findings in the Problems
    /// window's Inspection tab (a notification when there are none).
    pub(super) fn inspect_code(&mut self, items: Vec<(String, bool)>, scope: String, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::project_files::ProjectFiles as _;
        use crate::usecase::inspect_code as usecase;
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let editors: Vec<_> = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).collect();
        for editor in editors {
            editor.update(cx, |e, cx| e.save_now(cx));
        }
        let lint = lint_plan(&root, &items, cx);
        let lint_items = items.clone();
        let lint_root = root.clone();
        let task = cx.background_spawn(async move {
            let files = crate::infra::project_files::DiskFiles { root: root.clone(), repository: None };
            let targets = usecase::targets(&files, &items, &|p| crate::index::lang::Lang::from_path(p).is_some());
            let count = targets.len();
            let findings: Vec<(std::path::PathBuf, Vec<crate::domain::diagnostics::Problem>)> = targets
                .into_iter()
                .filter_map(|path| {
                    let text = files.read(&path).ok()?;
                    let syntax = crate::index::lang::Lang::from_path(&path).map(|lang| crate::infra::tree_sitter_syntax::TreeSitterSyntax::new(lang, &path));
                    let found = usecase::inspect(&path, &text, syntax.as_ref().map(|s| s as &dyn crate::domain::diagnostics::SyntaxChecker));
                    (!found.is_empty()).then(|| (root.join(&path), found.into_iter().map(|f| f.problem).collect()))
                })
                .collect();
            (count, findings)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (count, findings) = task.await;
            let linting = !lint.is_empty();
            this.update_in(cx, |this, window, cx| {
                if findings.is_empty() && !linting {
                    let files = if count == 1 { "1 file".to_owned() } else { format!("{count} files") };
                    window.push_notification(Notification::info(format!("No suspicious code found. {files} processed in '{scope}'.")).title("Code Analysis"), cx);
                }
                if linting {
                    window.push_notification(Notification::info("Running Android Lint…").title("Code Analysis"), cx);
                }
                this.problems_view.update(cx, |p, cx| p.show_inspection(scope, findings, cx));
                this.tools.open(crate::ui::tool_windows::ToolWindow::Problems);
                cx.notify();
            })
            .ok();
            if !linting {
                return;
            }
            // Android Lint runs Gradle: its findings join the results when it ends.
            let found = cx
                .background_spawn(async move {
                    let mut found = Vec::new();
                    let mut errors = Vec::new();
                    let read = |p: &std::path::Path| std::fs::read_to_string(p).ok();
                    for (build_root, modules) in lint {
                        match crate::usecase::inspect_code::run_lint(&crate::infra::gradle::GradleBuild, &build_root, &modules, &read, &|| false) {
                            Ok(more) => found.extend(more),
                            Err(error) => errors.push(error),
                        }
                    }
                    let in_scope = |file: &std::path::Path| {
                        let rel = file.strip_prefix(&lint_root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                        lint_items.iter().any(|(item, dir)| item.is_empty() || rel == *item || (*dir && rel.starts_with(&format!("{item}/"))))
                    };
                    let mut by_file: Vec<(std::path::PathBuf, Vec<crate::domain::diagnostics::Problem>)> = Vec::new();
                    for (file, finding) in found.into_iter().filter(|(f, _)| in_scope(f)) {
                        match by_file.iter_mut().find(|(p, _)| *p == file) {
                            Some((_, problems)) => problems.push(finding.problem),
                            None => by_file.push((file, vec![finding.problem])),
                        }
                    }
                    (by_file, errors)
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                let (findings, errors) = found;
                let count: usize = findings.iter().map(|(_, p)| p.len()).sum();
                let message = match (count, errors.first()) {
                    (_, Some(error)) => format!("Android Lint failed: {}", error.lines().next().unwrap_or_default()),
                    (0, None) => "Android Lint found no problems".to_owned(),
                    (1, None) => "Android Lint found 1 problem".to_owned(),
                    (n, None) => format!("Android Lint found {n} problems"),
                };
                let notification = if errors.is_empty() { Notification::info(message) } else { Notification::error(message) };
                window.push_notification(notification.title("Code Analysis"), cx);
                this.problems_view.update(cx, |p, cx| p.add_inspection(findings, cx));
            })
            .ok();
        })
        .detach();
    }

    /// Build › Analyze APK…: the analyzer of `apk` in the editor area.
    pub(super) fn open_apk(&mut self, apk: std::path::PathBuf, cx: &mut Context<Self>) {
        if self.apk.as_ref().is_none_or(|a| *a.read(cx).path() != apk) {
            self.apk = Some(cx.new(|cx| crate::ui::apk_analyzer::ApkAnalyzer::new(apk, cx)));
        }
        self.front = Front::Apk;
        cx.notify();
    }

    /// Build › Analyze APK…: asks for the APK first.
    pub(super) fn analyze_apk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Select an APK or app bundle".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(picked))) = paths.await else { return };
            let Some(apk) = picked.into_iter().next() else { return };
            this.update(cx, |this, cx| this.open_apk(apk, cx)).ok();
        })
        .detach();
    }

    /// File › New › New Module…: once written, the project is reloaded (the
    /// changed Gradle scripts then sync by themselves) and the module's first
    /// file opens.
    pub(super) fn new_module(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let workspace = cx.entity().downgrade();
        let created: crate::ui::new_module_dialog::Created = Rc::new(move |written, first, window, cx| {
            use crate::ui::file_menus::FileAction;
            workspace
                .update(cx, |w, cx| {
                    w.file_action(FileAction::FilesChanged, window, cx);
                    // New files only: the scripts it changed are tracked already.
                    let dir = first.split_inclusive('/').next().unwrap_or_default().to_owned();
                    w.file_action(FileAction::Created(written.into_iter().filter(|p| p.starts_with(&dir)).collect()), window, cx);
                    w.file_action(FileAction::OpenFile(first), window, cx);
                })
                .ok();
        });
        crate::ui::new_module_dialog::open(root, created, window, cx);
    }

    /// New › Vector Asset, from `folder` of the project (`""`: the app's).
    pub(super) fn new_vector_asset(&mut self, folder: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let files = self.code_index.read(cx).index.read().map(|i| i.all_files.clone()).unwrap_or_default();
        let Some(res) = crate::domain::svg_import::res_dir(folder, &files) else {
            return window.push_notification(Notification::warning("This project has no Android res folder").title("Vector Asset"), cx);
        };
        let workspace = cx.entity().downgrade();
        let created: crate::ui::new_module_dialog::Created = Rc::new(move |written, first, window, cx| {
            use crate::ui::file_menus::FileAction;
            workspace
                .update(cx, |w, cx| {
                    w.file_action(FileAction::FilesChanged, window, cx);
                    w.file_action(FileAction::Created(written), window, cx);
                    w.file_action(FileAction::OpenFile(first), window, cx);
                })
                .ok();
        });
        crate::ui::vector_asset_dialog::open(root, res, created, window, cx);
    }

    /// Analyze › Analyze Dependencies… on a scope: its Java and Kotlin files
    /// in the Dependency Viewer.
    pub(super) fn analyze_dependencies(&mut self, items: Vec<(String, bool)>, scope: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let files = crate::infra::project_files::DiskFiles { root, repository: None };
        let jvm = |p: &str| p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with(".java");
        let targets = crate::usecase::inspect_code::targets(&files, &items, &jvm);
        let task = self.code_index.read(cx).dependencies(targets, cx);
        cx.spawn_in(window, async move |this, cx| {
            let deps = task.await;
            this.update_in(cx, |_, window, cx| {
                let workspace = cx.entity().downgrade();
                let open_file: crate::ui::dependency_viewer::OpenFile = Rc::new(move |path, window, cx| {
                    workspace.update(cx, |w, cx| w.file_action(crate::ui::file_menus::FileAction::OpenFile(path), window, cx)).ok();
                });
                crate::ui::dependency_viewer::open(scope, deps, open_file, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Local History › Show History… of a project file or folder from a
    /// menu (empty: Show Project History).
    pub(super) fn show_local_history_of(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::local_history_window::{self as lh, Scope};
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        let scope = if root.join(&path).is_dir() { Scope::Folder(path) } else { Scope::File(path) };
        lh::open(root, scope, None, self.model.clone(), cx.entity().downgrade(), window.window_handle(), cx);
    }

    /// Recent Changes (Alt+Shift+C).
    pub(super) fn recent_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        crate::ui::local_history_window::recent_changes(root, self.model.clone(), cx.entity().downgrade(), window, cx);
    }

    pub(super) fn put_local_history_label(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        crate::ui::local_history_window::put_label(root, window, cx);
    }

    /// Refactor › Move of Java and Kotlin, as Android Studio's: the files
    /// move and their packages, imports and qualified names follow.
    pub(super) fn move_code(&mut self, moves: Vec<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let conflicts = self.code_index.read(cx).move_clashes(&moves);
        if conflicts.is_empty() {
            return self.carry_out_move(moves, window, cx);
        }
        let this = cx.entity().downgrade();
        let run = Rc::new(move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.carry_out_move(moves.clone(), window, cx)).ok();
        });
        problems_detected(conflicts, run, window, cx);
    }

    fn carry_out_move(&mut self, moves: Vec<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let Some(root) = model.project_root().map(|r| r.to_path_buf()) else { return };
        let files = crate::infra::project_files::DiskFiles { root: root.clone(), repository: model.project_repository().cloned() };
        self.save_all_editors(cx);
        // A file in a place a move takes was to be overwritten.
        for (from, to) in &moves {
            let (from, to) = (root.join(from), root.join(to));
            if from.is_file() && to.is_file() {
                std::fs::remove_file(to).ok();
            }
        }
        let task = self.code_index.read(cx).move_refactoring(moves.clone(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let (file_moves, edits) = task.await;
            this.update_in(cx, |this, window, cx| {
                let (folders, single): (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) = moves.iter().map(|(from, _)| root.join(from)).partition(|p| p.is_dir());
                let renamed = match crate::usecase::rename_symbol::move_files(&files, &file_moves, edits) {
                    Ok(renamed) => renamed,
                    Err(message) => return window.push_notification(Notification::error(message).title("Move"), cx),
                };
                folders.iter().for_each(|f| crate::infra::project_files::remove_empty_folders(f));
                // The package a file leaves stays, as in Android Studio.
                for parent in single.iter().filter_map(|f| f.parent()) {
                    std::fs::create_dir_all(parent).ok();
                }
                let store = crate::infra::file_type_store::DiskFileTypes::new();
                for (from, to) in &renamed.moved {
                    if let Some(store) = &store {
                        let abs = |p: &str| root.join(p).to_string_lossy().replace('\\', "/");
                        crate::usecase::override_file_type::file_moved(store, &abs(from), &abs(to)).ok();
                    }
                    this.retarget_tabs(from, to, window, cx);
                }
                let changed: Vec<String> = renamed.changed.iter().map(|p| renamed.moved.iter().find(|(from, _)| from == p).map_or_else(|| p.clone(), |(_, to)| to.clone())).collect();
                this.files_changed(changed.clone(), window, cx);
                this.code_index.update(cx, |index, cx| index.refresh(cx));
                this.model.update(cx, |m, cx| m.reload(cx));
                let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
                let what = match moves.as_slice() {
                    [(from, _)] => format!("\u{2018}{}\u{2019}", name(from)),
                    many => format!("{} items", many.len()),
                };
                // Ctrl+Z in an editor the move rewrote undoes all of it.
                if let Some(editor) = this.editor().cloned().filter(|e| changed.iter().any(|p| p == e.read(cx).path())) {
                    editor.update(cx, |e, cx| e.expect_undo_rename(cx));
                    let path = editor.read(cx).path().to_owned();
                    this.renamed_in_place = Some(RenamedInPlace { path, before: None, after: None, label: format!("Moving {what}"), files: files.clone(), renamed: renamed.clone() });
                    this.undone_rename = None;
                }
                this.offer_refactoring_undo(files, renamed, "Move", format!("Moved {what}"), window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Refactor › Rename (Shift+F6), as Android Studio's: every open file
    /// saved first, the dialog, then the occurrences renamed on disk and a
    /// class's file renamed along with it, its open tabs following.
    /// "Renamed 'a' to 'b'" with an Undo button: Android Studio undoes a
    /// refactoring with Ctrl+Z; here the notification carries it.
    pub(super) fn offer_refactoring_undo(&mut self, files: crate::infra::project_files::DiskFiles, renamed: crate::usecase::rename_symbol::Renamed, title: &'static str, message: String, window: &mut Window, cx: &mut Context<Self>) {
        let entity = cx.entity().downgrade();
        let undo = std::rc::Rc::new((files, renamed));
        let notification = Notification::success(message).title(title).action(move |_, _, _| {
            let entity = entity.clone();
            let undo = undo.clone();
            Button::new("notify-undo-rename").label("Undo").small().outline().on_click(move |_, window, cx| {
                let (files, renamed) = &*undo;
                let result = crate::usecase::rename_symbol::undo(files, renamed);
                entity
                    .update(cx, |this, cx| match result {
                        Err(message) => window.push_notification(Notification::error(message).title(format!("Undo {title}")), cx),
                        Ok(()) => {
                            this.renamed_in_place = None;
                            let mut changed = renamed.changed.clone();
                            this.follow_created(renamed, true, window, cx);
                            for (from, to) in renamed.file_moves() {
                                this.retarget_tabs(to, from, window, cx);
                                changed.retain(|p| p != from);
                                changed.push(from.clone());
                            }
                            this.files_rewritten(changed, false, window, cx);
                            window.push_notification(Notification::info(format!("{title} undone")).title(title), cx);
                        }
                    })
                    .ok();
            })
        });
        window.push_notification(notification, cx);
    }

    pub(super) fn save_all_editors(&mut self, cx: &mut Context<Self>) {
        let editors: Vec<_> = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).collect();
        for editor in editors {
            editor.update(cx, |e, cx| e.save_now(cx));
        }
    }

    fn rename_symbol(&mut self, path: String, text: String, offset: usize, dialog: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.save_all_editors(cx);
        let task = self.code_index.read(cx).rename_target(path.clone(), text.clone(), offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let target = task.await;
            this.update_in(cx, |this, window, cx| match target {
                Err(message) => window.push_notification(Notification::info(message).title("Rename"), cx),
                Ok(target) => {
                    // In the editor (IntelliJ's default): renamed in place.
                    if !dialog && crate::settings::Settings::get(cx).diff.refactor_in_editor && let Some((places, others)) = in_place_occurrences(&target, &path, &text) {
                        if let Some(editor) = this.editor().cloned().filter(|e| e.read(cx).path() == path) {
                            // A class's file named after it is renamed with it
                            // (`RenameKotlinClassifierProcessor`, Java's class rename).
                            let rename_file = is_class(&target.kind) && crate::domain::rename::renamed_file(&target.declaration, &target.name, "_").is_some();
                            let elsewhere = !others.is_empty() || rename_file;
                            if editor.update(cx, |e, cx| e.rename_in_place(&target.name, &places, cx)) {
                                // The other files' uses wait for the new name.
                                this.pending_rename = elsewhere.then(|| PendingRename { path: path.clone(), old: target.name.clone(), kind: target.kind.clone(), declaration: target.declaration.clone(), occurrences: others, rename_file });
                                this.in_place_target = Some((path.clone(), target, rename_file));
                                return;
                            }
                        }
                    }
                    this.show_rename_dialog(target, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// What carries out a rename of a `kind` the Rename dialog (or its
    /// preview) asks for: after "Problems Detected", when the new name
    /// collides.
    fn rename_apply(&self, kind: String, cx: &Context<Self>) -> Rc<dyn Fn(crate::ui::rename_dialog::RenameRequest, &mut Window, &mut App)> {
        let workspace = cx.entity().downgrade();
        let model = self.model.clone();
        Rc::new(move |request, window, cx| {
            let model = model.read(cx);
            let Some(root) = model.project_root().map(|r| r.to_path_buf()) else { return };
            let files = crate::infra::project_files::DiskFiles { root, repository: model.project_repository().cloned() };
            let kind = kind.clone();
            workspace
                .update(cx, |this, cx| {
                    let text = std::fs::read_to_string(files.root.join(&request.declaration)).unwrap_or_default();
                    let mut conflicts = this.rename_conflicts(&request, &text, cx);
                    conflicts.extend(this.code_index.read(cx).resource_conflicts(&kind, &request.old, &request.new));
                    let run: Rc<dyn Fn(&mut Window, &mut App)> = {
                        let workspace = cx.entity().downgrade();
                        Rc::new(move |window, cx| {
                            workspace.update(cx, |this, cx| this.carry_out_rename(&kind, files.clone(), request.clone(), window, cx)).ok();
                        })
                    };
                    if conflicts.is_empty() {
                        window.defer(cx, move |window, cx| run(window, cx));
                    } else {
                        problems_detected(conflicts, run, window, cx);
                    }
                })
                .ok();
        })
    }

    fn carry_out_rename(&mut self, kind: &str, files: crate::infra::project_files::DiskFiles, request: crate::ui::rename_dialog::RenameRequest, window: &mut Window, cx: &mut Context<Self>) {
        let automatic = Automatic { kind: kind.to_owned(), variables: request.rename_variables, inheritors: request.rename_inheritors, tests: request.rename_tests, declaration: request.declaration.clone() };
        let (occurrences, old, new) = (request.occurrences.clone(), request.old.clone(), request.new.clone());
        let kind = kind.to_owned();
        self.with_automatic_renames(automatic, &files.clone(), occurrences, old, new, move |this, also, window, cx| this.finish_dialog_rename(files, request, &kind, &also, window, cx), window, cx);
    }

    fn rename_conflicts(&self, request: &crate::ui::rename_dialog::RenameRequest, text: &str, cx: &App) -> Vec<String> {
        let index = self.code_index.read(cx);
        let (Some(root), Ok(store)) = (index.root(), index.index.read()) else { return Vec::new() };
        crate::index::rename_conflicts::conflicts(&store, root, &request.declaration, text, &request.occurrences, &request.old, &request.new)
    }

    /// A rename in the editor to a name that collides is taken back, and
    /// done only on "Continue". False when nothing collides.
    #[allow(clippy::too_many_arguments)]
    fn in_place_conflicts(&mut self, editor: &Entity<crate::ui::file_editor::FileEditor>, path: &str, old: &str, new: &str, before: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((_, target, rename_file)) = self.in_place_target.take().filter(|(p, t, _)| p == path && t.name == old) else { return false };
        let options = &crate::settings::Settings::get(cx).diff;
        let (rename_variables, rename_inheritors, rename_tests) = (options.rename_variables, options.rename_inheritors, options.rename_tests);
        let request = crate::ui::rename_dialog::RenameRequest { old: target.name, new: new.to_owned(), declaration: target.declaration, occurrences: target.occurrences, rename_file, rename_variables, rename_inheritors, rename_tests };
        // The declaring file as it was before the new name was typed.
        let text = if request.declaration == path {
            before.to_owned()
        } else {
            let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return false };
            std::fs::read_to_string(root.join(&request.declaration)).unwrap_or_default()
        };
        let conflicts = self.rename_conflicts(&request, &text, cx);
        if conflicts.is_empty() {
            return false;
        }
        self.pending_rename = None;
        editor.update(cx, |e, cx| e.set_text_back(before, window, cx));
        let kind = target.kind;
        let workspace = cx.entity().downgrade();
        let run: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            workspace
                .update(cx, |this, cx| {
                    // The old name reaches the disk first.
                    this.save_all_editors(cx);
                    let model = this.model.read(cx);
                    let Some(root) = model.project_root().map(|r| r.to_path_buf()) else { return };
                    let files = crate::infra::project_files::DiskFiles { root, repository: model.project_repository().cloned() };
                    this.carry_out_rename(&kind, files, request.clone(), window, cx);
                })
                .ok();
        });
        problems_detected(conflicts, run, window, cx);
        true
    }

    /// The Rename dialog for `target`, and the rename it confirms.
    fn show_rename_dialog(&mut self, target: crate::index::service::RenameTarget, window: &mut Window, cx: &mut Context<Self>) {
        let kind = target.kind.clone();
        let apply = self.rename_apply(target.kind.clone(), cx);
        let on_ok = apply.clone();
        let preview_workspace = cx.entity().downgrade();
        let on_preview = move |request: crate::ui::rename_dialog::RenameRequest, window: &mut Window, cx: &mut App| {
            let header = format!("Rename {kind} '{}' to '{}' — {}", request.old, request.new, crate::domain::rename::summary(&request.occurrences.iter().collect::<Vec<_>>()));
            let apply = apply.clone();
            let crate::ui::rename_dialog::RenameRequest { old, new, declaration, occurrences, rename_file, rename_variables, rename_inheritors, rename_tests } = request;
            let word = old.clone();
            let workspace = preview_workspace.clone();
            let run = Rc::new(move |occurrences: Vec<crate::domain::rename::Occurrence>, window: &mut Window, cx: &mut App| {
                // Edits made while previewing reach the disk first (stale
                // positions are skipped).
                workspace.update(cx, |this, cx| this.save_all_editors(cx)).ok();
                apply(crate::ui::rename_dialog::RenameRequest { old: old.clone(), new: new.clone(), declaration: declaration.clone(), occurrences, rename_file, rename_variables, rename_inheritors, rename_tests }, window, cx);
            });
            preview_workspace
                .update(cx, |this, cx| {
                    this.find.update(cx, |find, cx| find.show_refactoring(word, header, occurrences, run, cx));
                    this.show_find_window(window, cx);
                })
                .ok();
        };
        crate::ui::rename_dialog::open(target, move |request, window, cx| on_ok(request, window, cx), on_preview, window, cx);
    }

    /// Delete with "Safe delete": the files go when nothing else uses what
    /// they declare; else IntelliJ's "Usages Detected".
    fn safe_delete_files(&mut self, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        self.save_all_editors(cx);
        let task = self.code_index.read(cx).delete_usages(paths.clone(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let usages = task.await;
            this.update_in(cx, |this, window, cx| {
                if usages.is_empty() {
                    crate::ui::file_menus::remove(&root, &paths);
                    return this.file_action(crate::ui::file_menus::FileAction::FilesChanged, window, cx);
                }
                let weak = cx.entity().downgrade();
                let actions: crate::ui::file_menus::FileActions = Rc::new(move |action, window, cx| {
                    weak.update(cx, |this, cx| this.file_action(action, window, cx)).ok();
                });
                let name = match paths.as_slice() {
                    [one] => format!("\u{2018}{}\u{2019}", one.rsplit('/').next().unwrap_or(one)),
                    many => format!("the {} selected files", many.len()),
                };
                let message = format!("{} of {name} found in other files", if usages.len() == 1 { "1 usage".to_owned() } else { format!("{} usages", usages.len()) });
                let details = usages.iter().map(|u| format!("{}:{}  {}", u.path.rsplit('/').next().unwrap_or(&u.path), u.line + 1, u.text)).collect();
                let delete: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| crate::ui::file_menus::delete_now(&root, &paths, &actions, window, cx));
                let workspace = cx.entity().downgrade();
                let anyway = delete.clone();
                let view: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
                    let occurrences = usages.iter().map(|u| crate::domain::rename::Occurrence { path: u.path.clone(), line: u.line, col: u.col, text: u.text.clone(), code: true, other: None }).collect::<Vec<_>>();
                    let header = format!("Safe Delete {name} \u{2014} {}", crate::domain::rename::summary(&occurrences.iter().collect::<Vec<_>>()));
                    let delete = delete.clone();
                    // The find view is being updated while it runs this.
                    let run = Rc::new(move |_, window: &mut Window, cx: &mut App| {
                        let delete = delete.clone();
                        window.defer(cx, move |window, cx| delete(window, cx));
                    });
                    workspace
                        .update(cx, |this, cx| {
                            this.find.update(cx, |find, cx| find.show_refactoring(String::new(), header, occurrences, run, cx));
                            this.show_find_window(window, cx);
                        })
                        .ok();
                });
                crate::ui::dialogs::choose("Usages Detected", message, details, "Cancel", vec![("Delete Anyway", anyway), ("View Usages", view)], window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Rename of a file in the Project view that is a resource or a class.
    fn rename_file_refactoring(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
        self.save_all_editors(cx);
        if !root.join(&path).is_dir() && crate::domain::android_resources::file_resource(&path).is_none() {
            let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
            if let Some(offset) = crate::index::file_rename::class_named_after_file(&path, &text) {
                self.rename_symbol(path, text, offset, true, window, cx);
            }
            return;
        }
        let index = self.code_index.read(cx);
        let task = if root.join(&path).is_dir() { index.package_target(&path, cx) } else { index.resource_file_target(&path, cx) };
        cx.spawn_in(window, async move |this, cx| {
            let target = task.await;
            this.update_in(cx, |this, window, cx| match target {
                Err(message) => window.push_notification(Notification::info(message).title("Rename"), cx),
                Ok(target) => this.show_rename_dialog(target, window, cx),
            })
            .ok();
        })
        .detach();
    }

    /// Every use of a deprecated declaration rewritten as its `ReplaceWith`
    /// says, in one refactoring that Ctrl+Z undoes, as Android Studio does.
    fn replace_everywhere(&mut self, first: Box<crate::index::replace_with::Replace>, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let Some(root) = model.project_root().map(|r| r.to_path_buf()) else { return };
        let files = crate::infra::project_files::DiskFiles { root, repository: model.project_repository().cloned() };
        self.save_all_editors(cx);
        let index = self.code_index.read(cx).index.clone();
        let found = cx.background_spawn(async move {
            let index = index.read().ok()?;
            let writing = crate::index::replace_with::files_writing(&index, &first.name);
            let changed = crate::index::replace_with::replace_everywhere(&index, &writing, &first);
            // Each file as one rewrite of all of it.
            let edits = changed.into_iter().filter_map(|(path, new)| {
                let old = writing.iter().find(|(p, _)| *p == path)?.1.len();
                Some((path, 0..old, new))
            });
            Some((first, edits.collect::<Vec<_>>()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some((first, edits)) = found.await.filter(|(_, edits)| !edits.is_empty()) else { return };
            this.update_in(cx, |this, window, cx| {
                use crate::usecase::rename_symbol::{rename_with, Also};
                let name = first.name.clone();
                let also = Also { old: name.clone(), new: name.clone(), occurrences: Vec::new(), file: None, edits };
                match rename_with(&files, &[], &name, &name, &first.declared.0, false, &[also]) {
                    Err(message) => window.push_notification(Notification::error(message).title("Replace Usages"), cx),
                    Ok(renamed) => {
                        this.files_changed(renamed.changed.clone(), window, cx);
                        if let Some(editor) = this.editor().cloned().filter(|e| renamed.changed.iter().any(|p| p == e.read(cx).path())) {
                            editor.update(cx, |e, cx| e.expect_undo_rename(cx));
                            let path = editor.read(cx).path().to_owned();
                            let label = first.everywhere_title();
                            this.renamed_in_place = Some(RenamedInPlace { path, before: None, after: None, label, files, renamed });
                            this.undone_rename = None;
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// The Rename dialog's rename, with the variables chosen to go along.
    fn finish_dialog_rename(&mut self, files: crate::infra::project_files::DiskFiles, request: crate::ui::rename_dialog::RenameRequest, kind: &str, also: &[crate::usecase::rename_symbol::Also], window: &mut Window, cx: &mut Context<Self>) {
        use crate::usecase::rename_symbol::{rename_package, rename_with};
        let done = match kind {
            "package" => rename_package(&files, &request.occurrences, &request.old, &request.new, &request.declaration),
            _ => rename_with(&files, &request.occurrences, &request.old, &request.new, &request.declaration, request.rename_file, also),
        };
        match done {
            Err(message) => window.push_notification(Notification::error(message).title("Rename"), cx),
            Ok(renamed) => {
                let mut changed = renamed.changed.clone();
                for (from, to) in renamed.file_moves() {
                    self.retarget_tabs(from, to, window, cx);
                    changed.retain(|p| p != from);
                    changed.push(to.clone());
                }
                self.files_changed(changed.clone(), window, cx);
                if renamed.replaced > 0 || renamed.file_moves().next().is_some() {
                    // Ctrl+Z in the (reloaded) editor undoes it all too.
                    if let Some(editor) = self.editor().cloned().filter(|e| changed.iter().any(|p| p == e.read(cx).path())) {
                        editor.update(cx, |e, cx| e.expect_undo_rename(cx));
                        let path = editor.read(cx).path().to_owned();
                        let label = format!("Renaming {kind} {} to {}", request.old, request.new);
                        self.renamed_in_place = Some(RenamedInPlace { path, before: None, after: None, label, files: files.clone(), renamed: renamed.clone() });
                        self.undone_rename = None;
                    }
                    self.offer_refactoring_undo(files, renamed, "Rename", format!("Renamed \u{2018}{}\u{2019} to \u{2018}{}\u{2019}", request.old, request.new), window, cx);
                }
                self.focus_editor_after_dialog(window, cx);
            }
        }
    }

    /// A Kotlin or Java class's rename offers the variables named after the
    /// class, then its inheritors, then its tests (IntelliJ's
    /// `AutomaticVariableRenamer`, `AutomaticInheritorRenamer` and
    /// `TestsRenamer`, in the Kotlin plugin's order, each with its own
    /// dialog); `run` then gets the chosen ones with their uses, none when
    /// there are none (or `kind` isn't a class's) or the dialogs are
    /// cancelled.
    fn with_automatic_renames(
        &mut self,
        automatic: Automatic,
        files: &crate::infra::project_files::DiskFiles,
        occurrences: Vec<crate::domain::rename::Occurrence>,
        old: String,
        new: String,
        run: impl FnOnce(&mut Self, Vec<crate::usecase::rename_symbol::Also>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::ui::rename_variables_dialog::{INHERITORS, TESTS, VARIABLES};
        // A resource's files are renamed with it, and a layout's view
        // binding class.
        if let Some(kind) = automatic.kind.strip_suffix(" resource") {
            use crate::usecase::rename_symbol::{binding_rename, Also};
            // An id has no file of its own; its view binding fields follow.
            if kind == "id" {
                let (old, new, occurrences) = self.code_index.read(cx).binding_field_rename(&old, &new);
                run(self, vec![Also { old, new, occurrences, file: None, edits: Vec::new() }], window, cx);
                return;
            }
            let resource_files = self.code_index.read(cx).resource_files(kind, &old);
            let mut paths = resource_files;
            // The file being renamed, should the resources not be read yet.
            if crate::domain::android_resources::file_resource(&automatic.declaration).is_some() && !paths.contains(&automatic.declaration) {
                paths.push(automatic.declaration.clone());
            }
            let mut also: Vec<Also> = paths.into_iter().map(|file| Also { old: old.clone(), new: new.clone(), occurrences: Vec::new(), file: Some(file), edits: Vec::new() }).collect();
            if kind == "layout" && old != new {
                also.extend(binding_rename(files, &old, &new));
            }
            run(self, also, window, cx);
            return;
        }
        // A Java accessor's uses as a Kotlin property are rewritten; and a
        // Kotlin property's rename is its Java getter's and setter's.
        if matches!(automatic.kind.as_str(), "method" | "property") && automatic.declaration.ends_with(".java") && old != new {
            let also = if automatic.kind == "method" { property_rewrites(files, &occurrences, &old, &new) } else { accessor_renames(files, &occurrences, &old, &new) };
            run(self, also, window, cx);
            return;
        }
        if !is_class(&automatic.kind) || old == new {
            run(self, Vec::new(), window, cx);
            return;
        }
        let extension = automatic.declaration.rsplit('.').next().unwrap_or_default().to_owned();
        let related = if automatic.variables { crate::usecase::rename_symbol::related_variables(files, &occurrences, &old, &new) } else { Vec::new() };
        let names = (old, new);
        let (tests_names, tests_files, tests_extension) = (names.clone(), files.clone(), extension.clone());
        let declared = automatic.declaration.clone();
        let tests = move |this: &mut Self, also: Vec<crate::usecase::rename_symbol::Also>, window: &mut Window, cx: &mut Context<Self>| {
            let task = automatic.tests.then(|| this.code_index.read(cx).tests_named_after(automatic.declaration.clone(), tests_names.0.clone(), cx));
            this.classes_step(&TESTS, task, tests_names, tests_files, tests_extension, also, run, window, cx);
        };
        let (inheritors_names, inheritors_files, inheritors_extension) = (names.clone(), files.clone(), extension.clone());
        let inheritors = move |this: &mut Self, also: Vec<crate::usecase::rename_symbol::Also>, window: &mut Window, cx: &mut Context<Self>| {
            let task = automatic.inheritors.then(|| this.code_index.read(cx).inheritors_of(inheritors_names.0.clone(), declared, cx));
            this.classes_step(&INHERITORS, task, inheritors_names, inheritors_files, inheritors_extension, also, tests, window, cx);
        };
        self.choose_automatic(&VARIABLES, related, files.clone(), &extension, inheritors, window, cx);
    }

    /// A renamer of classes (inheritors, tests): the classes `task` finds
    /// whose names change with the class's (`names`: old, new) offered in
    /// its dialog, the chosen ones added to `also` before `next`.
    #[allow(clippy::too_many_arguments)]
    fn classes_step(
        &mut self,
        labels: &'static crate::ui::rename_variables_dialog::Labels,
        task: Option<gpui_kit::Task<Vec<crate::index::nav::Target>>>,
        names: (String, String),
        files: crate::infra::project_files::DiskFiles,
        extension: String,
        mut also: Vec<crate::usecase::rename_symbol::Also>,
        next: impl FnOnce(&mut Self, Vec<crate::usecase::rename_symbol::Also>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::domain::rename_variables::{suggest_name, Variable};
        use crate::usecase::rename_symbol::RelatedVariable;
        let Some(task) = task else {
            next(self, also, window, cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let classes = task.await;
            this.update_in(cx, |this, window, cx| {
                let (old, new) = names;
                let related = classes
                    .into_iter()
                    // Not one an earlier dialog renames already (an inheritor
                    // that's also a test).
                    .filter(|t| !also.iter().any(|a| a.old == t.name && a.file.as_deref() == Some(t.path.as_str())))
                    .filter_map(|t| {
                        let variable = Variable { line: t.line, col: t.col, name: t.name, collection: false };
                        let new_name = suggest_name(&variable, &old, &new);
                        (new_name != variable.name).then_some(RelatedVariable { path: t.path, variable, new_name })
                    })
                    .collect();
                let finish = move |this: &mut Self, more: Vec<crate::usecase::rename_symbol::Also>, window: &mut Window, cx: &mut Context<Self>| {
                    also.extend(more);
                    next(this, also, window, cx);
                };
                this.choose_automatic(labels, related, files, &extension, finish, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// One automatic renamer's dialog for `related` (none: straight on);
    /// `then` gets the chosen ones with their uses, as each one's own Rename
    /// finds them (only those in code, not other symbols'). A test class's
    /// file goes with it.
    #[allow(clippy::too_many_arguments)]
    fn choose_automatic(
        &mut self,
        labels: &'static crate::ui::rename_variables_dialog::Labels,
        related: Vec<crate::usecase::rename_symbol::RelatedVariable>,
        files: crate::infra::project_files::DiskFiles,
        extension: &str,
        then: impl FnOnce(&mut Self, Vec<crate::usecase::rename_symbol::Also>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::usecase::rename_symbol::{Also, ProjectFiles as _};
        if related.is_empty() {
            then(self, Vec::new(), window, cx);
            return;
        }
        let then = Rc::new(std::cell::RefCell::new(Some(then)));
        let workspace = cx.entity().downgrade();
        let index = self.code_index.clone();
        let classes = labels.classes;
        let on_done = move |chosen: Vec<(crate::usecase::rename_symbol::RelatedVariable, String)>, window: &mut Window, cx: &mut App| {
            let Some(then) = then.borrow_mut().take() else { return };
            let tasks: Vec<_> = chosen
                .into_iter()
                .filter_map(|(related, new)| {
                    let text = files.read(&related.path).ok()?;
                    let offset = crate::domain::rename::offset_of(&text, related.variable.line, related.variable.col)?;
                    let file = classes.then(|| related.path.clone());
                    Some((related.variable.name, new, file, index.read(cx).rename_target(related.path, text, offset, cx)))
                })
                .collect();
            let workspace = workspace.clone();
            window
                .spawn(cx, async move |cx| {
                    let mut also = Vec::new();
                    for (old, new, file, task) in tasks {
                        if let Ok(target) = task.await
                            && target.name == old
                        {
                            also.push(Also { old, new, occurrences: target.occurrences.into_iter().filter(|o| o.code && o.other.is_none()).collect(), file, edits: Vec::new() });
                        }
                    }
                    cx.update(|window, cx| workspace.update(cx, |this, cx| then(this, also, window, cx))).ok();
                })
                .detach();
        };
        crate::ui::rename_variables_dialog::open(labels, related, extension, on_done, window, cx);
    }

    /// A member renamed in the editor: its uses in the other files too, as
    /// IntelliJ's in-place rename finishes with the whole refactoring.
    fn rename_elsewhere(&mut self, path: &str, old: &str, new: &str, before: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_rename.take().filter(|p| p.path == path && p.old == old) else { return };
        let model = self.model.read(cx);
        let Some(root) = model.project_root().map(|r| r.to_path_buf()) else { return };
        let files = crate::infra::project_files::DiskFiles { root, repository: model.project_repository().cloned() };
        // Unsaved edits reach the disk first (stale positions are skipped).
        self.save_all_editors(cx);
        // The class's uses here are already renamed: the new name's.
        let mut occurrences = pending.occurrences.clone();
        if is_class(&pending.kind) {
            use crate::usecase::rename_symbol::ProjectFiles as _;
            if let Ok(text) = files.read(path) {
                occurrences.extend(word_positions(&text, new).into_iter().map(|(line, col)| crate::domain::rename::Occurrence { path: path.to_owned(), line, col, text: String::new(), code: true, other: None }));
            }
        }
        // As the Rename dialog last left them.
        let options = &crate::settings::Settings::get(cx).diff;
        let automatic = Automatic { kind: pending.kind.clone(), variables: options.rename_variables, inheritors: options.rename_inheritors, tests: options.rename_tests, declaration: pending.declaration.clone() };
        let (path, old, new, before) = (path.to_owned(), old.to_owned(), new.to_owned(), before.to_owned());
        self.with_automatic_renames(automatic, &files.clone(), occurrences, old.clone(), new.clone(), move |this, also, window, cx| this.finish_in_place_rename(&path, &old, &new, &before, pending, files, &also, window, cx), window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_in_place_rename(&mut self, path: &str, old: &str, new: &str, before: &str, pending: PendingRename, files: crate::infra::project_files::DiskFiles, also: &[crate::usecase::rename_symbol::Also], window: &mut Window, cx: &mut Context<Self>) {
        // The variables renamed along may be in this file too: what's in
        // its editor reaches the disk first.
        self.save_all_editors(cx);
        match crate::usecase::rename_symbol::rename_with(&files, &pending.occurrences, old, new, &pending.declaration, pending.rename_file, also) {
            Err(message) => window.push_notification(Notification::error(message).title("Rename"), cx),
            Ok(renamed) => {
                let mut changed = renamed.changed.clone();
                let mut here = path.to_owned();
                for (from, to) in renamed.file_moves() {
                    self.retarget_tabs(from, to, window, cx);
                    changed.retain(|p| p != from);
                    if *from == here {
                        here = to.clone();
                    }
                    changed.push(to.clone());
                }
                self.files_changed(changed, window, cx);
                // Ctrl+Z in this file now undoes the whole rename.
                for editor in self.editors_of(&here, cx) {
                    editor.update(cx, |e, cx| e.expect_undo_rename(cx));
                }
                let label = format!("Renaming {} {old} to {new}", pending.kind);
                self.renamed_in_place = Some(RenamedInPlace { path: here, before: Some(before.to_owned()), after: None, label, files, renamed });
                self.undone_rename = None;
                if !also.is_empty() {
                    self.focus_editor_after_dialog(window, cx);
                }
            }
        }
    }

    /// Undo right after a rename in the editor reached other files: IntelliJ
    /// asks "Undo Renaming … ?" (a global command, `UndoRedo.askUser`) and
    /// undoes it everywhere: the other files, the file's name, and this
    /// file's text from before the rename. Refused, touching nothing, when
    /// another file changed since ("Cannot Undo").
    fn undo_rename_in_place(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.renamed_in_place.as_ref().is_none_or(|r| r.path != path) {
            return;
        }
        let label = self.renamed_in_place.as_ref().map(|r| r.label.clone()).unwrap_or_default();
        let workspace = cx.entity().downgrade();
        let message: SharedString = format!("Undo {label}?").into();
        window.open_dialog(cx, move |dialog, _, _| {
            let workspace = workspace.clone();
            dialog
                .title("Undo")
                .w(px(420.))
                .child(div().text_sm().child(message.clone()))
                .footer(crate::ui::dialogs::footer("OK"))
                .on_ok(move |_, window, cx| {
                    workspace.update(cx, |this, cx| this.undo_rename_now(window, cx)).ok();
                    true
                })
        });
    }

    fn undo_rename_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::usecase::rename_symbol::ProjectFiles as _;
        let Some(mut undo) = self.renamed_in_place.take() else { return };
        self.save_all_editors(cx);
        if undo.before.is_some() {
            undo.after = undo.files.read(&undo.path).ok();
        }
        let undone = match &undo.before {
            Some(before) => crate::usecase::rename_symbol::undo_in_place(&undo.files, &undo.renamed, &undo.path, before),
            None => crate::usecase::rename_symbol::undo(&undo.files, &undo.renamed),
        };
        if let Err(message) = undone {
            window.push_notification(Notification::error(message).title("Cannot Undo"), cx);
            return;
        }
        let mut changed = undo.renamed.changed.clone();
        self.follow_created(&undo.renamed, true, window, cx);
        for (from, to) in undo.renamed.file_moves() {
            self.retarget_tabs(to, from, window, cx);
        }
        let here = undone_path(&undo);
        if !changed.contains(&here) {
            changed.push(here.clone());
        }
        self.files_rewritten(changed, false, window, cx);
        // Redo (Ctrl+Shift+Z) in this file now redoes the whole rename.
        for editor in self.editors_of(&here, cx) {
            editor.update(cx, |e, cx| e.expect_redo_rename(cx));
        }
        self.undone_rename = Some(undo);
        self.focus_editor_after_dialog(window, cx);
    }

    /// Redo right after that undo: IntelliJ asks "Redo Renaming … ?" (title
    /// Redo, `Redo.getActionName`) and renames everywhere again. Refused,
    /// touching nothing, when a file changed since ("Cannot Redo").
    fn redo_rename_in_place(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(label) = self.undone_rename.as_ref().filter(|r| undone_path(r) == path).map(|r| r.label.clone()) else { return };
        let workspace = cx.entity().downgrade();
        let message: SharedString = format!("Redo {label}?").into();
        window.open_dialog(cx, move |dialog, _, _| {
            let workspace = workspace.clone();
            dialog
                .title("Redo")
                .w(px(420.))
                .child(div().text_sm().child(message.clone()))
                .footer(crate::ui::dialogs::footer("OK"))
                .on_ok(move |_, window, cx| {
                    workspace.update(cx, |this, cx| this.redo_rename_now(window, cx)).ok();
                    true
                })
        });
    }

    fn redo_rename_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(redo) = self.undone_rename.take() else { return };
        self.save_all_editors(cx);
        let redone = match (&redo.before, &redo.after) {
            (Some(before), Some(after)) => crate::usecase::rename_symbol::redo_in_place(&redo.files, &redo.renamed, &undone_path(&redo), before, after),
            _ => crate::usecase::rename_symbol::redo(&redo.files, &redo.renamed),
        };
        if let Err(message) = redone {
            window.push_notification(Notification::error(message).title("Cannot Redo"), cx);
            return;
        }
        let mut changed = redo.renamed.changed.clone();
        self.follow_created(&redo.renamed, false, window, cx);
        for (from, to) in redo.renamed.file_moves() {
            self.retarget_tabs(from, to, window, cx);
            changed.retain(|p| p != from);
            changed.push(to.clone());
        }
        if !changed.contains(&redo.path) {
            changed.push(redo.path.clone());
        }
        self.files_rewritten(changed, false, window, cx);
        // And Undo undoes it once more.
        for editor in self.editors_of(&redo.path, cx) {
            editor.update(cx, |e, cx| e.expect_undo_rename(cx));
        }
        self.renamed_in_place = Some(redo);
        self.focus_editor_after_dialog(window, cx);
    }

    /// The reloaded tab keeps the keyboard, as Android Studio's editor
    /// does: once the dialog has closed and given its focus back (to the
    /// replaced editor).
    fn focus_editor_after_dialog(&self, window: &mut Window, cx: &mut App) {
        let Some(editor) = self.editor().cloned() else { return };
        window
            .spawn(cx, async move |cx| {
                let closed = *gpui_kit::component::dialog::ANIMATION_DURATION + std::time::Duration::from_millis(50);
                cx.background_executor().timer(closed).await;
                cx.update(|window, cx| editor.update(cx, |e, cx| e.focus(window, cx))).ok();
            })
            .detach();
    }

    /// The editors open on `path`, in either half of a split.
    fn editors_of(&self, path: &str, cx: &App) -> Vec<Entity<FileEditor>> {
        self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).filter(|e| e.read(cx).path() == path).collect()
    }

    pub(super) fn files_changed(&mut self, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.files_rewritten(paths, true, window, cx);
    }

    /// Files were written on disk; without `undoable`, Undo in their open
    /// editors no longer reaches the text from before.
    fn files_rewritten(&mut self, paths: Vec<String>, undoable: bool, window: &mut Window, cx: &mut Context<Self>) {
        for path in &paths {
            self.recently_changed.touch(path);
            let path = path.clone();
            self.code_index.update(cx, |index, cx| index.refresh_file(&path, cx));
        }
        self.model.update(cx, |m, cx| m.reload(cx));
        // Unmodified tabs of changed files take the new text; an image is
        // read anew.
        for editor in paths.iter().flat_map(|p| self.editors_of(p, cx)).collect::<Vec<_>>() {
            let e = editor.read(cx);
            if e.revision().is_none() && e.has_text() && !e.is_dirty(cx) {
                editor.update(cx, |e, cx| e.reload_from_disk(undoable, window, cx));
            }
        }
        let stale: Vec<usize> = (0..self.editors.len())
            .filter(|&i| {
                let e = self.editors[i].view.read(cx);
                e.revision().is_none() && !e.has_text() && paths.iter().any(|p| p == e.path())
            })
            .collect();
        for ix in stale {
            let old = self.editors[ix].view.clone();
            let path = old.read(cx).path().to_owned();
            let model = self.model.read(cx);
            let Some((repository, own)) = model.route(&path).or_else(|| model.project_repository().cloned().map(|r| (r, path.clone()))) else { break };
            let view = cx.new(|cx| FileEditor::new(repository, own, path, None, window, cx));
            let subscription = cx.subscribe_in(&view, window, Self::on_file_editor_event);
            let index = self.code_index.clone();
            view.update(cx, |editor, cx| editor.attach_index(index, cx));
            let tab = &mut self.editors[ix];
            tab.view = view;
            tab._subscription = subscription;
        }
        cx.notify();
    }

    /// A file or folder moved on disk (Rename, Cut and Paste): its open
    /// tabs follow it, keeping their unsaved text and caret, as IntelliJ's do.
    pub(super) fn retarget_tabs(&mut self, from: &str, to: &str, window: &mut Window, cx: &mut Context<Self>) {
        let moved = |path: &str| -> Option<String> {
            if path == from {
                Some(to.to_owned())
            } else {
                path.strip_prefix(from).filter(|rest| rest.starts_with('/')).map(|rest| format!("{to}{rest}"))
            }
        };
        // A tab of a file the move overwrote goes.
        let replaced: Vec<usize> = (0..self.editors.len()).filter(|&i| {
            let e = self.editors[i].view.read(cx);
            from != to && e.revision().is_none() && e.path() == to
        }).collect();
        if !replaced.is_empty() {
            self.close_tabs(replaced, cx);
        }
        let groups = std::iter::once(&mut self.editors).chain(self.split.as_mut().map(|s| &mut s.editors));
        let mut retargeted = Vec::new();
        for (g, editors) in groups.enumerate() {
            for (ix, tab) in editors.iter().enumerate() {
                let e = tab.view.read(cx);
                if let Some(path) = e.revision().is_none().then(|| moved(e.path())).flatten() {
                    retargeted.push((g, ix, path));
                }
            }
        }
        for (g, ix, path) in retargeted {
            let old = if g == 0 { self.editors[ix].view.clone() } else { self.split.as_ref().map(|s| s.editors[ix].view.clone()).expect("split") };
            let (line, col) = old.read(cx).cursor(cx);
            let focused = old.read(cx).is_focused(window, cx);
            let unsaved = old.read(cx).is_dirty(cx).then(|| old.read(cx).text(cx));
            let model = self.model.read(cx);
            let Some((repository, own)) = model.route(&path).or_else(|| model.project_repository().cloned().map(|r| (r, path.clone()))) else { continue };
            let view = cx.new(|cx| FileEditor::new(repository, own, path, None, window, cx));
            let subscription = cx.subscribe_in(&view, window, Self::on_file_editor_event);
            let index = self.code_index.clone();
            view.update(cx, |editor, cx| {
                editor.attach_index(index, cx);
                if let Some(text) = unsaved {
                    editor.set_text(text, window, cx);
                }
                editor.put_caret(line, col, cx);
                if focused {
                    editor.focus(window, cx);
                }
            });
            let tab = if g == 0 { &mut self.editors[ix] } else { &mut self.split.as_mut().expect("split").editors[ix] };
            tab.view = view;
            tab._subscription = subscription;
        }
        cx.notify();
    }

    pub(super) fn toggle_project(&mut self, _: &ToggleProjectWindow, window: &mut Window, cx: &mut Context<Self>) {
        self.shortcut_tool(ToolWindow::Project, window, cx);
    }

    /// Select In › Project View: shows the current editor's file in the tree.
    /// Build › Download Sources (Gradle's task): the sources of every
    /// library shown decompiled, reported in a balloon when done.
    pub(super) fn download_all_sources(&mut self, _: &DownloadAllSources, window: &mut Window, cx: &mut Context<Self>) {
        window.push_notification(Notification::info("Downloading sources of the libraries shown decompiled…").title("Download Sources"), cx);
        let task = self.code_index.update(cx, |index, cx| index.download_all_sources(cx));
        cx.spawn_in(window, async move |_, cx| {
            let (done, failed) = task.await;
            cx.update(|window, cx| {
                let notification = match (done, failed.len()) {
                    (0, 0) => Notification::info("Every library already has its sources"),
                    (_, 0) => Notification::success(format!("Downloaded the sources of {done} {}", if done == 1 { "library" } else { "libraries" })),
                    _ => Notification::warning(format!("Downloaded {done}; not found for {}:\n{}", failed.len(), failed.join("\n"))),
                };
                window.push_notification(notification.title("Download Sources"), cx);
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn select_in_project(&mut self, _: &SelectInProject, _: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let path = editor.read(cx).path().to_owned();
        self.tools.open(ToolWindow::Project);
        self.project.update(cx, |project, cx| project.reveal(&path, cx));
        cx.notify();
    }

    /// Alt+3: the Find tool window, once a search has run (as in IntelliJ,
    /// where it appears with the first search).
    pub(super) fn toggle_find(&mut self, _: &ToggleFindWindow, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.read(cx).is_empty() {
            return;
        }
        self.shortcut_tool(ToolWindow::Find, window, cx);
    }

    /// Shows search results: the Find tool window opens on its side.
    pub(super) fn show_find_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tools.open(ToolWindow::Find);
        self.focus_tool(ToolWindow::Find, window, cx);
        // From a popup, which gives the focus back when it closes.
        if self.popup_opener.is_some() {
            self.popup_opener = window.focused(cx);
        }
        cx.notify();
    }

    pub(super) fn file_action(&mut self, action: crate::ui::file_menus::FileAction, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::diff_view::DiffSource;
        use crate::ui::file_menus::FileAction;
        match action {
            FileAction::ShowDiff(path) => {
                let unversioned = self.model.read(cx).project_status().entries.iter().any(|e| e.path == path && e.kind == crate::git::StatusKind::Unversioned);
                self.open_diff(DiffSource::WorkingTree { path, unversioned }, cx)
            }
            FileAction::OpenFile(path) => self.open_file(path, None, window, cx),
            FileAction::OpenAt { path, line, col } => self.open_at(path, line, col, window, cx),
            FileAction::OpenInSplit(path) => self.open_in_split(path, window, cx),
            FileAction::ShowLocalHistory(path) => self.show_local_history_of(path, window, cx),
            FileAction::PutLocalHistoryLabel => self.put_local_history_label(window, cx),
            FileAction::RecentChanges => self.recent_changes(window, cx),
            FileAction::FindUsages(path) => {
                let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
                let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
                let stem = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                match crate::domain::project_files::class_declaration(&text, &stem) {
                    Some(offset) => {
                        self.find.update(cx, |view, cx| view.find_usages(path, text, offset, cx));
                        self.show_find_window(window, cx);
                        cx.notify();
                    }
                    None => window.push_notification(Notification::info(format!("No class {stem} declared in the file")).title("Find Usages"), cx),
                }
            }
            FileAction::RefactorRename(path) => self.rename_file_refactoring(path, window, cx),
            FileAction::SafeDelete(paths) => self.safe_delete_files(paths, window, cx),
            FileAction::MoveCode(moves) => self.move_code(moves, window, cx),
            FileAction::CleanUp { items, clean_up } => self.clean_up_files(&items, clean_up, window, cx),
            FileAction::Annotate(path) => self.annotate(path, None, window, cx),
            FileAction::ShowHistory(path) => self.show_history(path, cx),
            FileAction::CompareWithRevision(path) => {
                // The file's root becomes the active one; revisions are its.
                let path = self.model.update(cx, |m, cx| m.focus_path(&path, cx)).map(|(_, own)| own).unwrap_or(path);
                let workspace = cx.entity();
                dialogs::compare_file_with_revision(
                    self.model.clone(),
                    path,
                    Rc::new(move |source, _, cx| workspace.update(cx, |this, cx| this.open_diff(source, cx))),
                    window,
                    cx,
                );
            }
            FileAction::CompareWithBranch(path) => {
                let path = self.model.update(cx, |m, cx| m.focus_path(&path, cx)).map(|(_, own)| own).unwrap_or(path);
                let workspace = cx.entity();
                dialogs::compare_file_with(
                    self.model.clone(),
                    path,
                    Rc::new(move |source, _, cx| workspace.update(cx, |this, cx| this.open_diff(source, cx))),
                    window,
                    cx,
                );
            }
            FileAction::CompareWithClipboard(path) => {
                let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
                self.open_diff(DiffSource::Clipboard { path, text, title: "Clipboard".to_owned() }, cx)
            }
            FileAction::CompareWithFile(path) => {
                let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Compare With".into()) });
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(picked))) = paths.await else { return };
                    let Some(other) = picked.into_iter().next() else { return };
                    this.update(cx, |this, cx| this.open_diff(DiffSource::Files { path, other }, cx)).ok();
                })
                .detach();
            }
            FileAction::CompareFiles { path, other } => self.open_diff(DiffSource::Files { path, other }, cx),
            FileAction::CommitFiles(paths) => {
                self.show_left_tab(LeftTab::Commit, window, cx);
                self.commit.update(cx, |commit, cx| commit.commit_only(paths, window, cx));
                cx.notify();
            }
            FileAction::Branches => self.open_branches(window, cx),
            FileAction::Unstash => {
                self.show_left_tab(LeftTab::Stash, window, cx);
            }
            FileAction::Moved { from, to } => {
                if let (Some(root), Some(store)) = (self.model.read(cx).project_root().map(|r| r.to_path_buf()), crate::infra::file_type_store::DiskFileTypes::new()) {
                    let abs = |p: &str| root.join(p).to_string_lossy().replace('\\', "/");
                    crate::usecase::override_file_type::file_moved(&store, &abs(&from), &abs(&to)).ok();
                }
                self.retarget_tabs(&from, &to, window, cx);
                self.code_index.update(cx, |index, cx| index.refresh(cx));
                self.model.update(cx, |m, cx| m.reload(cx));
            }
            FileAction::SetExcluded { dir, excluded } => {
                let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
                let Some(store) = crate::infra::excluded_store::DiskExcluded::for_project(&root) else { return };
                match crate::usecase::mark_directory::set_excluded(&store, &dir, excluded) {
                    Ok(true) => self.code_index.update(cx, |index, cx| index.refresh(cx)),
                    Ok(false) => {}
                    Err(error) => window.push_notification(Notification::error(error).title("Mark Directory As"), cx),
                }
            }
            FileAction::SetFileType { path, language } => {
                let Some(root) = self.model.read(cx).project_root().map(|r| r.to_path_buf()) else { return };
                let Some(store) = crate::infra::file_type_store::DiskFileTypes::new() else { return };
                let file = root.join(&path).to_string_lossy().replace('\\', "/");
                match crate::usecase::override_file_type::set_file_type(&store, &file, language.as_deref()) {
                    Ok(true) => {
                        let language = language.unwrap_or_else(|| crate::ui::file_editor::language_for(&path).to_owned());
                        let editors: Vec<_> = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).filter(|v| v.read(cx).path() == path).collect();
                        for editor in editors {
                            editor.update(cx, |e, cx| e.set_language(language.clone(), cx));
                        }
                    }
                    Ok(false) => {}
                    Err(error) => window.push_notification(Notification::error(error).title("Override File Type"), cx),
                }
            }
            FileAction::InspectCode { items, scope } => self.inspect_code(items, scope, window, cx),
            FileAction::AnalyzeDependencies { items, scope } => self.analyze_dependencies(items, scope, window, cx),
            FileAction::RepairFiles(files) => {
                self.code_index.update(cx, |index, cx| {
                    for file in &files {
                        index.refresh_file(file, cx);
                    }
                });
                self.files_changed_on_disk(files, window, cx);
            }
            FileAction::Created(paths) => crate::ui::add_to_git::offer(self.model.clone(), paths, window, cx),
            FileAction::NewModule => self.new_module(window, cx),
            FileAction::NewVectorAsset(folder) => self.new_vector_asset(&folder, window, cx),
            FileAction::FilesChanged => {
                self.code_index.update(cx, |index, cx| index.refresh(cx));
                self.model.update(cx, |m, cx| m.reload(cx));
            }
            FileAction::FindInPath { dir, replace } => {
                self.find_in = Some(dir);
                self.open_find_popup(replace, window, cx);
            }
        }
    }

    /// A diff's gutter and annotation actions.
    pub fn on_diff_event(&mut self, diff: &Entity<DiffView>, event: &crate::ui::diff_view::DiffEvent, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::diff_view::DiffEvent;
        // The diff's paths are its repository's own (a nested root's).
        let root = diff.read(cx).repository().map(|r| r.root().to_path_buf());
        let project_path = |this: &Self, path: &str, cx: &App| match &root {
            Some(root) => this.model.read(cx).project_path(root, path),
            None => path.to_owned(),
        };
        match event {
            DiffEvent::SelectInLog(hash) => {
                window.activate_window();
                self.tools.open(ToolWindow::Git);
                self.bottom_tab = BottomTab::Log;
                let hash = hash.clone();
                self.model.update(cx, |m, cx| m.select_hash(Some(hash), cx));
                cx.notify();
            }
            DiffEvent::OpenDiff(source) => {
                window.activate_window();
                self.open_diff(source.clone(), cx);
            }
            DiffEvent::Annotate { path, revision } => {
                window.activate_window();
                let path = project_path(self, path, cx);
                self.annotate(path, revision.clone(), window, cx);
            }
            DiffEvent::Escape => {
                // IntelliJ's ChangesViewEditorDiffPreview / TreeHandlerEditorDiffPreview.handleEscapeKey.
                let Some(owner) = self.diff_preview_of else { return };
                if diff == &self.diff && self.front == Front::Diff && self.active_group == 0 {
                    self.close_front(Front::Diff, cx);
                    // Shelf and Stash are Commit tool window tabs, or Git
                    // tool window tabs with non-modal commit off.
                    let tab_shown = |this: &Self, left: LeftTab, bottom: BottomTab| {
                        if Settings::get(cx).non_modal_commit {
                            this.tools.is_open(ToolWindow::Commit) && this.left_tab == left
                        } else {
                            this.tools.is_open(ToolWindow::Git) && this.bottom_tab == bottom
                        }
                    };
                    match owner {
                        PreviewOwner::Commit if self.tools.is_open(ToolWindow::Commit) => self.commit.update(cx, |commit, cx| commit.focus_tree(window, cx)),
                        PreviewOwner::Changes if self.tools.is_open(ToolWindow::Changes) => self.changes.update(cx, |changes, cx| changes.focus_tree(window, cx)),
                        PreviewOwner::Shelf if tab_shown(self, LeftTab::Shelf, BottomTab::Shelf) => self.shelf.update(cx, |shelf, cx| shelf.focus_tree(window, cx)),
                        PreviewOwner::Stash if tab_shown(self, LeftTab::Stash, BottomTab::Stash) => self.stash.update(cx, |stash, cx| stash.focus_tree(window, cx)),
                        _ => {}
                    }
                }
            }
            DiffEvent::OpenInWindow => {
                let view = diff.read(cx);
                let (Some(repository), Some(source)) = (view.repository().cloned(), view.source().cloned()) else { return };
                crate::ui::diff_window::open(repository, source, cx.entity().downgrade(), window.window_handle(), cx);
            }
        }
    }

    /// Jump to Source from a diff in another window.
    pub fn go_to_diff_target(&mut self, root: Option<std::path::PathBuf>, mut target: crate::index::nav::Target, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(root) = root {
            target.path = self.model.read(cx).project_path(&root, &target.path);
        }
        self.go_to_target(target, window, cx)
    }

    /// Files changed outside the project window (a separate diff window saved).
    pub fn reload_model(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.reload(cx));
    }

    /// Show Diff in a New Tab: the diff in a tab of its own, which later
    /// previews don't replace.
    pub(super) fn open_diff_in_new_tab(&mut self, source: crate::ui::diff_view::DiffSource, window: &mut Window, cx: &mut Context<Self>) {
        self.save_before_diff(&source, cx);
        let Some((repository, source)) = self.route_diff(source, cx) else { return };
        let view = cx.new(DiffView::new);
        let subscriptions = vec![
            cx.subscribe_in(&view, window, |this, diff, event: &crate::ui::navigate::OpenTarget, window, cx| {
                let mut target = event.0.clone();
                if let Some(root) = diff.read(cx).repository().map(|r| r.root().to_path_buf()) {
                    target.path = this.model.read(cx).project_path(&root, &target.path);
                }
                this.go_to_target(target, window, cx)
            }),
            cx.subscribe(&view, |this, _, _: &crate::ui::diff_view::FilesChanged, cx| {
                this.model.update(cx, |m, cx| m.reload(cx));
            }),
            cx.subscribe_in(&view, window, |this, diff, event: &crate::ui::diff_view::DiffEvent, window, cx| this.on_diff_event(diff, event, window, cx)),
        ];
        view.update(cx, |diff, cx| diff.show(repository, source, cx));
        self.diff_tabs.push((view, subscriptions));
        self.focus_group(0, cx);
        self.front = Front::DiffTab(self.diff_tabs.len() - 1);
        cx.notify();
    }

    /// A diff's repository: local changes have project paths, and in a
    /// multi-root project open in the root that holds the file.
    fn route_diff(&self, source: crate::ui::diff_view::DiffSource, cx: &gpui_kit::App) -> Option<(crate::git::Repository, crate::ui::diff_view::DiffSource)> {
        use crate::ui::diff_view::DiffSource;
        let mut repository = self.model.read(cx).repository().cloned()?;
        let mut source = source;
        if !self.model.read(cx).root_states().is_empty() {
            if let DiffSource::WorkingTree { path, .. }
            | DiffSource::Staged { path }
            | DiffSource::Unstaged { path }
            | DiffSource::Files { path, .. }
            | DiffSource::Clipboard { path, .. } = &mut source
            {
                if let Some((root, own)) = self.model.read(cx).route(path) {
                    repository = root;
                    *path = own;
                }
            }
        }
        Some((repository, source))
    }

    /// The local side of a diff is what the editor holds: unsaved text is
    /// saved first (IntelliJ diffs the document itself).
    fn save_before_diff(&mut self, source: &crate::ui::diff_view::DiffSource, cx: &mut Context<Self>) {
        use crate::ui::diff_view::DiffSource;
        let (DiffSource::WorkingTree { path, .. } | DiffSource::Unstaged { path } | DiffSource::Clipboard { path, .. }) = source else { return };
        let views: Vec<_> = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter())).map(|t| t.view.clone()).collect();
        for view in views {
            if view.read(cx).revision().is_none() && view.read(cx).path() == path {
                view.update(cx, |editor, cx| editor.save_now(cx));
            }
        }
    }

    pub(super) fn open_diff(&mut self, source: crate::ui::diff_view::DiffSource, cx: &mut Context<Self>) {
        use crate::ui::diff_view::DiffSource;
        self.save_before_diff(&source, cx);
        self.diff_preview_of = None;
        let Some(mut repository) = self.model.read(cx).repository().cloned() else { return };
        // Local changes have paths relative to the project: in a multi-root
        // project the diff opens in the root that holds the file.
        let mut source = source;
        if !self.model.read(cx).root_states().is_empty() {
            if let DiffSource::WorkingTree { path, .. }
            | DiffSource::Staged { path }
            | DiffSource::Unstaged { path }
            | DiffSource::Files { path, .. }
            | DiffSource::Clipboard { path, .. } = &mut source
            {
                if let Some((root, own)) = self.model.read(cx).route(path) {
                    repository = root;
                    *path = own;
                }
            }
        }
        // A diff replaces the annotations and the file editor in the editor area.
        self.focus_group(0, cx);
        self.front = Front::Diff;
        self.diff.update(cx, |diff, cx| diff.show(repository, source, cx));
        cx.notify();
    }

    pub(super) fn open_repository(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open Git Repository".into()),
        });
        let model = self.model.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                if let Some(path) = paths.into_iter().next() {
                    model.update(cx, |model, cx| model.open(path, cx));
                }
            }
        })
        .detach();
    }
}

/// The project's first module `res` folder with strings: `app/src/main/res`.
fn first_res(root: &std::path::Path) -> Option<std::path::PathBuf> {
    let modules = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir());
    let mut found: Vec<std::path::PathBuf> = modules.map(|m| m.join("src/main/res")).filter(|r| r.join("values/strings.xml").is_file()).collect();
    found.sort();
    found.into_iter().next()
}

/// The Android modules Inspect Code runs Lint on for a scope, by build:
/// those inside it and those holding a file or folder of it, each with the
/// variant picked in Build Variants.
fn lint_plan(root: &std::path::Path, items: &[(String, bool)], cx: &mut gpui_kit::App) -> Vec<(std::path::PathBuf, Vec<crate::usecase::inspect_code::LintModule>)> {
    let sync = crate::ui::sync_service::SyncService::global(cx);
    let cx: &gpui_kit::App = cx;
    let mut out = Vec::new();
    for (build_root, modules) in sync.read(cx).builds() {
        let picked: Vec<crate::usecase::inspect_code::LintModule> = modules
            .iter()
            .filter(|m| m.kind.is_android())
            .filter(|m| {
                let Ok(rel) = m.dir.strip_prefix(root) else { return false };
                let rel = rel.to_string_lossy().replace('\\', "/");
                items.iter().any(|(item, _)| item.is_empty() || rel == *item || rel.starts_with(&format!("{item}/")) || item.starts_with(&format!("{rel}/")) || rel.is_empty())
            })
            .map(|m| crate::usecase::inspect_code::LintModule { path: m.path.clone(), dir: m.dir.clone(), variant: crate::ui::sync_service::variant_of(build_root, m, cx) })
            .collect();
        if !picked.is_empty() {
            out.push((build_root.clone(), picked));
        }
    }
    out
}

/// Whether Optimize Imports goes to the file's language server: a language
/// Junction doesn't organize itself, with a server configured.
fn server_organizes(path: &str) -> bool {
    use crate::index::lang::Lang;
    Lang::from_path(path).is_some_and(|lang| !matches!(lang, Lang::Java | Lang::Kotlin) && crate::index::lsp::command_for(lang).is_some())
}

/// A member renamed in the editor whose uses in other files are renamed
/// once the rename there finishes (`MemberInplaceRenamer.performRefactoringRename`).
pub(super) struct PendingRename {
    path: String,
    old: String,
    declaration: String,
    occurrences: Vec<crate::domain::rename::Occurrence>,
    /// A class's file, named after it, renamed too.
    rename_file: bool,
    /// "class", "property"…, for Undo's question.
    kind: String,
}

/// A finished rename in the editor that reached other files, or one made
/// with the Rename dialog: what Undo in its file puts back.
pub(super) struct RenamedInPlace {
    /// The file renamed in (its new name when it was renamed).
    pub(super) path: String,
    /// Its text before a rename made in it (in place); None after the
    /// Rename dialog, whose edits include this file's.
    pub(super) before: Option<String>,
    /// Its text right after that in-place rename, kept when it's undone,
    /// for Redo.
    pub(super) after: Option<String>,
    /// IntelliJ's command name: "Renaming class Topic to Subject".
    pub(super) label: String,
    pub(super) files: crate::infra::project_files::DiskFiles,
    pub(super) renamed: crate::usecase::rename_symbol::Renamed,
}

/// The automatic renames a class's rename offers (Rename dialog options).
pub(super) struct Automatic {
    /// The renamed symbol's kind: only a class's offer any.
    kind: String,
    variables: bool,
    inheritors: bool,
    tests: bool,
    /// The class's file.
    declaration: String,
}

/// Where a rename's file is once it's undone: its old name when the rename
/// renamed it.
fn undone_path(renamed: &RenamedInPlace) -> String {
    // Move made a file from the one it emptied.
    let made = renamed.renamed.created.iter().zip(&renamed.renamed.deleted).find(|(made, _)| **made == renamed.path);
    if let Some((_, emptied)) = made {
        return emptied.clone();
    }
    match &renamed.renamed.file {
        Some((from, to)) if *to == renamed.path => from.clone(),
        _ => renamed.path.clone(),
    }
}

/// Where `word` is in `text`, as a whole word: 0-based lines and UTF-16
/// columns.
fn word_positions(text: &str, word: &str) -> Vec<(u32, u32)> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    for (line, content) in text.lines().enumerate() {
        for (at, _) in content.match_indices(word) {
            if content[..at].chars().next_back().is_some_and(is_word) || content[at + word.len()..].chars().next().is_some_and(is_word) {
                continue;
            }
            out.push((line as u32, content[..at].encode_utf16().count() as u32));
        }
    }
    out
}

/// A class, interface, enum or object: renamed in place with its file.
/// The Kotlin uses among `occurrences` that name the property behind the
/// Java accessor `old` rather than `old` itself, rewritten for `new`.
fn property_rewrites(files: &crate::infra::project_files::DiskFiles, occurrences: &[crate::domain::rename::Occurrence], old: &str, new: &str) -> Vec<crate::usecase::rename_symbol::Also> {
    use crate::usecase::rename_symbol::{Also, ProjectFiles as _};
    let mut paths: Vec<&str> = occurrences.iter().filter(|o| o.code && o.path.ends_with(".kt")).map(|o| o.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    let mut edits = Vec::new();
    for path in paths {
        let Ok(text) = files.read(path) else { continue };
        let at: Vec<usize> = occurrences
            .iter()
            .filter(|o| o.code && o.path == path)
            .filter_map(|o| crate::domain::rename::offset_of(&text, o.line, o.col))
            .filter(|&at| {
                let word: String = text[at..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                // `isDirty` names its property too, when not called.
                let property = word != old || !text[at + word.len()..].trim_start().starts_with('(');
                property && crate::domain::java_in_kotlin::getters(&word).iter().any(|g| g == old || crate::domain::java_in_kotlin::setter(g) == old)
            })
            .collect();
        if !at.is_empty() {
            edits.extend(crate::index::java_properties::rewrites(&text, &at, old, new).into_iter().map(|(range, new)| (path.to_owned(), range, new)));
        }
    }
    if edits.is_empty() {
        return Vec::new();
    }
    vec![Also { old: String::new(), new: String::new(), occurrences: Vec::new(), file: None, edits }]
}

/// The edits of a rename of the Kotlin property `old` that a Java getter and
/// setter make, in every file of `occurrences`.
fn accessor_renames(files: &crate::infra::project_files::DiskFiles, occurrences: &[crate::domain::rename::Occurrence], old: &str, new: &str) -> Vec<crate::usecase::rename_symbol::Also> {
    use crate::usecase::rename_symbol::{Also, ProjectFiles as _};
    let mut paths: Vec<&str> = occurrences.iter().filter(|o| o.code).map(|o| o.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    let mut edits = Vec::new();
    for path in paths {
        let Ok(text) = files.read(path) else { continue };
        let at: Vec<usize> = occurrences.iter().filter(|o| o.code && o.path == path).filter_map(|o| crate::domain::rename::offset_of(&text, o.line, o.col)).collect();
        let kotlin = path.ends_with(".kt") || path.ends_with(".kts");
        edits.extend(crate::index::java_properties::property_edits(&text, kotlin, &at, old, new).into_iter().map(|(range, new)| (path.to_owned(), range, new)));
    }
    vec![Also { old: String::new(), new: String::new(), occurrences: Vec::new(), file: None, edits }]
}

fn is_class(kind: &str) -> bool {
    matches!(kind, "class" | "interface" | "enum" | "struct" | "protocol" | "trait")
}

/// Where Shift+F6 renames in the editor, as IntelliJ's in-place renamers do,
/// or None for the Rename dialog: a local variable or a parameter all of
/// whose occurrences are code in this file (`VariableInplaceRenamer`), or a
/// member (property, function, field…) used in code in this file
/// (`MemberInplaceRenamer`; its mentions in comments and strings stay, as
/// the in-place rename leaves them by default). The uses in this file, and
/// those in other files, renamed when the rename here finishes; a Kotlin /
/// Java class's file named after it renamed then too. Not for an
/// `override` (IntelliJ asks about the base declaration first) or a Java
/// field with accessors (it offers to rename them too).
fn in_place_occurrences(target: &crate::index::service::RenameTarget, path: &str, text: &str) -> Option<(Vec<(u32, u32)>, Vec<crate::domain::rename::Occurrence>)> {
    let code: Vec<&crate::domain::rename::Occurrence> = target.occurrences.iter().filter(|o| o.code && o.other.is_none()).collect();
    if !code.iter().any(|o| o.path == path) {
        return None;
    }
    match target.kind.as_str() {
        "variable" | "parameter" | "type parameter" if target.occurrences.iter().all(|o| o.path == path && o.code && o.other.is_none()) => {}
        "variable" | "parameter" | "type parameter" => return None,
        // A class (`KotlinMemberInplaceRenameHandler` takes any named
        // declaration; Java's `MemberInplaceRenameHandler` any member).
        kind if is_class(kind) && (path.ends_with(".kt") || path.ends_with(".java")) => {}
        // A Java getter's and setter's: the dialog, as IntelliJ's
        // `RenameJavaSyntheticPropertyHandler`.
        "property" if target.declaration.ends_with(".java") => return None,
        "property" | "function" | "method" | "constant" | "enum member" | "field" => {
            // A Java accessor used here as a Kotlin property: not the name
            // to edit in place.
            if target.kind == "method" && code.iter().any(|o| o.path == path && !o.text.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == target.name)) {
                return None;
            }
            if code.iter().any(|o| o.text.split_whitespace().any(|w| w == "override")) {
                return None;
            }
            if target.kind == "field" && path.ends_with(".java") {
                let mut cap = target.name.chars();
                let cap: String = cap.next().map(|c| c.to_uppercase().chain(cap).collect()).unwrap_or_default();
                if ["get", "set", "is"].iter().any(|p| text.contains(&format!("{p}{cap}("))) {
                    return None;
                }
            }
        }
        _ => return None,
    }
    let here = code.iter().filter(|o| o.path == path).map(|o| (o.line, o.col)).collect();
    let elsewhere = code.iter().filter(|o| o.path != path).map(|o| (*o).clone()).collect();
    Some((here, elsewhere))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rename::Occurrence;
    use crate::index::service::RenameTarget;

    fn at(path: &str, line: u32) -> Occurrence {
        Occurrence { path: path.into(), line, col: 0, text: String::new(), code: true, other: None }
    }

    #[test]
    fn a_class_is_renamed_in_the_editor() {
        let target = |kind: &str, declaration: &str| RenameTarget { name: "Topic".into(), kind: kind.into(), declaration: declaration.into(), occurrences: vec![at("a/Topic.kt", 2), at("b/Use.kt", 5)] };
        let (here, elsewhere) = in_place_occurrences(&target("class", "a/Topic.kt"), "a/Topic.kt", "").expect("in place");
        assert_eq!(here, [(2, 0)]);
        assert_eq!(elsewhere.len(), 1);
        assert!(in_place_occurrences(&target("interface", "a/Topic.kt"), "b/Use.kt", "").is_some(), "from a use");
        // Another language's classes keep the dialog.
        let swift = RenameTarget { occurrences: vec![at("a/Topic.swift", 2)], ..target("class", "a/Topic.swift") };
        assert!(in_place_occurrences(&swift, "a/Topic.swift", "").is_none());
    }
}

/// IntelliJ's "Problems Detected": the collisions, then Continue or Cancel.
pub(super) fn problems_detected(conflicts: Vec<String>, run: Rc<dyn Fn(&mut Window, &mut App)>, window: &mut Window, cx: &mut App) {
    // After the dialog being confirmed has closed.
    window.defer(cx, move |window, cx| {
        crate::ui::dialogs::choose("Problems Detected", "The following problems were found:", conflicts, "Cancel", vec![("Continue", run)], window, cx);
    });
}
