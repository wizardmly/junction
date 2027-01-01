//! Find / Replace in Files and Search Everywhere popups.

use super::*;

/// What Find Action offers on the Welcome window.
const WELCOME_ACTIONS: [&str; 7] = ["New Project…", "Open…", "Get from Version Control…", "Create Git Repository…", "Settings…", "Keyboard Shortcuts", "Exit"];

impl Workspace {
    /// The Module / Scope tabs' view of the project.
    pub(super) fn scope_data(&self, cx: &gpui_kit::App) -> crate::ui::find_popup::ScopeData {
        let current_file = self.editor().filter(|e| e.read(cx).revision().is_none()).map(|e| e.read(cx).path().to_owned());
        let open_files: Vec<String> = self.editors.iter().filter(|t| t.view.read(cx).revision().is_none()).map(|t| t.view.read(cx).path().to_owned()).collect();
        let local_changes: Vec<String> = self.model.read(cx).project_status().entries.iter().map(|e| e.path.clone()).collect();
        let mut recently_changed = self.recently_changed.to_vec();
        recently_changed.extend(local_changes.iter().filter(|p| !self.recently_changed.contains(p)).cloned());
        crate::ui::find_popup::ScopeData {
            open_files,
            current_file,
            recent_files: self.recent_files.to_vec(),
            recently_changed,
            local_changes,
            // Listed off the UI thread (`load_find_modules`): a large
            // project's file list takes a while.
            modules: Vec::new(),
        }
    }

    /// Find in Files (Ctrl+Shift+F) / Replace in Files (Ctrl+Shift+R).
    pub(super) fn open_find_popup(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.read(cx).repository().is_none() {
            return;
        }
        self.remember_opener(window, cx);
        if self.find_popup.is_none() {
            let index = self.code_index.clone();
            let popup = cx.new(|cx| crate::ui::find_popup::FindPopup::new(index, window, cx));
            let subscription = cx.subscribe_in(&popup, window, |this, _, event: &crate::ui::find_popup::FindEvent, window, cx| {
                use crate::ui::find_popup::FindEvent;
                match event {
                    FindEvent::Open(target) => this.go_to_target(target.clone(), window, cx),
                    FindEvent::Close => this.close_popups(window, cx),
                    // As IntelliJ's `FindPopupPanel.canBeClosed`: not when
                    // pinned, behind another application or under a dialog.
                    FindEvent::FocusLost => {
                        let pinned = this.find_popup.as_ref().is_some_and(|(p, _)| p.read(cx).is_pinned());
                        if this.show_find_popup && !pinned && window.is_window_active() && !gpui_kit::component::WindowExt::has_active_dialog(window, cx) {
                            this.show_find_popup = false;
                            cx.notify();
                        }
                    }
                    FindEvent::ShowInFindWindow(request) => {
                        let request = request.clone();
                        this.find.update(cx, |view, cx| view.find_text(request, cx));
                        this.show_find_window(window, cx);
                        cx.notify();
                    }
                    FindEvent::FilesChanged(paths) => this.files_changed(paths.clone(), window, cx),
                }
            });
            self.find_popup = Some((popup, subscription));
        }
        let text = self.editor().and_then(|e| e.read(cx).search_text(cx));
        let data = self.scope_data(cx);
        if let Some((popup, _)) = &self.find_popup {
            let dir = self.find_in.take();
            popup.update(cx, |p, cx| {
                p.show(replace, text, data, window, cx);
                // Find in Files… on a folder: the Directory tab on it.
                if let Some(dir) = dir {
                    p.show_directory(dir, window, cx);
                }
            });
        }
        self.show_find_popup = true;
        self.load_find_modules(cx);
        cx.notify();
    }

    /// The Module tab's modules: the project's files are listed (git
    /// ls-files, nested repositories) in the background, so the popup
    /// opens at once, as IntelliJ's does.
    fn load_find_modules(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.code_index.read(cx).root().map(|r| r.to_path_buf()) else { return };
        let Some((popup, _)) = &self.find_popup else { return };
        let popup = popup.downgrade();
        let modules = cx.background_spawn(async move { modules_of(&crate::index::store::list_files(&root)) });
        cx.spawn(async move |_, cx| {
            let modules = modules.await;
            popup.update(cx, |p, cx| p.set_modules(modules, cx)).ok();
        })
        .detach();
    }

    /// Remembers the focus for [`Self::close_popups`].
    pub(super) fn remember_opener(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.show_find_popup && !self.show_search_everywhere && !self.run_anything.open {
            self.popup_opener = window.focused(cx);
        }
    }

    pub(super) fn close_popups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_find_popup = false;
        self.show_search_everywhere = false;
        self.run_anything.open = false;
        // Unless what was picked has the focus, back to where it was.
        let opener = self.popup_opener.take();
        let moved = self.center_focused(window, cx);
        match opener.filter(|o| *o != self.focus && !moved) {
            Some(opener) => window.focus(&opener, cx),
            None => self.focus_center(window, cx),
        }
        cx.notify();
    }

    pub(super) fn render_popups(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut out: Vec<gpui_kit::AnyElement> = Vec::new();
        let popup = self.find_popup.as_ref().filter(|_| self.show_find_popup).map(|(p, _)| (p.clone(), p.read(cx).is_pinned()));
        if let Some((popup, pinned)) = popup {
            if !pinned {
                out.push(
                    div()
                        .id("popup-backdrop")
                        .absolute()
                        .inset_0()
                        .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, _, window, cx| this.close_popups(window, cx)))
                        .into_any_element(),
                );
            }
            out.push(div().absolute().top(px(72.)).left_0().right_0().flex().justify_center().child(popup).into_any_element());
        }
        if let Some((se, _)) = self.search_everywhere.as_ref().filter(|_| self.show_search_everywhere) {
            out.push(
                div()
                    .id("se-backdrop")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, _, window, cx| this.close_popups(window, cx)))
                    .into_any_element(),
            );
            out.push(div().absolute().top(px(96.)).left_0().right_0().flex().justify_center().child(se.clone()).into_any_element());
        }
        out.extend(self.run_anything_popup(cx));
        if out.is_empty() {
            return out;
        }
        // The editor's sticky lines, gutter icons and squiggles are painted
        // late: the popups have to be later still.
        vec![gpui_kit::deferred(div().absolute().inset_0().children(out)).with_priority(crate::ui::common::POPUP_LAYER).into_any_element()]
    }

    /// Every command Find Action (Ctrl+Shift+A) and the Actions tab know.
    pub(super) fn action_entries(&self, cx: &mut Context<Self>) -> Vec<crate::ui::search_everywhere::ActionEntry> {
        use crate::ui::search_everywhere::ActionEntry;
        let weak = cx.entity().downgrade();
        let mut out = Vec::new();
        // The active keymap's shortcuts where the Keymap page knows the action.
        let labels = crate::ui::keymap::labels_by_name(cx);
        // The Code group's commands work in the open editor.
        let has_editor = self.editor().is_some();
        let mut add = |name: &str, shortcut: &str, group: &str, run: VcsRun| {
            let weak = weak.clone();
            out.push(ActionEntry {
                name: name.to_owned(),
                shortcut: labels.get(name).cloned().unwrap_or_else(|| crate::ui::file_menus::shortcut_label(shortcut)),
                group: group.to_owned(),
                synonyms: Vec::new(),
                run: Rc::new(move |window, cx| {
                    weak.update(cx, |this, cx| run(this, window, cx)).ok();
                }),
                enabled: group != "Code" || has_editor,
            });
        };
        let op = |f: fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| -> VcsRun { Rc::new(f) };
        for (name, shortcut, run) in self.vcs_operations(cx).into_iter().flatten() {
            // The VCS popup ends with Settings…, which is a File command.
            add(name, shortcut, if name == "Settings…" { "File" } else { "Git" }, run);
        }
        let navigate: Vec<(&str, &str, VcsRun)> = vec![
            ("Search Everywhere", "Double Shift", op(|this, window, cx| this.open_search_everywhere(SeTab::All, window, cx))),
            ("Run Anything", "Double Ctrl", op(|this, window, cx| this.open_run_anything(window, cx))),
            ("Find in Files…", "Ctrl+Shift+F", op(|this, window, cx| this.open_find_popup(false, window, cx))),
            ("Replace in Files…", "Ctrl+Shift+R", op(|this, window, cx| this.open_find_popup(true, window, cx))),
            ("Go to Class…", "Ctrl+N", op(|this, window, cx| this.open_search_everywhere(SeTab::Classes, window, cx))),
            ("Go to File…", "Ctrl+Shift+N", op(|this, window, cx| this.open_search_everywhere(SeTab::Files, window, cx))),
            ("Go to Symbol…", "Ctrl+Alt+Shift+N", op(|this, window, cx| this.open_search_everywhere(SeTab::Symbols, window, cx))),
            ("Go to Text…", "", op(|this, window, cx| this.open_search_everywhere(SeTab::Text, window, cx))),
            ("Recent Files", "Ctrl+E", op(|this, window, cx| this.recent_files_popup(window, cx))),
            ("File Structure", "Ctrl+F12", op(|this, window, cx| this.file_structure(window, cx))),
            ("Go to Line:Column…", "Ctrl+G", op(|this, window, cx| this.goto_line(window, cx))),
            ("Back", "Ctrl+Alt+Left", op(|this, window, cx| this.navigate_back(&NavigateBack, window, cx))),
            ("Forward", "Ctrl+Alt+Right", op(|this, window, cx| this.navigate_forward(&NavigateForward, window, cx))),
            ("Select in Project View", "Alt+F1", op(|this, window, cx| this.select_in_project(&SelectInProject, window, cx))),
        ];
        for (name, shortcut, run) in navigate {
            add(name, shortcut, "Navigate", run);
        }
        let code: Vec<(&str, &str, VcsRun)> = vec![
            ("Optimize Imports", "Ctrl+Alt+O", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.optimize_imports(window, cx));
                }
            })),
            ("Reformat Code", "Ctrl+Alt+L", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.reformat_code(window, cx));
                }
            })),
            ("Reformat File…", "Ctrl+Alt+Shift+L", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.reformat_file(window, cx));
                }
            })),
            ("Rearrange Code", "", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.rearrange_code(window, cx));
                }
            })),
            ("Refactor This…", "Ctrl+Alt+Shift+T", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.refactor_this(window, cx));
                }
            })),
            ("Introduce Variable…", "Ctrl+Alt+V", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.introduce(crate::ui::introduce_dialog::Introduce::Variable, window, cx));
                }
            })),
            ("Introduce Constant…", "Ctrl+Alt+C", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.introduce(crate::ui::introduce_dialog::Introduce::Constant, window, cx));
                }
            })),
            ("Introduce Field…", "Ctrl+Alt+F", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.introduce(crate::ui::introduce_dialog::Introduce::Field, window, cx));
                }
            })),
            ("Generate…", "Alt+Insert", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.generate(window, cx));
                }
            })),
            ("Override Methods…", "Ctrl+O", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.override_methods(false, window, cx));
                }
            })),
            ("Implement Methods…", "Ctrl+I", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.override_methods(true, window, cx));
                }
            })),
            ("Surround With…", "Ctrl+Alt+T", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.surround_with(window, cx));
                }
            })),
            ("Surround with Live Template…", "Ctrl+Alt+J", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.surround_with_live_template(window, cx));
                }
            })),
            ("Open Translations Editor", "", op(|this, window, cx| {
                let path = this.editor().map(|e| e.read(cx).path().to_owned()).unwrap_or_default();
                this.open_translations(&path, window, cx);
            })),
            ("Quick Definition", if cfg!(target_os = "macos") { "⌘Y" } else { "Ctrl+Shift+I" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.quick_definition(window, cx));
                }
            })),
            ("Highlight Usages in File", if cfg!(target_os = "macos") { "⇧⌘F7" } else { "Ctrl+Shift+F7" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.highlight_usages_in_file(window, cx));
                }
            })),
            ("Next Highlighted Error", "F2", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_error(true, window, cx));
                }
            })),
            ("Previous Highlighted Error", "Shift+F2", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_error(false, window, cx));
                }
            })),
            ("Show Error Description", if cfg!(target_os = "macos") { "⌘F1" } else { "Ctrl+F1" }, op(|this, _, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.show_error_description(cx));
                }
            })),
            ("Complete Current Statement", if cfg!(target_os = "macos") { "⇧⌘Enter" } else { "Ctrl+Shift+Enter" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.complete_current_statement(window, cx));
                }
            })),
            ("Go to Implementation(s)", "Ctrl+Alt+B", op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_implementation(window, cx));
                }
            })),
            ("Go to Type Declaration", if cfg!(target_os = "macos") { "⇧⌘B" } else { "Ctrl+Shift+B" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_type_declaration(window, cx));
                }
            })),
            ("Go to Test", if cfg!(target_os = "macos") { "⇧⌘T" } else { "Ctrl+Shift+T" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_test(window, cx));
                }
            })),
            ("Related Symbol…", if cfg!(target_os = "macos") { "⌃⌘↑" } else { "Ctrl+Alt+Home" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_related(window, cx));
                }
            })),
            ("Next Method", if cfg!(target_os = "macos") { "⌃↓" } else { "Alt+Down" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.method_up_down(true, window, cx));
                }
            })),
            ("Previous Method", if cfg!(target_os = "macos") { "⌃↑" } else { "Alt+Up" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.method_up_down(false, window, cx));
                }
            })),
            ("Move Caret to Matching Brace", if cfg!(target_os = "macos") { "⌃M" } else { "Ctrl+Shift+M" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.match_brace(window, cx));
                }
            })),
            ("Custom Folding…", if cfg!(target_os = "macos") { "⌥⌘." } else { "Ctrl+Alt+." }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_custom_region(window, cx));
                }
            })),
            ("Move Caret to Code Block Start", if cfg!(target_os = "macos") { "⌥⌘[" } else { "Ctrl+[" }, op(|this, _, cx| if let Some(editor) = this.editor().cloned() { editor.update(cx, |e, cx| e.code_block(false, false, cx)) })),
            ("Move Caret to Code Block End", if cfg!(target_os = "macos") { "⌥⌘]" } else { "Ctrl+]" }, op(|this, _, cx| if let Some(editor) = this.editor().cloned() { editor.update(cx, |e, cx| e.code_block(true, false, cx)) })),
            ("Go to Super Method", if cfg!(target_os = "macos") { "⌘U" } else { "Ctrl+U" }, op(|this, window, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.goto_super(window, cx));
                }
            })),
            ("Show Usages", crate::ui::file_editor::SHOW_USAGES_LABEL, op(|this, _, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.show_usages(cx));
                }
            })),
            ("Rename…", "Shift+F6", op(|this, _, cx| {
                if let Some(editor) = this.editor().cloned() {
                    editor.update(cx, |e, cx| e.rename(cx));
                }
            })),
        ];
        for (name, shortcut, run) in code {
            add(name, shortcut, "Code", run);
        }
        let windows: Vec<(&str, &str, VcsRun)> = vec![
            ("Project", "Alt+1", op(|this, window, cx| this.toggle_project(&ToggleProjectWindow, window, cx))),
            ("Find", "Alt+3", op(|this, window, cx| this.toggle_find(&ToggleFindWindow, window, cx))),
            ("Terminal", "Alt+F12", op(|this, window, cx| this.shortcut_tool(ToolWindow::Terminal, window, cx))),
            ("Device Manager", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::DeviceManager, window, cx))),
            ("Running Devices", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::RunningDevices, window, cx))),
            ("Device Explorer", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::DeviceExplorer, window, cx))),
            ("Layout Inspector", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::LayoutInspector, window, cx))),
            ("Profiler", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::Profiler, window, cx))),
            ("App Inspection", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::AppInspection, window, cx))),
            ("Build", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::Build, window, cx))),
            ("Run", "Alt+4", op(|this, window, cx| this.shortcut_tool(ToolWindow::Run, window, cx))),
            ("Local History: Show History", "", op(|this, window, cx| this.show_local_history(window, cx))),
            ("Local History: Put Label…", "", op(|this, window, cx| this.put_local_history_label(window, cx))),
            ("Logcat", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::Logcat, window, cx))),
            ("Problems", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::Problems, window, cx))),
            ("TODO", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::Todo, window, cx))),
            ("Structure", "Alt+7", op(|this, window, cx| this.shortcut_tool(ToolWindow::Structure, window, cx))),
            ("Bookmarks", "Alt+2", op(|this, window, cx| this.shortcut_tool(ToolWindow::Bookmarks, window, cx))),
            ("Build Variants", "", op(|this, window, cx| this.shortcut_tool(ToolWindow::BuildVariants, window, cx))),
            ("Make Project", "Ctrl+F9", op(|this, _, cx| this.run.update(cx, |r, cx| r.make_project(cx)))),
            ("Run 'app'", "Shift+F10", op(|this, _, cx| this.run.update(cx, |r, cx| r.run(cx)))),
            ("Stop", "Ctrl+F2", op(|this, _, cx| this.run.update(cx, |r, cx| r.stop(cx)))),
            ("Attach Debugger to Android Process", "", op(|this, window, cx| this.attach_debugger(window, cx))),
            ("Import Tests from File…", "", op(|_, _, cx| crate::ui::test_view::import_from_file(cx))),
            ("Sync Project with Gradle Files", "", op(|_, _, cx| crate::ui::sync_service::SyncService::global(cx).update(cx, |s, cx| s.sync_all(cx)))),
            ("Git", "Alt+9", op(|this, window, cx| this.on_toggle_git(&ToggleGitWindow, window, cx))),
            ("Commit", "Alt+0", op(|this, window, cx| this.show_left_tab(LeftTab::Commit, window, cx))),
            ("Refresh", "Ctrl+Alt+Y", op(|this, window, cx| this.on_refresh(&Refresh, window, cx))),
            ("VCS Operations Popup…", "Alt+`", op(|this, window, cx| this.on_vcs_operations(&VcsOperations, window, cx))),
            ("Close Tab", "Ctrl+F4", op(|this, _, cx| this.close_active_tab(cx))),
            ("Select Next Tab", "Alt+Right", op(|this, window, cx| this.step_tab(1, window, cx))),
            ("Select Previous Tab", "Alt+Left", op(|this, window, cx| this.step_tab(-1, window, cx))),
            ("Reopen Closed Tab", "", op(|this, window, cx| this.reopen_closed_tab(window, cx))),
            ("Close All Tabs", "", op(|this, _, cx| {
                let all = (0..this.editors.len()).collect();
                this.close_tabs(all, cx);
            })),
        ];
        for (name, shortcut, run) in windows {
            add(name, shortcut, "Window", run);
        }
        let welcome = self.model.read(cx).repository().is_none();
        if welcome {
            out.clear();
        }
        let more = super::menu::find_action_entries(&out, weak, self.editor().cloned(), self.model.read(cx).unversioned(), cx);
        out.extend(more);
        if welcome {
            // The Welcome window has no project: what opens one, and the IDE's own.
            out.retain(|e| WELCOME_ACTIONS.contains(&e.name.as_str()) || e.name.starts_with("About "));
        }
        out
    }

    /// Search Everywhere on a tab; its own shortcut again toggles non-project items.
    pub(super) fn open_search_everywhere(&mut self, tab: SeTab, window: &mut Window, cx: &mut Context<Self>) {
        let welcome = self.model.read(cx).repository().is_none();
        // Without a project only Find Action has something to search.
        if welcome && tab != SeTab::Actions {
            return;
        }
        if let Some((se, _)) = &self.search_everywhere {
            if self.show_search_everywhere && se.read(cx).tab() == tab {
                se.update(cx, |se, cx| se.toggle_non_project(cx));
                return;
            }
        }
        self.remember_opener(window, cx);
        if self.search_everywhere.is_none() {
            let index = self.code_index.clone();
            let se = cx.new(|cx| crate::ui::search_everywhere::SearchEverywhere::new(index, window, cx));
            let subscription = cx.subscribe_in(&se, window, |this, _, event: &crate::ui::search_everywhere::SeEvent, window, cx| {
                use crate::ui::search_everywhere::SeEvent;
                match event {
                    SeEvent::Open(target) => this.go_to_target(target.clone(), window, cx),
                    SeEvent::Close => this.close_popups(window, cx),
                    // `SearchEverywhereUI.onFocusLost`: the focus stays
                    // where it went.
                    SeEvent::FocusLost => {
                        if this.show_search_everywhere {
                            this.show_search_everywhere = false;
                            cx.notify();
                        }
                    }
                    SeEvent::Run(run) => {
                        let run = run.clone();
                        window.defer(cx, move |window, cx| run(window, cx));
                    }
                    SeEvent::FindWindowText(request) => {
                        let request = request.clone();
                        this.find.update(cx, |view, cx| view.find_text(request, cx));
                        this.show_find_window(window, cx);
                        cx.notify();
                    }
                    SeEvent::FindWindowItems(title, items) => {
                        let (title, items) = (title.clone(), items.clone());
                        this.find.update(cx, |view, cx| view.show_items(title, items, cx));
                        this.show_find_window(window, cx);
                        cx.notify();
                    }
                }
            });
            self.search_everywhere = Some((se, subscription));
        }
        self.show_find_popup = false;
        let text = self.editor().and_then(|e| e.read(cx).selected_text(cx));
        let actions = self.action_entries(cx);
        if let Some((se, _)) = &self.search_everywhere {
            se.update(cx, |se, cx| {
                se.actions_only = welcome;
                se.show(tab, text, actions, window, cx)
            });
        }
        self.show_search_everywhere = true;
        cx.notify();
    }
}
