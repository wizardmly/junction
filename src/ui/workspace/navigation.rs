//! Code navigation: go to declaration / usages, Back / Forward, Recent
//! Files, File Structure, Go to Line.

use super::*;

impl Workspace {
    /// Go to Declaration's result: one target opens, several ask.
    pub(super) fn navigate(&mut self, targets: Vec<crate::index::nav::Target>, at: Option<gpui_kit::Point<gpui_kit::Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        match targets.len() {
            0 => Self::nav_hint("Cannot find declaration to go to", window, cx),
            1 => self.go_to_target(targets.into_iter().next().unwrap(), window, cx),
            _ => {
                let workspace = cx.entity().downgrade();
                let locations = targets.iter().map(|t| self.location_label(t, cx)).collect();
                crate::ui::navigate::choose_target(
                    "Choose Declaration",
                    targets,
                    locations,
                    at,
                    Rc::new(move |target, window, cx| {
                        workspace.update(cx, |this, cx| this.go_to_target(target, window, cx)).ok();
                    }),
                    window,
                    cx,
                );
            }
        }
    }

    /// A navigation miss, as IntelliJ's hint: information, not success.
    pub(super) fn nav_hint(message: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.push_notification(Notification::info(message.to_owned()).title("Go to Declaration"), cx);
    }

    /// Where a target is, for a chooser row: "dir/File.kt:12", or for a
    /// library file "JDK 17 › java/lang/String.java:120".
    pub(super) fn location_label(&self, target: &crate::index::nav::Target, cx: &gpui_kit::App) -> String {
        let line = target.line + 1;
        if crate::index::store::ProjectIndex::is_external(&target.path) {
            let index = self.code_index.read(cx).index.clone();
            let library = index.read().ok().and_then(|index| {
                let library = index.external.library_of(&target.path)?;
                let rel = std::path::Path::new(&target.path).strip_prefix(&library.root).ok()?.to_string_lossy().replace('\\', "/");
                Some(format!("{} › {rel}:{line}", library.name))
            });
            if let Some(label) = library {
                return label;
            }
        }
        format!("{}:{line}", target.path)
    }

    /// The implementation chooser's rows, as IntelliJ's: the class (a
    /// member's owner), its package, visibility, and module or library.
    pub(super) fn symbol_rows(&self, targets: &[crate::index::nav::Target], cx: &gpui_kit::App) -> Vec<crate::ui::navigate::SymbolRow> {
        use crate::index::store::ProjectIndex;
        let index = self.code_index.read(cx).index.clone();
        let Ok(index) = index.read() else { return Vec::new() };
        let root = index.root.clone();
        let project = gradle_project_name(&root);
        targets
            .iter()
            .map(|t| {
                let member = t.container.is_some() && matches!(t.label.split(' ').next(), Some("method" | "function" | "property" | "field" | "constructor"));
                // "Anonymous in f() in Main": the name says it all.
                let nameless = |shown: &str| crate::index::anonymous::names_one(shown);
                let (name, outer) = match (&t.container, member) {
                    (Some(c), true) if nameless(c) => (c.clone(), None),
                    (Some(c), true) => match c.rsplit_once('.') {
                        Some((outer, owner)) => (owner.to_owned(), Some(outer.to_owned())),
                        None => (c.clone(), None),
                    },
                    (c, _) => (t.name.clone(), c.clone()),
                };
                let file = if ProjectIndex::is_external(&t.path) { std::path::PathBuf::from(&t.path) } else { root.join(&t.path) };
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let kotlin = t.path.ends_with(".kt") || t.path.ends_with(".kts");
                let jvm = kotlin || t.path.ends_with(".java");
                let package = text.lines().take(200).map(str::trim).find_map(|l| l.strip_prefix("package ")).map(|p| p.split(';').next().unwrap_or(p).trim().to_owned());
                let package = match (package, outer) {
                    (Some(p), Some(o)) => Some(format!("{p}.{o}")),
                    (p, o) => p.or(o),
                };
                let symbol = index.file(&t.path).and_then(|e| e.symbols.iter().find(|s| s.kind.is_type() && s.name == name && (member || s.line == t.line)).cloned());
                // A lambda implementing a functional interface.
                let lambda = t.label.starts_with("lambda");
                let icon: gpui_kit::component::Icon = match &symbol {
                    // A layout, menu or manifest of Related Symbol.
                    None if t.path.ends_with(".xml") => crate::ui::common::file_icon(&t.path),
                    None if lambda => crate::ui::as_icons::CLASS_ANONYMOUS.into(),
                    None if nameless(&name) && kotlin => crate::ui::as_icons::OBJECT_KOTLIN.into(),
                    None if nameless(&name) => crate::ui::as_icons::CLASS_ANONYMOUS.into(),
                    Some(s) => crate::ui::project_view::type_icon(s, kotlin).into(),
                    None => crate::ui::navigate::symbol_icon(crate::index::symbols::SymbolKind::Class),
                };
                let visibility = (jvm && !lambda).then(|| {
                    let line = text.lines().nth(t.line as usize).unwrap_or("");
                    let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric()).collect();
                    let has = |w: &str| words.contains(&w);
                    let icon = if has("private") {
                        crate::ui::as_icons::VISIBILITY_PRIVATE
                    } else if has("protected") {
                        crate::ui::as_icons::VISIBILITY_PROTECTED
                    } else if has("internal") || !kotlin && !has("public") && !line.contains("interface") {
                        crate::ui::as_icons::VISIBILITY_PACKAGE
                    } else {
                        crate::ui::as_icons::VISIBILITY_PUBLIC
                    };
                    gpui_kit::component::Icon::from(icon)
                });
                let library = ProjectIndex::is_external(&t.path);
                let location = if library {
                    index
                        .external
                        .library_of(&t.path)
                        .map(|l| match &l.root_label {
                            Some(label) => format!("{} ({label})", l.name),
                            None => l.name.clone(),
                        })
                        .unwrap_or_else(|| t.path.clone())
                } else {
                    module_label(&root, &project, &t.path)
                };
                crate::ui::navigate::SymbolRow { name, package, icon, visibility, location, library, action: false }
            })
            .collect()
    }

    /// Go to Declaration on a declaration: its usages, as IntelliJ's Show
    /// Usages popup (one usage jumps straight there).
    pub(super) fn show_usages_popup(&mut self, path: String, text: String, offset: usize, at: Option<gpui_kit::Point<gpui_kit::Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        let task = self.code_index.read(cx).usages(path, text, offset, cx);
        cx.spawn_in(window, async move |this, cx| {
            let (word, usages) = task.await;
            this.update_in(cx, |this, window, cx| {
                let targets: Vec<crate::index::nav::Target> = usages
                    .into_iter()
                    .filter(|u| u.group != "Declarations")
                    .map(|u| crate::index::nav::Target { path: u.path, line: u.line, col: u.col, name: u.text, label: String::new(), container: None })
                    .collect();
                match targets.len() {
                    0 => window.push_notification(Notification::info(format!("No usages of {word} found")).title("Show Usages"), cx),
                    1 => this.go_to_target(targets.into_iter().next().unwrap(), window, cx),
                    _ => {
                        let locations = targets.iter().map(|t| this.location_label(t, cx)).collect();
                        let n = targets.len();
                        crate::ui::navigate::choose_target(format!("Usages of {word}   {n} usages"), targets, locations, at, this.picker_callback(cx), window, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Opens a file at a position, remembering where we were for Back.
    pub(super) fn go_to_target(&mut self, target: crate::index::nav::Target, window: &mut Window, cx: &mut Context<Self>) {
        self.open_at(target.path, target.line, target.col, window, cx);
    }

    pub(super) fn current_position(&self, cx: &gpui_kit::App) -> Option<(String, u32, u32)> {
        let editor = self.editor()?.read(cx);
        if editor.revision().is_some() {
            return None;
        }
        let (line, col) = editor.cursor(cx);
        Some((editor.path().to_owned(), line, col))
    }

    /// Opens a file at a navigation target, scrolled as IntelliJ's
    /// `OpenFileDescriptor`: to a third of the way down even when in view.
    pub(super) fn open_at(&mut self, path: String, line: u32, col: u32, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.current_position(cx);
        if here.as_ref().is_some_and(|(p, l, c)| *p != path || (*l, *c) != (line, col)) {
            self.remember_place(here);
        }
        self.open_file(path, None, window, cx);
        if let Some(editor) = self.editor().cloned() {
            editor.update(cx, |editor, cx| editor.navigate_to(line, col, window, cx));
        }
    }

    /// Opens a file at a place scrolled only when out of view: a place it
    /// was left (Back / Forward, edit locations, a restored session, where
    /// IntelliJ puts the editor's own state back) or the debugger's
    /// execution point (`MAKE_VISIBLE`).
    pub(super) fn reopen_at(&mut self, path: String, line: u32, col: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file(path, None, window, cx);
        if let Some(editor) = self.editor().cloned() {
            editor.update(cx, |editor, cx| editor.go_to(line, col, window, cx));
        }
    }

    /// Ctrl+Alt+Down / Up: the Find window's next / previous result, opened.
    /// Without results the keys go on to the editor (add a caret).
    pub(super) fn step_occurrence(&mut self, delta: isize, cx: &mut Context<Self>) {
        if !self.find.read(cx).has_occurrences() {
            cx.propagate();
            return;
        }
        self.find.update(cx, |find, cx| find.step(delta, cx));
    }

    /// Puts the place being left into Back and Recent Locations, unless
    /// the move is Back / Forward itself or a session coming or going.
    pub(super) fn remember_place(&mut self, here: Option<(String, u32, u32)>) {
        if !self.nav_hold {
            self.recent_places.extend_visit(here.clone());
            self.nav.jumped_from(here);
        }
    }

    pub(super) fn navigate_back(&mut self, _: &NavigateBack, window: &mut Window, cx: &mut Context<Self>) {
        self.step_history(false, window, cx);
    }

    pub(super) fn navigate_forward(&mut self, _: &NavigateForward, window: &mut Window, cx: &mut Context<Self>) {
        self.step_history(true, window, cx);
    }

    fn step_history(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.current_position(cx);
        self.recent_places.extend_visit(here.clone());
        let root = self.model.read(cx).project_root().map(std::path::Path::to_path_buf);
        // Places in files deleted since are dropped. (`join` keeps a
        // library file's absolute path.)
        let exists = |path: &str| root.as_ref().is_none_or(|root| root.join(path).is_file());
        let mut leaving = here;
        let target = loop {
            let step = if forward { self.nav.forward(leaving.take()) } else { self.nav.back(leaving.take()) };
            match step {
                Some(place) if !exists(&place.0) => continue,
                other => break other,
            }
        };
        let Some((path, line, col)) = target else { return };
        self.nav_hold = true;
        self.reopen_at(path, line, col, window, cx);
        self.nav_hold = false;
    }

    pub(super) fn picker_callback(&self, cx: &mut Context<Self>) -> Rc<dyn Fn(crate::index::nav::Target, &mut Window, &mut gpui_kit::App)> {
        let workspace = cx.entity().downgrade();
        Rc::new(move |target, window, cx| {
            workspace.update(cx, |this, cx| this.go_to_target(target, window, cx)).ok();
        })
    }

    /// A bookmark's place: a project path for files in the project.
    pub(super) fn bookmark_target(&self, bookmark: &crate::bookmarks::Bookmark, cx: &gpui_kit::App) -> crate::index::nav::Target {
        let file = std::path::Path::new(&bookmark.file);
        let path = match self.model.read(cx).project_root().and_then(|root| file.strip_prefix(root).ok()) {
            Some(own) => own.to_string_lossy().replace('\\', "/"),
            None => bookmark.file.clone(),
        };
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        crate::index::nav::Target { path, line: bookmark.line, col: 0, name, label: String::new(), container: None }
    }

    /// A bookmark of this project's files or of library sources (which sit
    /// in no other repository), not another project's.
    fn in_project(bookmark: &crate::bookmarks::Bookmark, root: Option<&std::path::Path>) -> bool {
        bookmark.in_project(root)
    }

    /// Show All Bookmarks (Shift+F11): the project's bookmarks, mnemonic
    /// ones first, as IntelliJ's list.
    pub(super) fn show_bookmarks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.model.read(cx).project_root().map(|r| r.to_path_buf());
        let mut list: Vec<crate::bookmarks::Bookmark> = crate::bookmarks::Bookmarks::get(cx)
            .list
            .iter()
            .filter(|b| Self::in_project(b, root.as_deref()))
            .cloned()
            .collect();
        list.sort_by(|a, b| (a.mnemonic.is_none(), a.mnemonic, &a.file, a.place()).cmp(&(b.mnemonic.is_none(), b.mnemonic, &b.file, b.place())));
        let items: Vec<crate::ui::find_view::FoundItem> = list
            .iter()
            .map(|b| {
                let target = self.bookmark_target(b, cx);
                let prefix = b.mnemonic.map(|m| format!("{m}  ")).unwrap_or_default();
                crate::ui::find_view::FoundItem {
                    title: match b.place() {
                        Some(line) => format!("{prefix}{}:{}", target.name, line + 1),
                        None => format!("{prefix}{}", target.name),
                    },
                    deprecated: false,
                    detail: if b.description.is_empty() { b.text.clone() } else { b.description.clone() },
                    icon: gpui_kit::component::Icon::new(crate::ui::as_icons::TW_BOOKMARKS),
                    target,
                }
            })
            .collect();
        // With none, IntelliJ still opens the popup, with its status text
        // (BookmarkBundle: status.text.no.bookmarks.added and the add hint).
        let shortcut = {
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            keymap
                .bindings_for_action(&crate::ui::file_editor::ToggleBookmark)
                .last()
                .map(|b| b.keystrokes().iter().map(|k| gpui_kit::component::kbd::Kbd::format(k.inner())).collect::<Vec<_>>().join(" "))
        };
        let empty = vec![
            "No bookmarks added.".into(),
            match shortcut {
                Some(shortcut) => format!("Add Bookmark ({shortcut}) to code lines,").into(),
                None => "Add Bookmark to code lines,".into(),
            },
            "symbols, files, and directories.".into(),
        ];
        crate::ui::navigate::pick_from_list_or_empty("Bookmarks", items, empty, self.picker_callback(cx), window, cx);
    }

    /// Go to Bookmark 0–9 (Ctrl+digit).
    pub(super) fn go_to_bookmark(&mut self, mnemonic: char, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.model.read(cx).project_root().map(|r| r.to_path_buf());
        let Some(bookmark) = crate::bookmarks::Bookmarks::get(cx).with_mnemonic(mnemonic).filter(|b| Self::in_project(b, root.as_deref())).cloned() else { return };
        let target = self.bookmark_target(&bookmark, cx);
        self.go_to_target(target, window, cx);
    }

    /// Recent Locations (Ctrl+Shift+E): the places visited and changed,
    /// the current one first.
    /// `changed_only` opens it on the edited places, as the Switcher's
    /// "Recently Edited Locations" row does.
    pub(super) fn recent_locations_popup(&mut self, changed_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.current_position(cx);
        self.recent_places.extend_visit(here);
        let places = self.recent_places.to_vec();
        if places.is_empty() {
            window.push_notification(Notification::info("No recent locations").title("Recent Locations"), cx);
            return;
        }
        // Open files' current text; the others read off the main thread.
        let mut texts: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
        for tab in &self.editors {
            let editor = tab.view.read(cx);
            if editor.revision().is_none() && places.iter().any(|p| p.path == editor.path()) {
                texts.insert(editor.path().to_owned(), Some(editor.text(cx)));
            }
        }
        let root = self.model.read(cx).project_root().map(|r| r.to_path_buf());
        let unread: Vec<String> = places.iter().map(|p| p.path.clone()).filter(|p| !texts.contains_key(p)).collect();
        let read = cx.background_spawn(async move {
            unread
                .into_iter()
                .map(|path| {
                    let file = std::path::Path::new(&path);
                    let file = if file.is_absolute() { Some(file.to_path_buf()) } else { root.as_ref().map(|r| r.join(file)) };
                    let text = file.and_then(|f| std::fs::read_to_string(f).ok());
                    (path, text)
                })
                .collect::<Vec<_>>()
        });
        let on_pick = self.picker_callback(cx);
        let workspace = cx.entity().downgrade();
        let on_remove: std::rc::Rc<dyn Fn(String, u32, &mut App)> = std::rc::Rc::new(move |path, line, cx| {
            workspace.update(cx, |this, _| this.recent_places.remove(&path, line)).ok();
        });
        cx.spawn_in(window, async move |_, cx| {
            texts.extend(read.await);
            cx.update(|window, cx| {
                let dark = cx.palette().dark;
                let mut highlighters = std::collections::HashMap::new();
                let locations: Vec<_> = places
                    .iter()
                    .filter_map(|p| {
                        let text = texts.get(&p.path)?.as_deref()?;
                        Some(crate::ui::recent_locations::Location::new(p.path.clone(), p.line, p.col, p.changed, text, dark, &mut highlighters))
                    })
                    .collect();
                if locations.is_empty() {
                    window.push_notification(Notification::info("No recent locations").title("Recent Locations"), cx);
                } else {
                    crate::ui::recent_locations::RecentLocations::open(locations, changed_only, on_pick, on_remove, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Navigate › Last Edit Location (Ctrl+Shift+Backspace): the latest
    /// place edited; pressed again from there, the one before, and so on.
    pub(super) fn last_edit_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.current_position(cx);
        let near = |p: &history::Place| here.as_ref().is_some_and(|(path, line, _)| *path == p.path && line.abs_diff(p.line) <= 2);
        let (places, mut next) = match self.edit_walk.take() {
            Some((places, i, at)) if Some(&at) == here.as_ref() => (places, i + 1),
            _ => {
                let places: Vec<history::Place> = self.recent_places.iter().filter(|p| p.changed).cloned().collect();
                // Already at the latest edit: the one before it.
                let skip = places.first().is_some_and(near) as usize;
                (places, skip)
            }
        };
        while places.get(next).is_some_and(|p| near(p) && next > 0) {
            next += 1;
        }
        let Some(place) = places.get(next).cloned() else {
            window.push_notification(Notification::info("No more edit locations").title("Last Edit Location"), cx);
            return;
        };
        self.nav.jumped_from(here);
        self.reopen_at(place.path.clone(), place.line, place.col, window, cx);
        let at = self.current_position(cx).unwrap_or((place.path.clone(), place.line, place.col));
        self.edit_walk = Some((places, next, at));
    }

    /// Next Edit Location, as IntelliJ's JumpToNextChange: back towards
    /// the latest edit after Last Edit Location went to older ones.
    pub(super) fn next_edit_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.current_position(cx);
        let walk = self.edit_walk.take();
        let Some((places, i, _)) = walk.clone().filter(|(_, i, at)| *i > 0 && Some(at) == here.as_ref()) else {
            self.edit_walk = walk;
            window.push_notification(Notification::info("No more edit locations").title("Next Edit Location"), cx);
            return;
        };
        let place = places[i - 1].clone();
        self.nav.jumped_from(here);
        self.reopen_at(place.path.clone(), place.line, place.col, window, cx);
        let at = self.current_position(cx).unwrap_or((place.path.clone(), place.line, place.col));
        self.edit_walk = Some((places, i - 1, at));
    }

    /// Recent Files (Ctrl+E), as IntelliJ's Switcher: the tool windows on
    /// the left, the recent files on the right with the current one first.
    pub(super) fn recent_files_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.editor().map(|e| e.read(cx).path().to_owned());
        let mut recent: Vec<String> = current.iter().cloned().collect();
        recent.extend(self.recent_files.iter().filter(|p| Some(*p) != current.as_ref()).cloned());
        // Open tabs the history lost, as IntelliJ adds them.
        for path in self.tab_paths(cx) {
            if !recent.contains(&path) {
                recent.push(path);
            }
        }
        let mut edited: Vec<String> = Vec::new();
        for place in self.recent_places.iter().filter(|p| p.changed) {
            if !edited.contains(&place.path) {
                edited.push(place.path.clone());
            }
        }
        let recent = self.switcher_files(recent, cx);
        let edited = self.switcher_files(edited, cx);
        let tools = ToolWindow::ALL
            .into_iter()
            .filter(|w| self.on_stripe(*w, cx))
            .map(|tool| {
                let (icon, title, shortcut) = self.tool_window_info(tool, cx);
                let digit = shortcut
                    .strip_prefix("Alt+")
                    .or_else(|| shortcut.strip_prefix('⌘'))
                    .or_else(|| shortcut.strip_prefix('⌥'))
                    .filter(|key| key.len() == 1)
                    .and_then(|key| key.chars().next())
                    .filter(char::is_ascii_digit);
                crate::ui::switcher::SwitcherTool { tool, title, icon, digit, shortcut }
            })
            .collect();
        let workspace = cx.entity().downgrade();
        let (open, close, activate, hide, locations) = (workspace.clone(), workspace.clone(), workspace.clone(), workspace.clone(), workspace);
        let actions = crate::ui::switcher::Actions {
            // Re-opening a recent file keeps its last caret: open without a position.
            open_file: Rc::new(move |path, window, cx| {
                open.update(cx, |this, cx| this.open_file(path, None, window, cx)).ok();
            }),
            close_file: Rc::new(move |path, _, cx| {
                close
                    .update(cx, |this, cx| {
                        this.recent_files.remove(&path);
                        let tabs: Vec<usize> = (0..this.editors.len()).filter(|&ix| this.editors[ix].view.read(cx).path() == path && this.editors[ix].view.read(cx).revision().is_none()).collect();
                        if !tabs.is_empty() {
                            this.close_tabs(tabs, cx);
                        }
                    })
                    .ok();
            }),
            activate_tool: Rc::new(move |tool, window, cx| {
                activate
                    .update(cx, |this, cx| {
                        this.tools.open(tool);
                        this.focus_tool(tool, window, cx);
                        this.schedule_session_save(cx);
                        cx.notify();
                    })
                    .ok();
            }),
            hide_tool: Rc::new(move |tool, _, cx| {
                hide
                    .update(cx, |this, cx| {
                        this.tools.hide(tool);
                        this.schedule_session_save(cx);
                        cx.notify();
                    })
                    .ok();
            }),
            recent_locations: Rc::new(move |changed_only, window, cx| {
                locations.update(cx, |this, cx| this.recent_locations_popup(changed_only, window, cx)).ok();
            }),
        };
        let shortcut = |action: &str| crate::ui::keymap::first_shortcut(action, cx).flatten().unwrap_or_default();
        let shortcuts = crate::ui::switcher::Shortcuts { recent_locations: shortcut("workspace::RecentLocations"), recent_files: shortcut("workspace::RecentFiles") };
        crate::ui::switcher::Switcher::open(recent, edited, tools, current, shortcuts, actions, window, cx);
    }

    /// The Switcher's file rows: name, status color, folder.
    fn switcher_files(&self, paths: Vec<String>, cx: &gpui_kit::App) -> Vec<crate::ui::switcher::SwitcherFile> {
        let palette = cx.palette().clone();
        let status: std::collections::HashMap<String, crate::git::status::StatusKind> =
            self.model.read(cx).project_status().entries.iter().map(|e| (e.path.clone(), e.kind)).collect();
        let root = self.model.read(cx).project_root().map(std::path::Path::to_path_buf);
        let unique = crate::ui::switcher::unique_dirs(&paths);
        paths
            .into_iter()
            .zip(unique)
            .map(|(path, path_text)| {
                let name = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_owned();
                // A library file shows its library and folder, not a cache path.
                let target = crate::index::nav::Target { path: path.clone(), line: 0, col: 0, name: String::new(), label: String::new(), container: None };
                let label = self.location_label(&target, cx);
                let label = label.rsplit_once(':').map_or(label.as_str(), |(l, _)| l);
                let location = if label.contains(" › ") {
                    label.rsplit_once(['/', '\\']).map_or(label, |(d, _)| d).to_owned()
                } else {
                    let file = std::path::Path::new(&path);
                    let file = if file.is_absolute() { file.to_path_buf() } else { root.as_ref().map_or(file.to_path_buf(), |r| r.join(file)) };
                    crate::ui::switcher::home_relative(&file.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())
                };
                let color = status.get(&path).map(|k| crate::ui::common::status_color(*k, &palette));
                crate::ui::switcher::SwitcherFile { path, name, path_text, location, color }
            })
            .collect()
    }

    /// File Structure (Ctrl+F12): the current file's declarations.
    pub(super) fn file_structure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let path = editor.read(cx).path().to_owned();
        let members = self.code_index.read(cx).structure_members(&path);
        let parents: Vec<Option<usize>> = members.iter().map(|m| m.parent).collect();
        let locals: Vec<bool> = members.iter().map(|m| m.local).collect();
        let symbols: Vec<_> = members.into_iter().map(|m| m.m).collect();
        let mut texts = self.code_index.read(cx).member_texts(&path);
        // IntelliJ writes a member with its types (`onCreate(Bundle?): Unit`)
        // and no kind; where the language has no types here, the kind
        // follows the name.
        let typed = !texts.is_empty();
        let mut indents = Vec::new();
        // For the gear's sorters: each declaration's container and visibility.
        let text = editor.read(cx).text(cx);
        let lines: Vec<&str> = text.lines().collect();
        let kotlin = path.ends_with(".kt") || path.ends_with(".kts");
        let jvm = kotlin || path.ends_with(".java");
        let mut nodes = Vec::new();
        for (i, m) in symbols.iter().enumerate() {
            let t = &m.target;
            let parent = parents[i];
            let line = lines.get(t.line as usize).copied().unwrap_or_default();
            let implicit = m.kind == crate::index::symbols::SymbolKind::EnumMember || parent.is_some_and(|p| symbols[p].kind == crate::index::symbols::SymbolKind::Interface);
            let access = crate::domain::structure_order::member_access(kotlin, line, &t.name, implicit);
            let visibility = (jvm && !locals[i]).then(|| crate::domain::structure_order::visibility(kotlin, access));
            nodes.push(crate::domain::structure_order::Node { parent, name: t.name.clone(), access, inherited: false, visibility });
            indents.push(parent.map_or(0, |p| indents[p] + 1));
        }
        let class_lines: Vec<(u32, bool)> = symbols.iter().map(|m| (m.target.line, m.kind.is_type())).collect();
        let mut items: Vec<crate::ui::find_view::FoundItem> = symbols
            .into_iter()
            .map(|m| {
                let text = texts.remove(&(m.target.line, m.target.name.clone()));
                crate::ui::find_view::FoundItem {
                    detail: if typed { String::new() } else { m.target.label.split(" · ").next().unwrap_or_default().to_owned() },
                    title: text.unwrap_or_else(|| m.target.name.clone()),
                    deprecated: m.deprecated,
                    icon: crate::ui::navigate::match_icon(&m),
                    target: m.target,
                }
            })
            .collect();
        // Inherited members, which the popup's checkbox shows: under their
        // type, greyed, with "→Supertype" after them.
        for member in self.code_index.read(cx).inherited_members(&path) {
            let Some(parent) = class_lines.iter().position(|&(line, ty)| ty && line == member.class_line) else { continue };
            let visibility = Some(crate::domain::structure_order::visibility(member.m.target.path.ends_with(".kt"), member.access));
            nodes.push(crate::domain::structure_order::Node { parent: Some(parent), name: member.m.target.name.clone(), access: member.access, inherited: true, visibility });
            indents.push(indents[parent] + 1);
            items.push(crate::ui::find_view::FoundItem {
                detail: format!("→{}", member.from),
                title: member.text,
                deprecated: member.m.deprecated,
                icon: crate::ui::navigate::match_icon(&member.m),
                target: member.m.target,
            });
        }
        let on_pick = self.picker_callback(cx);
        // IntelliJ titles the popup with the file's name (ViewStructureAction).
        let title = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "File Structure".into());
        crate::ui::navigate::pick_structure(title, items, indents, nodes, on_pick, window, cx);
    }

    /// Go to Line:Column (Ctrl+G).
    pub(super) fn goto_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor() else { return };
        let editor = editor.clone();
        let (line, col) = editor.read(cx).cursor(cx);
        let lines = editor.read(cx).line_count(cx);
        let input = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx).default_value(format!("{}:{}", line + 1, col + 1)));
        let workspace = cx.entity().downgrade();
        let go = {
            let (input, editor, workspace) = (input.clone(), editor.clone(), workspace.clone());
            move |window: &mut Window, cx: &mut gpui_kit::App| {
                let text = input.read(cx).value().to_string();
                let mut parts = text.split([':', ',']).map(|p| p.trim().parse::<u32>().ok());
                let Some(Some(line)) = parts.next() else { return };
                let col = parts.next().flatten().unwrap_or(1);
                let target_line = line.saturating_sub(1);
                let (path, here) = { let e = editor.read(cx); (e.path().to_owned(), e.cursor(cx)) };
                workspace
                    .update(cx, |this, cx| {
                        this.remember_place(Some((path.clone(), here.0, here.1)));
                        editor.update(cx, |e, cx| e.navigate_to(target_line, col.saturating_sub(1), window, cx));
                    })
                    .ok();
            }
        };
        let go = Rc::new(go);
        let sub_go = go.clone();
        let subscription = cx.subscribe_in(&input, window, move |_, _, event: &gpui_kit::component::input::InputEvent, window, cx| {
            if let gpui_kit::component::input::InputEvent::PressEnter { .. } = event {
                sub_go(window, cx);
                window.close_dialog(cx);
            }
        });
        let input2 = input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let _ = &subscription;
            let go = go.clone();
            dialog
                .title("Go to Line:Column")
                .w(px(360.))
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_sm().child(format!("[Line] [:column]   (1–{lines})")))
                        .child(gpui_kit::component::input::Input::new(&input2)),
                )
                .footer(dialogs::footer("OK"))
                .on_ok(move |_, window, cx| {
                    go(window, cx);
                    true
                })
        });
        // IntelliJ selects the prefilled position, so typing replaces it.
        let select = input.clone();
        window.defer(cx, move |window, cx| {
            select.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            })
        });
    }
}

/// The root project's name as Gradle (and Android Studio) has it:
/// settings.gradle's `rootProject.name`, else the folder's, spaces as `_`.
pub(super) fn gradle_project_name(root: &std::path::Path) -> String {
    let declared = ["settings.gradle.kts", "settings.gradle"].iter().find_map(|f| {
        let text = std::fs::read_to_string(root.join(f)).ok()?;
        let line = text.lines().find(|l| l.trim_start().starts_with("rootProject.name"))?;
        let value = line.split_once('=')?.1.trim();
        Some(value.trim_matches(|c| c == '"' || c == '\'' || c == ';').to_owned())
    });
    let name = declared.unwrap_or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    name.replace(' ', "_")
}

/// "My_TV.app.main": the project, the Gradle module holding `path`, and its
/// source set, as Android Studio names modules.
fn module_label(root: &std::path::Path, project: &str, path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let mut module: Vec<&str> = Vec::new();
    let mut rest = &parts[..parts.len().saturating_sub(1)];
    // The innermost folder with a build script.
    for n in (1..parts.len()).rev() {
        let dir = root.join(parts[..n].join("/"));
        if dir.join("build.gradle.kts").is_file() || dir.join("build.gradle").is_file() {
            module = parts[..n].to_vec();
            rest = &parts[n..parts.len() - 1];
            break;
        }
    }
    let mut out = vec![project.to_owned()];
    out.extend(module.iter().map(|m| m.to_string()));
    if let Some(i) = rest.iter().position(|p| *p == "src") {
        if let Some(set) = rest.get(i + 1) {
            out.push(set.to_string());
        }
    }
    out.join(".")
}
