//! Other programs' writes show up while the window is in use too, as
//! IntelliJ's file watcher brings them in: every second the open files and
//! the folders open in the Project view are looked at (times and sizes
//! only), and a change reloads the project. "Sync external changes when
//! switching to the IDE window" turns it off, as it does IntelliJ's.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{App, Context, Window};

use super::Workspace;
use crate::infra::disk_state::{self, Watched};

const TICK: Duration = Duration::from_secs(1);

pub(super) fn start(window: &mut Window, cx: &mut Context<Workspace>) {
    cx.spawn_in(window, async move |this, cx| {
        let mut watched = Watched::default();
        loop {
            cx.background_executor().timer(TICK).await;
            let Ok(paths) = this.update(cx, |this, cx| this.watched_paths(cx)) else { return };
            // Nothing to watch just now: what was seen stays known.
            if paths.is_empty() {
                continue;
            }
            let looked = cx
                .background_executor()
                .spawn(async move { paths.into_iter().map(|p| (p.clone(), disk_state::stamp(&p))).collect::<Vec<_>>() })
                .await;
            let changed = watched.changes(looked);
            if !changed.is_empty() && this.update(cx, |this, cx| this.disk_changed(changed, cx)).is_err() {
                return;
            }
        }
    })
    .detach();
}

impl Workspace {
    fn watched_paths(&self, cx: &App) -> Vec<PathBuf> {
        let model = self.model.read(cx);
        if !crate::settings::Settings::get(cx).sync_on_activation || model.is_loading() {
            return Vec::new();
        }
        let editors = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter()));
        let mut paths: HashSet<PathBuf> = editors.filter_map(|t| t.view.read(cx).watched_file()).collect();
        if let Some(root) = model.project_root() {
            paths.extend(self.project.read(cx).open_folders().map(|f| root.join(f)));
        }
        paths.into_iter().collect()
    }

    /// `changed` paths, each with whether it was looked at before.
    fn disk_changed(&mut self, changed: Vec<(PathBuf, bool)>, cx: &mut Context<Self>) {
        let editors = self.editors.iter().chain(self.split.iter().flat_map(|s| s.editors.iter()));
        let views: Vec<_> = editors.map(|t| t.view.clone()).collect();
        let outside = changed.into_iter().any(|(path, before)| {
            let mut open = views.iter().filter(|v| v.read(cx).watched_file().as_ref() == Some(&path)).peekable();
            if open.peek().is_none() {
                // A folder: something came or went in it.
                return before;
            }
            // The editor's own save changed the file's time as well.
            let disk = std::fs::read(&path).ok();
            open.any(|v| disk.as_ref().is_none_or(|d| !v.read(cx).knows(d)))
        });
        if outside {
            self.model.update(cx, |m, cx| m.reload(cx));
        }
    }
}
