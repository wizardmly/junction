//! The Changes tool window: "Changes Between X and local" for Compare with
//! Local, Show Diff with Working Tree, Compare Versions and branch compares.
//! Each comparison is a tab; its files are a directory tree under the
//! repository root, and selecting a file shows its diff in the editor area.

use std::collections::HashMap;
use crate::ui::as_icons as icons;

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, h_flex,
    button::{Button, ButtonVariants as _},
    list::ListItem,
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem},
    tree::{TreeItem, TreeState, tree},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::git::FileChangeKind;
use crate::model::RepoModel;
use crate::theme::ActivePalette as _;
use crate::ui::common::{self, DIR_PREFIX, FILE_PREFIX, row_height, tool_button};
use crate::ui::diff_view::DiffSource;
use crate::ui::file_menus::entry;

const ROOT_ID: &str = "r:";

pub enum ChangesEvent {
    /// The selection changed: preview its diff, the keyboard stays in the tree.
    OpenDiff(DiffSource),
    /// Show Diff, Enter or a double click: the diff with the keyboard in it.
    ShowDiff(DiffSource),
    OpenDiffInNewTab(DiffSource),
    /// The last tab was closed: the tool window goes away.
    Closed,
    Hide,
}

gpui_kit::actions!(changes_view, [ShowDiff, ShowDiffOnEnter]);

/// The file trees whose Show Diff (Ctrl+D, Enter) focuses the diff:
/// Changes, Shelf and Stash, as IntelliJ's `ChangesTree`.
pub const TREE_CONTEXT: &str = "ChangesTree";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("secondary-d", ShowDiff, Some(TREE_CONTEXT)),
        gpui_kit::KeyBinding::new("enter", ShowDiffOnEnter, Some(TREE_CONTEXT)),
    ]);
}

/// One comparison: `old` against `new`, or against the working tree.
struct Comparison {
    old: String,
    new: Option<String>,
    files: Vec<crate::git::log::FileChange>,
    error: Option<String>,
    /// The repository compared (multi-root: the one active when it opened).
    root: Option<std::path::PathBuf>,
    /// Multi-root: each listed (project) path's repository and own path.
    owners: HashMap<String, (std::path::PathBuf, String)>,
}

impl Comparison {
    /// The tab label when several comparisons are open.
    fn short_title(&self) -> String {
        self.title().trim_start_matches("Changes Between ").to_owned()
    }

    fn title(&self) -> String {
        let short = |r: &str| if r.len() == 40 { r[..8].to_owned() } else { r.to_owned() };
        match &self.new {
            None => format!("Changes Between {} and local", short(&self.old)),
            Some(new) => format!("Changes Between {} and {}", short(&self.old), short(new)),
        }
    }
}

pub struct ChangesView {
    model: Entity<RepoModel>,
    tabs: Vec<Comparison>,
    active: usize,
    tree: Entity<TreeState>,
    /// Kind and old path of each file of the active tab.
    kinds: HashMap<String, (FileChangeKind, Option<String>)>,
    counts: HashMap<SharedString, usize>,
    group_by_directory: bool,
    last_selection: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ChangesEvent> for ChangesView {}

impl ChangesView {
    pub fn new(model: Entity<RepoModel>, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let subscriptions = vec![
            // Local comparisons follow the working tree: deleted, reverted or edited files.
            cx.subscribe(&model, |this, _, event: &crate::model::RepoEvent, cx| {
                if matches!(event, crate::model::RepoEvent::Reloaded) && this.tabs.get(this.active).is_some_and(|t| t.new.is_none()) {
                    this.load(false, cx);
                }
            }),
            cx.observe(&tree, |this, tree, cx| {
            let selected = tree.read(cx).selected_item().map(|item| item.id.clone());
            if selected != this.last_selection {
                this.last_selection = selected.clone();
                // Selecting a file previews its diff, as IntelliJ does.
                if let Some(source) = selected.as_ref().and_then(|id| this.diff_source(id)) {
                    this.focus_root_of(selected.as_ref().and_then(|id| id.strip_prefix(FILE_PREFIX)), cx);
                    cx.emit(ChangesEvent::OpenDiff(source));
                }
            }
        }),
        ];
        Self {
            model,
            tabs: Vec::new(),
            active: 0,
            tree,
            kinds: HashMap::new(),
            counts: HashMap::new(),
            group_by_directory: true,
            last_selection: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Opens a comparison in a new tab, or selects the tab already showing it.
    pub fn compare(&mut self, old: String, new: Option<String>, cx: &mut Context<Self>) {
        match self.tabs.iter().position(|t| t.old == old && t.new == new) {
            Some(ix) => {
                self.active = ix;
                self.reload(cx);
            }
            None => {
                let root = self.model.read(cx).repository().map(|r| r.root().to_path_buf());
                self.tabs.push(Comparison { old, new, files: Vec::new(), error: None, root, owners: HashMap::new() });
                self.active = self.tabs.len() - 1;
                self.reload(cx);
            }
        }
    }

    /// Re-reads the active comparison's files (Refresh).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.load(true, cx);
    }

    /// Re-reads the files; with `force` off the tree (and its selection)
    /// is kept when nothing changed.
    fn load(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some(repository) = self.repository(cx) else { return };
        // Multi-root: every repository that has the compared revisions, its
        // files under its folder, as IntelliJ lists all roots.
        let states: Vec<(std::path::PathBuf, String, crate::git::Repository)> =
            self.model.read(cx).root_states().iter().map(|s| (s.path.clone(), s.prefix.clone(), s.repository.clone())).collect();
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let mut owners = HashMap::new();
        let (files, error) = if states.len() > 1 {
            let has = |repo: &crate::git::Repository, rev: &str| repo.run(["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")]).is_ok();
            let mut files = Vec::new();
            let mut error = None;
            let mut any = false;
            for (root, prefix, repo) in &states {
                if !has(repo, &tab.old) || tab.new.as_deref().is_some_and(|n| !has(repo, n)) {
                    continue;
                }
                any = true;
                let join = |p: &str| if prefix.is_empty() { p.to_owned() } else { format!("{prefix}/{p}") };
                match crate::git::diff::changed_files(repo, &tab.old, tab.new.as_deref()) {
                    Ok(changes) => {
                        for change in changes {
                            let path = join(&change.path);
                            owners.insert(path.clone(), (root.clone(), change.path.clone()));
                            files.push(crate::git::log::FileChange { old_path: change.old_path.as_deref().map(join), path, ..change });
                        }
                    }
                    Err(e) => error = Some(e.to_string()),
                }
            }
            if !any {
                error = crate::git::diff::changed_files(&repository, &tab.old, tab.new.as_deref()).err().map(|e| e.to_string());
            }
            files.sort_by(|a, b| a.path.cmp(&b.path));
            (files, error)
        } else {
            match crate::git::diff::changed_files(&repository, &tab.old, tab.new.as_deref()) {
                Ok(files) => (files, None),
                Err(error) => (Vec::new(), Some(error.to_string())),
            }
        };
        if !force && files == tab.files && error == tab.error {
            return;
        }
        tab.files = files;
        tab.error = error;
        tab.owners = owners;
        self.rebuild(None, cx);
    }

    fn rebuild(&mut self, expanded: Option<bool>, cx: &mut Context<Self>) {
        self.kinds.clear();
        self.counts.clear();
        let Some(tab) = self.tabs.get(self.active) else {
            self.tree.update(cx, |tree, cx| tree.set_items(Vec::new(), cx));
            cx.notify();
            return;
        };
        for file in &tab.files {
            self.kinds.insert(file.path.clone(), (file.kind, file.old_path.clone()));
        }
        let paths = tab.files.iter().map(|f| f.path.clone());
        let children = if self.group_by_directory { common::file_tree(paths, "") } else { common::flat_file_list(paths, "") };
        let aggregated = !tab.owners.is_empty();
        let root_name = if aggregated { self.model.read(cx).project_root() } else { None }
            .map(|p| p.to_path_buf())
            .or_else(|| self.repository(cx).map(|r| r.root().to_path_buf()))
            .as_ref()
            .and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let mut root = TreeItem::new(ROOT_ID, root_name).expanded(true).children(children);
        if let Some(expand) = expanded {
            root = set_expanded(root, expand);
            // The root stays open so Collapse All still shows it.
            root = root.expanded(true);
        }
        let items = if tab.files.is_empty() { Vec::new() } else { vec![root] };
        common::count_files(&items, &mut self.counts);
        self.last_selection = None;
        self.tree.update(cx, |tree, cx| {
            tree.set_items(items, cx);
            tree.set_selected_index(None, cx);
        });
        cx.notify();
    }

    /// The active tab's repository.
    fn repository(&self, cx: &App) -> Option<crate::git::Repository> {
        let model = self.model.read(cx);
        let root = self.tabs.get(self.active).and_then(|t| t.root.clone());
        match root {
            Some(root) if !model.root_states().is_empty() => model.root_states().iter().find(|s| s.path == root).map(|s| s.repository.clone()),
            _ => model.repository().cloned(),
        }
    }

    /// Makes the repository holding `path` the active root, so diffs and
    /// patches act in it: the repository of `path` (a project path of a multi-root
    /// comparison), else the tab's own.
    fn focus_root_of(&self, path: Option<&str>, cx: &mut App) {
        let tab = self.tabs.get(self.active);
        let owner = path.and_then(|p| tab?.owners.get(p)).map(|(root, _)| root.clone());
        if let Some(root) = owner.or_else(|| tab.and_then(|t| t.root.clone())) {
            self.model.update(cx, |m, cx| m.focus_root_at(&root, cx));
        }
    }

    /// Show Diff (Ctrl+D, the menu, Enter, a double click): the selected
    /// file's diff, with the keyboard in it, as IntelliJ's
    /// `TreeHandlerEditorDiffPreview` does.
    fn show_diff(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.last_selection.clone() else { return };
        if let Some(source) = self.diff_source(&id) {
            self.focus_root_of(id.strip_prefix(FILE_PREFIX), cx);
            cx.emit(ChangesEvent::ShowDiff(source));
        }
    }

    /// Escape in the diff preview closes it and comes back here.
    pub fn focus_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tree.update(cx, |tree, cx| tree.focus(window, cx));
    }

    fn diff_source(&self, id: &str) -> Option<DiffSource> {
        let path = id.strip_prefix(FILE_PREFIX)?;
        let tab = self.tabs.get(self.active)?;
        let old_path = self.kinds.get(path).and_then(|(_, old)| old.clone());
        // Another root's file: its own paths (that root is focused first).
        let (path, old_path) = match tab.owners.get(path) {
            Some((_, own)) => {
                let prefix = &path[..path.len() - own.len()];
                let old_own = old_path.map(|o| o.strip_prefix(prefix).map(str::to_owned).unwrap_or(o));
                (own.clone(), old_own)
            }
            None => (path.to_owned(), old_path),
        };
        Some(DiffSource::Between { old: tab.old.clone(), new: tab.new.clone(), path, old_path })
    }

    /// Files under the selected node: one file, a directory's, or all.
    fn selected_files(&self, cx: &App) -> Vec<String> {
        let Some(id) = self.tree.read(cx).selected_item().map(|item| item.id.to_string()) else { return Vec::new() };
        self.files_of(&id)
    }

    fn files_of(&self, id: &str) -> Vec<String> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        if let Some(path) = id.strip_prefix(FILE_PREFIX) {
            return vec![path.to_owned()];
        }
        let prefix = id.strip_prefix(DIR_PREFIX).map(|d| format!("{d}/"));
        tab.files.iter().map(|f| f.path.clone()).filter(|p| prefix.as_ref().is_none_or(|d| p.starts_with(d.as_str()))).collect()
    }

    fn select_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.active = ix;
        self.reload(cx);
    }

    fn close_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        self.tabs.remove(ix);
        if self.tabs.is_empty() {
            self.active = 0;
            self.rebuild(None, cx);
            cx.emit(ChangesEvent::Closed);
            return;
        }
        if self.active >= ix && self.active > 0 {
            self.active -= 1;
        }
        self.reload(cx);
    }

    fn close_all(&mut self, cx: &mut Context<Self>) {
        self.tabs.clear();
        self.active = 0;
        self.rebuild(None, cx);
        cx.emit(ChangesEvent::Closed);
    }

    /// Swap Sides: compares the two revisions the other way round.
    fn swap_sides(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let Some(new) = tab.new.take() else { return };
        tab.new = Some(std::mem::replace(&mut tab.old, new));
        self.reload(cx);
    }

    /// Get: replaces the selected local files with their version in the
    /// compared revision; files the revision lacks are deleted.
    fn get_from_revision(&mut self, cx: &mut Context<Self>) {
        let files = self.selected_files(cx);
        self.get_files(files, cx);
    }

    fn get_files(&mut self, files: Vec<String>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        if tab.new.is_some() {
            return;
        }
        if files.is_empty() {
            return;
        }
        let revision = tab.old.clone();
        // Grouped by repository (multi-root), each with its own paths.
        let mut groups: Vec<(Option<std::path::PathBuf>, Vec<String>, Vec<String>)> = Vec::new();
        for path in files {
            let added = matches!(self.kinds.get(&path), Some((FileChangeKind::Added | FileChangeKind::Copied, _)));
            let (root, own) = match tab.owners.get(&path) {
                Some((root, own)) => (Some(root.clone()), own.clone()),
                None => (tab.root.clone(), path),
            };
            let ix = match groups.iter().position(|g| g.0 == root) {
                Some(ix) => ix,
                None => {
                    groups.push((root, Vec::new(), Vec::new()));
                    groups.len() - 1
                }
            };
            if added { groups[ix].2.push(own) } else { groups[ix].1.push(own) }
        }
        let entity = cx.entity();
        for (root, restore, remove) in groups {
            let repository = {
                let model = self.model.read(cx);
                root.as_ref().and_then(|r| model.root_states().iter().find(|s| s.path == *r).map(|s| s.repository.clone())).or_else(|| model.repository().cloned())
            };
            let Some(repository) = repository else { continue };
            let revision = revision.clone();
            self.model.update(cx, |model, cx| {
            model.run_operation_in(
                repository,
                "Get from Revision",
                move |repo| {
                    if !restore.is_empty() {
                        let mut args = vec!["checkout".to_owned(), revision.clone(), "--".to_owned()];
                        args.extend(restore.iter().cloned());
                        repo.run(args.iter().map(String::as_str))?;
                    }
                    for path in &remove {
                        let _ = repo.run(["rm", "-q", "-f", "--ignore-unmatch", "--", path.as_str()]);
                        let _ = std::fs::remove_file(repo.root().join(path));
                    }
                    let n = restore.len() + remove.len();
                    Ok(format!("{n} {} restored from {}", if n == 1 { "file" } else { "files" }, &revision[..revision.len().min(8)]))
                },
                cx,
            )
            });
        }
        // The operation runs in the background; refresh once it has had time.
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
            entity.update(cx, |this, cx| this.reload(cx));
        })
        .detach();
    }

    /// The menu of a file or folder node: Show Diff, Show Diff in a New Tab, Create Patch…, Get.
    fn node_menu(menu: PopupMenu, entity: &Entity<Self>, id: &str, cx: &App) -> PopupMenu {
        let this = entity.read(cx);
        let Some(tab) = this.tabs.get(this.active) else { return menu };
        let files = this.files_of(id);
        let source = files.first().and_then(|f| this.diff_source(&format!("{FILE_PREFIX}{f}")));
        let local = tab.new.is_none();
        // A patch is of one repository: the first file's, with its own paths.
        let first_root = files.first().and_then(|f| tab.owners.get(f)).map(|(root, _)| root.clone());
        let patch_paths: Vec<String> = files
            .iter()
            .filter_map(|f| match tab.owners.get(f) {
                Some((root, own)) => (Some(root) == first_root.as_ref()).then(|| own.clone()),
                None => Some(f.clone()),
            })
            .collect();
        let patch = crate::ui::patch_dialogs::PatchSource::Between { old: tab.old.clone(), new: tab.new.clone(), paths: patch_paths };
        let first = files.first().cloned();
        let (f_diff, f_tab, f_patch) = (first.clone(), first.clone(), first);
        let model = this.model.clone();
        let (e_diff, e_tab, e_get, e_patch) = (entity.clone(), entity.clone(), entity.clone(), entity.clone());
        let (s_diff, s_tab) = (source.clone(), source.clone());
        menu.item(crate::ui::file_menus::action_entry("Show Diff", "changes_view::ShowDiff", cx).icon(Icon::new(icons::VCS_DIFF)).disabled(source.is_none()).on_click(move |_, _, cx| {
            if let Some(source) = s_diff.clone() {
                e_diff.update(cx, |this, cx| {
                    this.focus_root_of(f_diff.as_deref(), cx);
                    cx.emit(ChangesEvent::ShowDiff(source))
                })
            }
        }))
        .item(entry("Show Diff in a New Tab", "").icon(Icon::new(icons::VCS_DIFF)).disabled(source.is_none()).on_click(move |_, _, cx| {
            if let Some(source) = s_tab.clone() {
                e_tab.update(cx, |this, cx| {
                    this.focus_root_of(f_tab.as_deref(), cx);
                    cx.emit(ChangesEvent::OpenDiffInNewTab(source))
                })
            }
        }))
        .item(entry("Create Patch…", "").icon(Icon::new(icons::ADD)).disabled(files.is_empty()).on_click(move |_, window, cx| {
            e_patch.update(cx, |this, cx| this.focus_root_of(f_patch.as_deref(), cx));
            crate::ui::patch_dialogs::create_patch(model.clone(), patch.clone(), window, cx)
        }))
        .item(entry("Get", "").icon(Icon::new(icons::DOWNLOAD)).disabled(!local || files.is_empty()).on_click(move |_, _, cx| {
            let files = files.clone();
            e_get.update(cx, |this, cx| this.get_files(files, cx))
        }))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let entity = cx.entity();
        let mut tabs = h_flex().flex_1().min_w_0().h_full().gap_1().overflow_hidden();
        if self.tabs.len() == 1 {
            tabs = tabs.child(div().text_sm().truncate().child(self.tabs[0].title()));
        } else {
            for (ix, tab) in self.tabs.iter().enumerate() {
                let active = ix == self.active;
                tabs = tabs.child(
                    h_flex()
                        .id(SharedString::from(format!("changes-tab-{ix}")))
                        .h_full()
                        .px_1()
                        .gap_1()
                        .min_w_0()
                        .flex_shrink(1.)
                        .text_sm()
                        .cursor_pointer()
                        .when(active, |el| el.border_b_2().border_color(palette.accent).text_color(palette.text))
                        .when(!active, |el| el.text_color(palette.text_secondary))
                        .on_click(cx.listener(move |this, _, _, cx| this.select_tab(ix, cx)))
                        .child(div().truncate().child(tab.short_title()))
                        .child(
                            tool_button(SharedString::from(format!("changes-tab-close-{ix}")), icons::CLOSE, "Close Tab")
                                .on_click(cx.listener(move |this, _, _, cx| this.close_tab(ix, cx))),
                        ),
                );
            }
        }
        let active = self.active;
        h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_2()
            .gap_1()
            .flex_shrink_0()
            .border_b_1()
            .border_color(palette.border)
            .child(tabs)
            .child(
                Button::new("changes-options")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(icons::MORE_VERTICAL))
                    .tooltip("Options")
                    .dropdown_menu(move |menu, _, _| {
                        let (close, close_all) = (entity.clone(), entity.clone());
                        menu.item(PopupMenuItem::new("Close Tab").on_click(move |_, _, cx| close.update(cx, |this, cx| this.close_tab(active, cx))))
                            .item(PopupMenuItem::new("Close All Tabs").on_click(move |_, _, cx| close_all.update(cx, |this, cx| this.close_all(cx))))
                    }),
            )
            .child(tool_button("changes-hide", icons::HIDE, "Hide").on_click(cx.listener(|_, _, _, cx| cx.emit(ChangesEvent::Hide))))
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let entity = cx.entity();
        let tab = self.tabs.get(self.active);
        let local = tab.is_some_and(|t| t.new.is_none());
        let group = self.group_by_directory;
        h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_1()
            .gap_0p5()
            .flex_shrink_0()
            .child(tool_button("changes-refresh", icons::REFRESH, "Refresh").on_click(cx.listener(|this, _, _, cx| this.reload(cx))))
            .child(
                tool_button("changes-swap", icons::SWAP_PANELS, "Swap Sides")
                    .disabled(local || tab.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.swap_sides(cx))),
            )
            .child(
                tool_button("changes-get", icons::DOWNLOAD, "Get from Revision")
                    .disabled(!local)
                    .on_click(cx.listener(|this, _, _, cx| this.get_from_revision(cx))),
            )
            .child(div().w(px(1.)).h(px(16.)).mx_1().bg(palette.border))
            .child(Button::new("changes-view-options").ghost().xsmall().icon(Icon::new(icons::SHOW)).tooltip("View Options").dropdown_menu(
                move |menu, _, _| {
                    let entity = entity.clone();
                    menu.label("Group By").item(PopupMenuItem::new("Directory").checked(group).on_click(move |_, _, cx| {
                        entity.update(cx, |this, cx| {
                            this.group_by_directory = !this.group_by_directory;
                            this.rebuild(None, cx);
                        })
                    }))
                },
            ))
            .child(div().flex_1())
            .child(tool_button("changes-expand", icons::EXPAND_ALL, "Expand All").on_click(cx.listener(|this, _, _, cx| this.rebuild(Some(true), cx))))
            .child(tool_button("changes-collapse", icons::COLLAPSE_ALL, "Collapse All").on_click(cx.listener(|this, _, _, cx| this.rebuild(Some(false), cx))))
    }
}

fn set_expanded(mut item: TreeItem, expanded: bool) -> TreeItem {
    if item.children.is_empty() {
        return item;
    }
    item.children = std::mem::take(&mut item.children).into_iter().map(|c| set_expanded(c, expanded)).collect();
    item.expanded(expanded)
}

impl Render for ChangesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let entity = cx.entity();
        let kinds = self.kinds.clone();
        let counts = self.counts.clone();
        let tab = self.tabs.get(self.active);
        let message = match tab {
            Some(Comparison { error: Some(error), .. }) => Some((error.clone(), palette.status_conflict)),
            Some(t) if t.files.is_empty() => Some(("No differences".to_owned(), palette.text_secondary)),
            _ => None,
        };
        let tree_palette = palette.clone();
        v_flex()
            .size_full()
            .bg(palette.panel)
            .child(self.render_header(cx))
            .child(self.render_toolbar(cx))
            .when_some(message, |el, (text, color)| el.child(div().p_3().text_sm().text_color(color).child(text)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .key_context(TREE_CONTEXT)
                    .on_action(cx.listener(|this, _: &ShowDiff, _, cx| this.show_diff(cx)))
                    .on_action(cx.listener(|this, _: &ShowDiffOnEnter, _, cx| this.show_diff(cx)))
                    .child(
                    tree(&self.tree, {
            let tree_state = self.tree.clone();
            move |ix, entry, _, _, _| {
                        let palette = &tree_palette;
                        let item = entry.item();
                        let id = item.id.to_string();
                        let path = id.strip_prefix(FILE_PREFIX).map(str::to_owned);
                        let kind = path.as_ref().and_then(|p| kinds.get(p)).cloned();
                        let color = kind.as_ref().map_or(palette.text, |(k, _)| common::change_color(*k, palette));
                        let is_root = id == ROOT_ID;
                        let (open_entity, open_path) = (entity.clone(), path.clone());
                        let (menu_entity, menu_id) = (entity.clone(), id.clone());
                        let n = counts.get(&item.id).copied().unwrap_or(0);
                        ListItem::new(ix)
                            .py_0()
                            .px_1()
                            .h(px(row_height()))
                            .on_click(move |event, _, cx| {
                                // Double-click (or a second click) opens the file's diff again.
                                if event.click_count() == 2 {
                                    if let Some(path) = open_path.clone() {
                                        open_entity.update(cx, |this, cx| {
                                            if let Some(source) = this.diff_source(&format!("{FILE_PREFIX}{path}")) {
                                                this.focus_root_of(Some(&path), cx);
                                                cx.emit(ChangesEvent::ShowDiff(source));
                                            }
                                        });
                                    }
                                }
                            })
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_1()
                                    .pl(px(entry.depth() as f32 * 14.))
                                    .text_sm()
                                    .when(entry.is_folder(), |el| el.child(common::tree_chevron(&tree_state, ix, entry, palette.text_secondary)))
                                    .child(
                                        Icon::new(match &path {
                                            Some(p) => common::file_icon(p),
                                            None if is_root => Icon::from(icons::MODULE),
                                            None => Icon::from(icons::FOLDER),
                                        })
                                        .small()
                                        .text_color(palette.text_secondary),
                                    )
                                    .child(div().text_color(color).child(item.label.clone()))
                                    .when_some(kind.and_then(|(_, old)| old), |el, old| {
                                        el.child(div().text_xs().text_color(palette.text_secondary).child(format!("from {old}")))
                                    })
                                    .when(path.is_none(), |el| {
                                        el.child(
                                            div().text_xs().text_color(palette.text_secondary).child(format!("{n} {}", if n == 1 { "file" } else { "files" })),
                                        )
                                    })
                                    .context_menu(move |menu, _, cx| Self::node_menu(menu, &menu_entity, &menu_id, cx)),
                            )
                    }
        })
                    .size_full(),
                ),
            )
    }
}
