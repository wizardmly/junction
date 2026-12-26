//! Sync external changes: "Periodically when the IDE is inactive", as
//! IntelliJ's `IdleBackgroundRefreshController`: after 15 seconds without
//! a key or a mouse move, and every 15 seconds from then on, what other
//! programs changed shows up, the window active or not.
//!
//! IntelliJ knows from its file watcher whether anything changed; here the
//! files' times and sizes say so ([`disk_state`]), and only a change
//! reads the repository again.

use std::time::{Duration, Instant};

use gpui_kit::{Context, Pixels, Point, Window};

use super::Workspace;
use crate::infra::disk_state;

/// How often to look whether the user did something.
const TICK: Duration = Duration::from_secs(5);
/// `vfs.background.refresh.interval`.
const INTERVAL: Duration = Duration::from_secs(15);
/// Looking at a huge project's files takes at most this part of the time.
const SHARE: u32 = 100;

pub(super) struct BackgroundSync {
    /// The last key press, or mouse move seen.
    active: Instant,
    mouse: Point<Pixels>,
    /// No look before.
    next: Instant,
    looking: bool,
    /// The project's state when last looked at.
    state: Option<(std::path::PathBuf, u64)>,
}

impl BackgroundSync {
    pub(super) fn start(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        cx.observe_keystrokes(|this, _, _, _| this.background_sync.active = Instant::now()).detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update_in(cx, |this, window, cx| this.sync_when_idle(window, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        let now = Instant::now();
        Self { active: now, mouse: window.mouse_position(), next: now, looking: false, state: None }
    }
}

impl Workspace {
    fn sync_when_idle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let sync = &mut self.background_sync;
        let mouse = window.mouse_position();
        if mouse != sync.mouse {
            sync.mouse = mouse;
            sync.active = now;
        }
        if now < sync.active + INTERVAL || now < sync.next || sync.looking || !crate::settings::Settings::get(cx).sync_in_background {
            return;
        }
        let model = self.model.read(cx);
        let Some(root) = model.project_root().map(|p| p.to_path_buf()).filter(|_| !model.is_loading()) else { return };
        let mut git_dirs: Vec<_> = model.repository().map(|r| r.git_dir().to_path_buf()).into_iter().collect();
        for dir in model.roots().iter().filter_map(|r| model.repository_at(&r.path)).map(|r| r.git_dir().to_path_buf()) {
            if !git_dirs.contains(&dir) {
                git_dirs.push(dir);
            }
        }
        let index = self.code_index.read(cx).index.clone();
        self.background_sync.looking = true;
        cx.spawn(async move |this, cx| {
            let look = cx.background_executor().spawn(async move {
                let files = index.read().map(|i| i.all_files.clone()).unwrap_or_default();
                let began = Instant::now();
                let state = (!files.is_empty()).then(|| disk_state::fingerprint(&root, &files, &git_dirs));
                (root, state, began.elapsed())
            });
            let (root, state, took) = look.await;
            this.update(cx, |this, cx| {
                this.background_sync.looking = false;
                this.background_sync.next = Instant::now() + INTERVAL.max(took * SHARE);
                let Some(state) = state else { return };
                let now = Some((root, state));
                // The first look of a project too: what changed since it was
                // read can't be told then.
                if this.background_sync.state != now {
                    let loading = this.model.read(cx).is_loading();
                    // Being read for something else, maybe before the change: next time.
                    this.background_sync.state = now.filter(|_| !loading);
                    if !loading {
                        this.model.update(cx, |m, cx| m.reload(cx));
                    }
                }
            })
            .ok();
        })
        .detach();
    }
}
