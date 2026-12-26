//! The editor session kept across restarts, as IntelliJ reopens a project:
//! its tabs with their carets, the active one, and Recent Locations. Saved
//! a moment after tabs or text change, and when the app quits or the
//! window closes; restored when the project opens.

use super::*;
use super::tabs;
use crate::domain::editor_session::{EditorSession, SessionTab, SplitSession};

impl Workspace {
    fn session(&self, cx: &gpui_kit::App) -> EditorSession {
        // A tab group's working-tree tabs and the one in front.
        let group = |editors: &[tabs::EditorTab], front: tabs::Front| {
            let tabs = editors
                .iter()
                .map(|t| {
                    let e = t.view.read(cx);
                    let (line, col) = e.cursor(cx);
                    SessionTab { path: e.path().to_owned(), line, col, pinned: t.pinned, revision: e.revision().map(str::to_owned) }
                })
                .collect::<Vec<_>>();
            let active = match front {
                tabs::Front::Editor(ix) => editors.get(ix).map(|t| t.view.read(cx)).map(|e| (e.path().to_owned(), e.revision().map(str::to_owned))),
                _ => None,
            };
            (tabs, active)
        };
        let focused = group(&self.editors, self.front);
        let other = self.split.as_ref().map(|s| (group(&s.editors, s.front), s.vertical));
        // Group 0 (left / top) first, whichever has the focus.
        let ((tabs, active), split) = match other {
            Some((other, vertical)) if !other.0.is_empty() && !focused.0.is_empty() => {
                let (first, second) = if self.active_group == 0 { (focused, other) } else { (other, focused) };
                let (active, active_revision) = second.1.unzip();
                (first, Some(SplitSession { tabs: second.0, active, active_revision: active_revision.flatten(), vertical, focused: self.active_group == 1 }))
            }
            Some((other, _)) if focused.0.is_empty() => (other, None),
            _ => (focused, None),
        };
        let (active, active_revision) = active.unzip();
        EditorSession { tabs, active, active_revision: active_revision.flatten(), places: self.recent_places.to_vec(), logcat: Some(self.logcat_view.read(cx).layout(cx)), split, tool_windows: Some(self.tools.open_keys()) }
    }

    /// Saves the session of the project whose session is showing.
    pub(super) fn save_session(&mut self, cx: &mut Context<Self>) {
        self.session_save = None;
        let root = self.model.read(cx).project_root().map(|r| r.to_path_buf());
        // Not before it was restored: that would save it empty.
        let (Some(root), Some(shown)) = (root, self.session_root.as_ref()) else { return };
        if root != *shown {
            return;
        }
        self.sessions.save(&root, &self.session(cx));
    }

    /// Saves the session in a moment (once for a burst of changes).
    pub(super) fn schedule_session_save(&mut self, cx: &mut Context<Self>) {
        if self.session_save.is_some() || self.session_root.is_none() {
            return;
        }
        self.session_save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
            this.update(cx, |this, cx| this.save_session(cx)).ok();
        }));
    }

    /// Closes the editor tabs and forgets the session's state (its places,
    /// the edit walk, the closed tabs), before another session or none.
    fn close_session(&mut self, cx: &mut Context<Self>) {
        let all: Vec<usize> = (0..self.editors.len()).collect();
        self.nav_hold = true;
        self.close_tabs(all, cx);
        self.nav_hold = false;
        self.nav = history::NavHistory::default();
        self.closed_tabs.clear();
        self.edit_walk = None;
        self.session_save = None;
        self.recent_places = history::RecentPlaces::default();
    }

    /// File › Close Project: its session saved and its tabs closed, then
    /// the Welcome screen.
    pub(super) fn close_project(&mut self, cx: &mut Context<Self>) {
        if self.model.read(cx).repository().is_none() {
            return;
        }
        self.save_session(cx);
        self.close_session(cx);
        self.session_root = None;
        self.model.update(cx, |model, cx| model.close_project(cx));
        cx.notify();
    }

    /// Reopens a session's tab (a working-tree file, or a file at a
    /// revision) at its caret, pinned as it was.
    fn reopen_tab(&mut self, tab: &SessionTab, window: &mut Window, cx: &mut Context<Self>) {
        match &tab.revision {
            None => self.reopen_at(tab.path.clone(), tab.line, tab.col, window, cx),
            Some(revision) => {
                self.open_file(tab.path.clone(), Some(revision.clone()), window, cx);
                let shown = self.editor().cloned().filter(|e| e.read(cx).path() == tab.path && e.read(cx).revision() == Some(revision.as_str()));
                if let Some(editor) = shown {
                    editor.update(cx, |editor, cx| editor.go_to(tab.line, tab.col, window, cx));
                }
            }
        }
        if tab.pinned {
            if let Some(open) = self.editors.iter_mut().find(|t| t.view.read(cx).path() == tab.path && t.view.read(cx).revision() == tab.revision.as_deref()) {
                open.pinned = true;
            }
        }
    }

    /// Reopens a project's tabs and carets and its Recent Locations, once
    /// per opening.
    pub(super) fn restore_session(&mut self, root: std::path::PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.session_root.as_ref() == Some(&root) {
            return;
        }
        // Another project in this window: its tabs give way to this one's,
        // as IntelliJ's project replaces the one before.
        if let Some(old) = self.session_root.clone() {
            self.sessions.save(&old, &self.session(cx));
            self.close_session(cx);
        }
        let session = self.sessions.load(&root);
        self.session_root = Some(root.clone());
        let places = history::RecentPlaces::restore(session.places.clone());
        // Reopening tabs isn't navigation.
        self.nav_hold = true;
        if self.editors.is_empty() {
            let (tabs, active) = session.reopenable(|path| root.join(path).is_file());
            for tab in &tabs {
                self.reopen_tab(tab, window, cx);
            }
            if let Some(active) = active {
                self.reopen_tab(&active, window, cx);
            }
            // The second tab group, as it was split.
            if let Some(split) = session.split.as_ref().filter(|_| !self.editors.is_empty()) {
                let (tabs, active) = split.reopenable(|path| root.join(path).is_file());
                if !tabs.is_empty() {
                    self.split = Some(tabs::SplitGroup { editors: Vec::new(), front: tabs::Front::Diff, vertical: split.vertical });
                    self.swap_split();
                    for tab in tabs.iter().chain(&active) {
                        self.reopen_tab(tab, window, cx);
                    }
                    if !split.focused {
                        self.focus_group(0, cx);
                    }
                }
            }
        }
        if let Some(layout) = session.logcat.clone() {
            self.logcat_view.update(cx, |logcat, cx| logcat.restore(layout, window, cx));
        }
        if let Some(keys) = &session.tool_windows {
            self.tools.restore_open(keys);
            if self.tools.is_open(ToolWindow::PullRequests) {
                self.prs.update(cx, |prs, cx| prs.refresh(cx));
            }
        }
        self.nav_hold = false;
        // Reopening isn't a visit: the places stay as they were.
        self.recent_places = places;
        cx.notify();
    }
}
