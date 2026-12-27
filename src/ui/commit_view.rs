//! The Commit tool window (non-modal commit): changes with checkboxes,
//! unversioned files, Amend, the message editor, and Commit / Commit and Push.
//! With "Enable staging area" on, it shows Staged / Unstaged trees with
//! Stage / Unstage actions instead of checkboxes, like IntelliJ.

use std::rc::Rc;
use crate::ui::as_icons as icons;
use std::collections::{HashMap, HashSet};

use gpui_kit::component::{
    Disableable as _,
    Icon, Sizable as _, h_flex,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    menu::{ContextMenuExt as _, PopupMenuItem},
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    popover::Popover,
    menu::DropdownMenu as _,
    WindowExt as _,
    list::ListItem,
    tree::{TreeItem, TreeState, tree},
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _, StatefulInteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::git::changelists::{self, Changelists};
use crate::git::status::{self, CommitRequest};
use crate::git::{RepositoryState, StatusKind};
use crate::git::merge::{self, Conflict};
use crate::model::{ExcludedHunks, RepoEvent, RepoModel};
use crate::settings::Settings;
use crate::theme::ActivePalette as _;
use crate::ui::common::{self, FILE_PREFIX, row_height, tool_button};
use crate::ui::diff_view::DiffSource;

mod menu;

pub enum CommitEvent {
    /// The selection changed: preview its diff, the keyboard stays in the tree.
    OpenDiff(DiffSource),
    /// Show Diff, Enter or a double click: preview the diff and move the
    /// keyboard into it (IntelliJ's `performDiffAction`).
    ShowDiff(DiffSource),
    OpenDiffInNewTab(DiffSource),
    /// "Commit and Push…" committed; show the Push dialog next.
    OpenPush,
    /// A commit succeeded (closes the modal Commit Changes dialog).
    Committed,
    /// A conflicted file was picked: open the merge tool.
    OpenMerge(Conflict),
    /// Edit Source (F4).
    EditSource(String),
    /// The previewed file's change moved on (committed, rolled back, staged):
    /// reload the diff preview.
    RefreshDiff,
}

impl EventEmitter<CommitEvent> for CommitView {}

gpui_kit::actions!(commit_view, [ShowMessageHistory, CommitChanges, CommitAndPush, ShowDiff, RollbackFiles, AddToVcs, DeleteFiles, EditSource, MoveToChangelist, ShelveSilently]);
// The tree's own Enter (not a keymap shortcut, so rebinding Show Diff keeps it).
gpui_kit::actions!(commit_view, [ShowDiffOnEnter]);

const CONTEXT: &str = "CommitView";
/// The changes tree, where IntelliJ's file shortcuts apply (not in the message editor).
const TREE_CONTEXT: &str = "CommitTree";

pub fn init(cx: &mut gpui_kit::App) {
    use gpui_kit::KeyBinding;
    // Commit Message History: Ctrl+M on every platform, as in IntelliJ.
    cx.bind_keys([
        KeyBinding::new("ctrl-m", ShowMessageHistory, Some(CONTEXT)),
        // Commit (Ctrl+Enter) and Commit and Push… (Ctrl+Alt+K) from anywhere
        // in the Commit tool window, the message editor included.
        KeyBinding::new("secondary-enter", CommitChanges, Some(CONTEXT)),
        KeyBinding::new("secondary-alt-k", CommitAndPush, Some(CONTEXT)),
        // A popover toggles on Space; a text field inside one (Commit Options'
        // Author) must get the space as text instead.
        KeyBinding::new("space", gpui_kit::NoAction, Some("Popover > Input")),
        // Shelve Silently: no dialog, named after the files.
        KeyBinding::new("secondary-shift-h", ShelveSilently, Some(CONTEXT)),
        // The message editor's own Ctrl+Enter would otherwise win.
        KeyBinding::new("secondary-enter", CommitChanges, Some("CommitView > Input")),
        KeyBinding::new("secondary-alt-k", CommitAndPush, Some("CommitView > Input")),
        KeyBinding::new("secondary-d", ShowDiff, Some(TREE_CONTEXT)),
        // IntelliJ's Enter in the changes tree: the diff, as Show Diff.
        KeyBinding::new("enter", ShowDiffOnEnter, Some(TREE_CONTEXT)),
        KeyBinding::new("secondary-alt-z", RollbackFiles, Some(TREE_CONTEXT)),
        KeyBinding::new("secondary-alt-a", AddToVcs, Some(TREE_CONTEXT)),
        KeyBinding::new("delete", DeleteFiles, Some(TREE_CONTEXT)),
        KeyBinding::new("f4", EditSource, Some(TREE_CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-backspace", DeleteFiles, Some(TREE_CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-down", EditSource, Some(TREE_CONTEXT)),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-shift-m", MoveToChangelist, Some(TREE_CONTEXT)),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("alt-shift-m", MoveToChangelist, Some(TREE_CONTEXT)),
    ]);
}

/// A top-level node of the changes tree. Node ids are `<scope><f:|d:><path>`.
struct Group {
    id: String,
    scope: String,
    label: String,
    files: Vec<(String, StatusKind)>,
    /// The changelist this group shows (changelist mode only).
    changelist: Option<String>,
}

impl Group {
    fn new(id: &str, scope: &str, label: &str, files: Vec<(String, StatusKind)>) -> Self {
        Self { id: id.into(), scope: scope.into(), label: label.into(), files, changelist: None }
    }
}

const UNVERSIONED_SCOPE: &str = "u:";
const STAGED_SCOPE: &str = "s:";
const UNSTAGED_SCOPE: &str = "w:";
const CONFLICTS_SCOPE: &str = "m:";
const IGNORED_SCOPE: &str = "i:";

pub struct CommitView {
    model: Entity<RepoModel>,
    tree: Entity<TreeState>,
    message: Entity<TextareaState>,
    spelling: Entity<crate::ui::spell_overlay::SpellOverlay>,
    groups: Vec<Group>,
    staging: bool,
    /// Expand All / Collapse All: how the next rebuild lays out the tree.
    expand_all: bool,
    included: HashSet<String>,
    /// The changed paths of the last refresh, so new changes start included
    /// and unchecked ones stay unchecked across refreshes. A path leaves it
    /// when its change goes away (committed, rolled back), so a later change
    /// to it starts included again, as in IntelliJ.
    known: HashSet<String>,
    kinds: HashMap<String, StatusKind>,
    /// The workspace's handler for menu actions (Git submenu, Delete, …).
    file_actions: Option<crate::ui::file_menus::FileActions>,
    counts: HashMap<SharedString, usize>,
    /// Per tree node: the files under it (for folder checkboxes), and each
    /// file node's status; worked out when the tree changes, not per frame.
    node_paths: Rc<HashMap<SharedString, Vec<String>>>,
    node_kinds: Rc<HashMap<String, StatusKind>>,
    amend: bool,
    /// Amend loaded the last commit's message over this one: (typed, loaded).
    pre_amend: Option<(String, String)>,
    /// Commit was pressed with an empty message: "Specify commit message".
    message_error: bool,
    /// Commit was pressed with nothing included: "Select files to commit".
    changes_error: bool,
    /// Shown in the modal Commit Changes dialog. With non-modal commit off
    /// and the dialog closed, the view is the Git tool window's Local
    /// Changes tab: the changes without the message and commit buttons.
    in_dialog: bool,
    /// Speed search over the changes tree: the typed text while shown.
    search: Option<String>,
    push_after_commit: bool,
    /// The merge / cherry-pick message last put in the box, so it is
    /// offered once per operation rather than after every reload.
    operation_message: Option<String>,
    last_selection: Option<SharedString>,
    /// Commit Options popover: "Author" override and "GPG-sign" (defaults to `commit.gpgSign`).
    author: Entity<InputState>,
    gpg_sign: Option<bool>,
    changelists: Changelists,
    /// Group By › Module: each changed file's module folder.
    modules: HashMap<String, String>,
    /// The files in tree order, so the diff's "N of M" and Alt+Left/Right follow the tree.
    file_order: Vec<String>,
    /// HEAD at the last refresh; a new commit refreshes the diff preview.
    head: Option<String>,
    /// Group By › Repository: each root's branch and Log color index, by its path prefix.
    repo_branches: HashMap<String, (String, usize)>,
    _subscriptions: Vec<Subscription>,
}

impl CommitView {
    pub fn new(model: Entity<RepoModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let message = cx.new(|cx| TextareaState::new(window, cx).rows(5).placeholder("Commit Message"));
        let author = cx.new(|cx| InputState::new(window, cx).placeholder("Name <email>"));
        let spelling = cx.new(|cx| crate::ui::spell_overlay::SpellOverlay::new(message.clone(), cx));
        let subscriptions = vec![
            cx.subscribe_in(&model, window, |this, _, event, window, cx| match event {
                RepoEvent::Reloaded => {
                    this.rebuild(cx);
                    this.prefill_operation_message(window, cx);
                }
                RepoEvent::PrefillCommitMessage(message) => {
                    this.set_message(format!("{message}\n\n"), window, cx);
                    this.message.update(cx, |state, cx| state.focus(window, cx));
                }
                RepoEvent::Notify { title, error, .. } if title == "Commit" || title == "Commit failed" => {
                    let push = std::mem::take(&mut this.push_after_commit);
                    // A failed commit keeps the message, Amend and the author, as in IntelliJ.
                    if !error {
                        this.amend = false;
                        this.pre_amend = None;
                        // IntelliJ keeps the author override only for one commit.
                        this.author.update(cx, |state, cx| state.set_value("", window, cx));
                        this.set_message(String::new(), window, cx);
                        cx.emit(CommitEvent::Committed);
                        if push {
                            cx.emit(CommitEvent::OpenPush);
                        }
                    }
                }
                _ => {}
            }),
            cx.observe_global::<ExcludedHunks>(|_, cx| cx.notify()),
            cx.observe_global::<Settings>(|this, cx| {
                if Settings::get(cx).staging_area != this.staging {
                    this.rebuild(cx);
                }
            }),
            cx.subscribe(&message, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.message_error = false;
                    this.changes_error = false;
                    cx.notify();
                }
            }),
            cx.observe(&tree, |this, tree, cx| {
                let selected = tree.read(cx).selected_item().map(|i| i.id.clone());
                if selected != this.last_selection {
                    this.last_selection = selected.clone();
                    let path = selected.as_deref().and_then(Self::path_of).map(|(_, p)| p.to_owned());
                    let conflict = path.and_then(|path| {
                        merge::conflicts(this.model.read(cx).project_status()).into_iter().find(|c| c.path == path)
                    });
                    if let Some(conflict) = conflict.filter(|c| c.kind.can_merge()) {
                        cx.emit(CommitEvent::OpenMerge(conflict));
                    } else if let Some(source) = selected.and_then(|id| this.diff_source(&id)) {
                        cx.emit(CommitEvent::OpenDiff(source));
                    }
                }
            }),
        ];
        let mut this = Self {
            model,
            tree,
            message,
            spelling,
            groups: Vec::new(),
            staging: false,
            expand_all: true,
            included: HashSet::new(),
            known: HashSet::new(),
            kinds: HashMap::new(),
            file_actions: None,
            counts: HashMap::new(),
            node_paths: Rc::default(),
            node_kinds: Rc::default(),
            amend: false,
            pre_amend: None,
            message_error: false,
            changes_error: false,
            in_dialog: false,
            search: None,
            push_after_commit: false,
            operation_message: None,
            last_selection: None,
            author,
            gpg_sign: None,
            changelists: Changelists::default(),
            modules: HashMap::new(),
            file_order: Vec::new(),
            head: None,
            repo_branches: HashMap::new(),
            _subscriptions: subscriptions,
        };
        this.rebuild(cx);
        this
    }

    /// The scope and file path of a file node.
    fn path_of(id: &str) -> Option<(&str, &str)> {
        let end = id.find(':')? + 1;
        let (scope, rest) = id.split_at(end);
        if scope == "grp:" {
            return None;
        }
        rest.strip_prefix(FILE_PREFIX).map(|path| (scope, path))
    }

    fn diff_source(&self, id: &str) -> Option<DiffSource> {
        let (scope, path) = Self::path_of(id)?;
        let path = path.to_owned();
        Some(match scope {
            STAGED_SCOPE => DiffSource::Staged { path },
            UNSTAGED_SCOPE => DiffSource::Unstaged { path },
            _ => DiffSource::WorkingTree { path, unversioned: scope == UNVERSIONED_SCOPE },
        })
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        // Every root's changes in a multi-root project, paths relative to the project.
        let status = self.model.read(cx).project_status().clone();
        let selected_file = self.selected_file();
        let old_kind = selected_file.as_ref().and_then(|p| self.kinds.get(p).copied());
        let head = self.model.read(cx).refs().head_commit.clone();
        let head_moved = std::mem::replace(&mut self.head, head.clone()) != head;
        self.staging = Settings::get(cx).staging_area;
        self.kinds = status.entries.iter().map(|e| (e.path.clone(), e.kind)).collect();
        // IntelliJ includes tracked changes by default and leaves unversioned files out.
        let changed: HashSet<String> = status.changes().map(|e| e.path.clone()).collect();
        self.known.retain(|path| changed.contains(path));
        for path in &changed {
            if self.known.insert(path.clone()) {
                self.included.insert(path.clone());
            }
        }
        self.included.retain(|path| self.kinds.contains_key(path));
        if self.changes_error && self.has_changes() {
            self.changes_error = false;
        }

        let unversioned: Vec<(String, StatusKind)> = status.unversioned().map(|e| (e.path.clone(), e.kind)).collect();
        // Conflicted files get their own "Merge Conflicts" node, as in IntelliJ.
        let conflicted: Vec<(String, StatusKind)> =
            status.entries.iter().filter(|e| e.kind == StatusKind::Conflicted).map(|e| (e.path.clone(), e.kind)).collect();
        let not_conflicted = |files: Vec<(String, StatusKind)>| -> Vec<(String, StatusKind)> {
            files.into_iter().filter(|(_, k)| *k != StatusKind::Conflicted).collect()
        };
        let conflicts_group = Group::new("grp:conflicts", CONFLICTS_SCOPE, "Merge Conflicts", conflicted);
        let mut groups = if self.staging {
            vec![
                Group::new("grp:staged", STAGED_SCOPE, "Staged", status.staged()),
                Group::new("grp:unstaged", UNSTAGED_SCOPE, "Unstaged", not_conflicted(status.unstaged())),
                Group::new("grp:unversioned", UNVERSIONED_SCOPE, "Unversioned Files", unversioned),
            ]
        } else {
            // One group per changelist, the active one's new changes landing in it.
            let changes = not_conflicted(status.changes().map(|e| (e.path.clone(), e.kind)).collect());
            // Read from disk each time: Unshelve can file changes into a changelist too.
            self.changelists = self.model.read(cx).project_repository().map(Changelists::load).unwrap_or_default();
            let changed: Vec<String> = changes.iter().map(|(p, _)| p.clone()).collect();
            // (Not before the first status read: its empty list would drop every assignment.)
            if self.model.read(cx).status_loaded() && self.changelists.sync(&changed) {
                self.save_changelists(cx);
            }
            let mut groups: Vec<Group> = self
                .changelists
                .lists
                .iter()
                .enumerate()
                .map(|(ix, list)| Group {
                    id: format!("grp:cl{ix}"),
                    scope: format!("c{ix}:"),
                    label: list.name.clone(),
                    files: changes.iter().filter(|(p, _)| self.changelists.list_of(p) == list.name).cloned().collect(),
                    changelist: Some(list.name.clone()),
                })
                .collect();
            groups.push(Group::new("grp:unversioned", UNVERSIONED_SCOPE, "Unversioned Files", unversioned));
            groups
        };
        if !conflicts_group.files.is_empty() {
            groups.insert(0, conflicts_group);
        }
        if Settings::get(cx).commit_show_ignored {
            let model = self.model.read(cx);
            let ignored: Vec<String> = if !model.root_states().is_empty() {
                model
                    .root_states()
                    .iter()
                    .flat_map(|root| {
                        crate::git::status::ignored(&root.repository)
                            .into_iter()
                            .map(|p| if root.prefix.is_empty() { p } else { format!("{}/{p}", root.prefix) })
                            .collect::<Vec<_>>()
                    })
                    .collect()
            } else {
                model.repository().map(crate::git::status::ignored).unwrap_or_default()
            };
            groups.push(Group::new("grp:ignored", IGNORED_SCOPE, "Ignored Files", ignored.into_iter().map(|p| (p, StatusKind::Unversioned)).collect()));
        }
        self.groups = groups;
        let settings = Settings::get(cx);
        let (by_directory, by_module, by_repository) =
            (settings.commit_group_by_directory, settings.commit_group_by_module, settings.commit_group_by_repository);
        let repository = self.model.read(cx).project_root().map(|r| (r.to_path_buf(), r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
        // Group By › Repository: one node per root, each with its branch.
        let repositories: Vec<(String, String)> = {
            let model = self.model.read(cx);
            match model.project_root().filter(|_| !model.root_states().is_empty()) {
                // (Named by folder, as IntelliJ names a repository.)
                Some(project) => model
                    .root_states()
                    .iter()
                    .map(|r| (r.prefix.clone(), r.path.file_name().map_or_else(|| crate::git::roots::label(project, &r.path), |n| n.to_string_lossy().into_owned())))
                    .collect(),
                None => vec![(String::new(), model.repository().map(|r| r.name()).unwrap_or_default())],
            }
        };
        self.repo_branches = {
            let model = self.model.read(cx);
            if !model.root_states().is_empty() {
                model.root_states().iter().enumerate().map(|(ix, r)| (r.prefix.clone(), (r.refs.current_branch.clone().unwrap_or_else(|| "HEAD".into()), ix))).collect()
            } else {
                model.refs().current_branch.clone().map(|b| (String::new(), (b, 0))).into_iter().collect()
            }
        };
        self.modules.clear();
        if let (true, Some((root, _))) = (by_module, &repository) {
            let mut cache = HashMap::new();
            for (path, _) in self.groups.iter().flat_map(|g| g.files.iter()) {
                let module = common::module_of(root, path, &mut cache);
                self.modules.insert(path.clone(), module);
            }
        }
        let repo_name = repository.map(|(_, name)| name).unwrap_or_default();
        let modules = self.modules.clone();
        let module_of = move |path: &str| modules.get(path).cloned().unwrap_or_default();
        let expand = self.expand_all;
        let items: Vec<TreeItem> = self
            .groups
            .iter()
            // The first group always shows, as IntelliJ's default changelist does.
            .enumerate()
            .filter(|(_, group)| !group.files.is_empty() || group.changelist.is_some() || group.id == "grp:staged")
            .map(|(_, group)| {
                let paths = group.files.iter().map(|(p, _)| p.clone());
                TreeItem::new(group.id.clone(), group.label.clone())
                    // Ignored Files starts collapsed, as it can be long.
                    .expanded(expand && group.id != "grp:ignored")
                    .children(common::grouped_file_tree(
                        paths.collect(),
                        &group.scope,
                        expand,
                        by_directory,
                        by_module.then_some((repo_name.as_str(), &module_of as &dyn Fn(&str) -> String)),
                        by_repository.then_some(repositories.as_slice()),
                    ))
            })
            .collect();
        self.counts.clear();
        common::count_files(&items, &mut self.counts);
        fn files_under(items: &[TreeItem], out: &mut HashMap<SharedString, Vec<String>>) -> Vec<String> {
            let mut all = Vec::new();
            for item in items {
                if let Some((_, path)) = CommitView::path_of(&item.id) {
                    all.push(path.to_owned());
                } else {
                    let below = files_under(&item.children, out);
                    all.extend(below.iter().cloned());
                    out.insert(item.id.clone(), below);
                }
            }
            all
        }
        let mut node_paths = HashMap::new();
        files_under(&items, &mut node_paths);
        self.node_paths = Rc::new(node_paths);
        self.node_kinds = Rc::new(
            self.groups.iter().flat_map(|g| g.files.iter().map(move |(p, k)| (format!("{}{}{}", g.scope, FILE_PREFIX, p), *k))).collect(),
        );
        fn collect_files(items: &[TreeItem], out: &mut Vec<String>) {
            for item in items {
                if let Some((_, path)) = CommitView::path_of(&item.id) {
                    out.push(path.to_owned());
                }
                collect_files(&item.children, out);
            }
        }
        self.file_order.clear();
        collect_files(&items, &mut self.file_order);
        // Keep the selection across refreshes (set_items clears it).
        let previous = self.last_selection.clone();
        self.tree.update(cx, |tree, cx| {
            tree.set_items(items, cx);
            if let Some(ix) = previous.as_ref().and_then(|id| tree.index_of(id)) {
                tree.set_selected_index(Some(ix), cx);
            }
        });
        if let Some(path) = selected_file {
            let still_there = previous.as_ref().is_some_and(|id| self.tree.read(cx).index_of(id).is_some());
            if !still_there || head_moved || self.kinds.get(&path).copied() != old_kind {
                cx.emit(CommitEvent::RefreshDiff);
            }
        }
        cx.notify();
    }

    /// The changed files in the order the tree lists them.
    pub fn file_order(&self) -> &[String] {
        &self.file_order
    }

    fn group_of(&self, id: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id || id.starts_with(g.scope.as_str()))
    }

    /// The files a toolbar action (Shelve, Create Patch) works on: the
    /// checked files, or in staging mode the selected node. Selection-based
    /// actions (Delete, Rollback, Move) use `selected_paths` instead.
    fn action_paths(&self, file: Option<&str>) -> Vec<String> {
        if let Some(file) = file {
            return vec![file.to_owned()];
        }
        if self.staging {
            return self.last_selection.as_deref().map(|id| self.paths_under(id)).unwrap_or_default();
        }
        let mut paths: Vec<String> = self.included.iter().cloned().collect();
        paths.sort();
        paths
    }

    pub fn shelve(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.action_paths(None);
        let name = self.message.read(cx).value().lines().next().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        let name = name.unwrap_or_else(|| crate::ui::patch_dialogs::default_shelf_name(&paths));
        crate::ui::patch_dialogs::shelve(self.model.clone(), paths, name, window, cx);
    }

    /// Shelve Silently: the selected files, else the checked ones.
    pub fn shelve_silently(&mut self, cx: &mut Context<Self>) {
        let selected = if self.last_selection.is_some() { self.selected_paths() } else { Vec::new() };
        let paths = if selected.is_empty() { self.action_paths(None) } else { selected };
        let paths: Vec<String> = paths.into_iter().filter(|p| self.kinds.get(p) != Some(&StatusKind::Unversioned)).collect();
        if paths.is_empty() {
            self.model.update(cx, |m, cx| m.notify("Shelve Changes", "Select the files to shelve", true, cx));
            return;
        }
        crate::ui::patch_dialogs::shelve_silently(self.model.clone(), paths, cx);
    }

    pub fn create_patch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.action_paths(None);
        if paths.is_empty() {
            self.model.update(cx, |m, cx| m.notify("Create Patch", "Select the files to include", true, cx));
            return;
        }
        let source = crate::ui::patch_dialogs::PatchSource::Local { paths };
        crate::ui::patch_dialogs::create_patch(self.model.clone(), source, window, cx);
    }

    fn save_changelists(&self, cx: &Context<Self>) {
        if let Some(repository) = self.model.read(cx).project_repository() {
            self.changelists.save(repository);
        }
    }

    fn update_changelists(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Changelists)) {
        f(&mut self.changelists);
        self.save_changelists(cx);
        self.rebuild(cx);
    }

    /// New Changelist… (optionally moving `path` into it), or Edit Changelist… when `edit` names one.
    fn changelist_dialog(&mut self, edit: Option<String>, move_path: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let (name, comment) = match &edit {
            Some(list) => (list.clone(), self.changelists.comment(list).to_owned()),
            None => (String::new(), String::new()),
        };
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("Name").default_value(name));
        let comment_input =
            cx.new(|cx| TextareaState::new(window, cx).rows(3).placeholder("Comment (used as the commit message)").default_value(comment));
        let active = std::rc::Rc::new(std::cell::Cell::new(edit.is_none()));
        let renaming_default = edit.as_deref() == Some(changelists::DEFAULT_NAME);
        let entity = cx.entity();
        let focus = name_input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let (name_input, comment_input) = (name_input.clone(), comment_input.clone());
            let (active_set, active_ok) = (active.clone(), active.clone());
            let entity = entity.clone();
            let edit = edit.clone();
            let move_path = move_path.clone();
            let creating = edit.is_none();
            dialog
                .title(if creating { "New Changelist" } else { "Edit Changelist" })
                .w(px(440.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(Input::new(&name_input).disabled(renaming_default))
                        .child(Textarea::new(&comment_input))
                        .when(creating, |el| {
                            el.child(Checkbox::new("cl-active").label("Set active").checked(active.get()).on_change(
                                move |value, window, _| {
                                    active_set.set(*value);
                                    window.refresh();
                                },
                            ))
                        }),
                )
                .on_ok(move |_, _, cx| {
                    let name = name_input.read(cx).value().trim().to_owned();
                    let comment = comment_input.read(cx).value().trim().to_owned();
                    let make_active = active_ok.get();
                    let edit = edit.clone();
                    let move_path = move_path.clone();
                    entity.update(cx, |this, cx| {
                        let ok = match &edit {
                            Some(old) => this.changelists.rename(old, &name, &comment),
                            None => this.changelists.add(&name, &comment, make_active),
                        };
                        if !ok {
                            return false;
                        }
                        if let Some(path) = move_path {
                            this.changelists.move_files(&[path], &name);
                        }
                        this.save_changelists(cx);
                        this.rebuild(cx);
                        true
                    })
                })
                .footer(crate::ui::dialogs::footer(if creating { "Create" } else { "OK" }))
        });
        crate::ui::dialogs::focus_input(&focus, window, cx);
    }

    fn new_changelist(&mut self, move_path: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.changelist_dialog(None, move_path, window, cx);
    }

    fn set_active_changelist(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        // IntelliJ puts the changelist's comment in an empty commit message.
        let comment = self.changelists.comment(&name).to_owned();
        if !comment.is_empty() && self.message.read(cx).value().trim().is_empty() {
            self.set_message(comment, window, cx);
        }
        self.update_changelists(cx, |lists| lists.active = name);
    }

    fn paths_under(&self, id: &str) -> Vec<String> {
        if let Some((_, path)) = Self::path_of(id) {
            return vec![path.to_owned()];
        }
        // A repository node: its root's files in the group.
        if let Some(paths) = self.node_paths.get(id).filter(|_| id.contains(common::REPO_PREFIX)) {
            return paths.clone();
        }
        let Some(group) = self.group_of(id) else { return Vec::new() };
        let rest = id.strip_prefix(group.scope.as_str());
        if let Some(module) = rest.and_then(|r| r.strip_prefix(common::MODULE_PREFIX)) {
            return group.files.iter().map(|(p, _)| p).filter(|p| self.modules.get(*p).map(String::as_str) == Some(module)).cloned().collect();
        }
        let dir = rest.and_then(|r| r.strip_prefix(common::DIR_PREFIX));
        group
            .files
            .iter()
            .map(|(path, _)| path)
            .filter(|path| dir.is_none_or(|dir| path.starts_with(&format!("{dir}/"))))
            .cloned()
            .collect()
    }

    /// Stage (unstaged / unversioned nodes) or unstage (staged nodes).
    fn stage_node(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(group) = self.group_of(id) else { return };
        let unstage = group.scope == STAGED_SCOPE;
        let paths = self.paths_under(id);
        if paths.is_empty() {
            return;
        }
        let title = if unstage { "Unstage" } else { "Stage" };
        self.model.update(cx, |model, cx| {
            model.run_in_roots(title, paths, move |repo, paths| {
                if unstage { status::unstage(repo, &paths)? } else { status::stage(repo, &paths)? }
                Ok(String::new())
            }, cx)
        });
    }

    fn stage_selected(&mut self, unstage: bool, cx: &mut Context<Self>) {
        let target = match self.last_selection.clone() {
            Some(id) if (self.group_of(&id).map(|g| g.scope.as_str()) == Some(STAGED_SCOPE)) == unstage => id.to_string(),
            // Nothing suitable selected: act on the whole group, like "Stage All".
            _ => if unstage { "grp:staged" } else { "grp:unstaged" }.to_owned(),
        };
        self.stage_node(&target, cx);
    }

    fn toggle(&mut self, id: &str, value: bool, cx: &mut Context<Self>) {
        for path in self.paths_under(id) {
            if value {
                self.included.insert(path);
            } else {
                self.included.remove(&path);
            }
        }
        self.message_error = false;
        self.changes_error = false;
        cx.notify();
    }

    /// Amend loads the last commit's message into an empty editor; unchecking
    /// it puts back what was there, unless the loaded message was edited.
    fn set_amend(&mut self, amend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.amend = amend;
        self.changes_error = false;
        let current = self.message.read(cx).value().to_string();
        if amend && current.trim().is_empty() {
            if let Some(last) = self.model.read(cx).repository().and_then(status::last_commit_message) {
                self.pre_amend = Some((current, last.clone()));
                self.set_message(last, window, cx);
            }
        } else if !amend {
            if let Some((typed, loaded)) = self.pre_amend.take() {
                if current == loaded {
                    self.set_message(typed, window, cx);
                }
            }
        }
        cx.notify();
    }

    /// Sets the commit message from code, keeping the spelling marks in step.
    /// During a merge, cherry-pick, revert or rebase stop, IntelliJ fills
    /// the commit message with git's prepared one (`.git/MERGE_MSG`, or the
    /// rebased commit's message), without its `#` comment lines.
    fn prefill_operation_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let Some(git_dir) = model.repository().map(|r| r.git_dir().to_path_buf()) else { return };
        let file = match model.state() {
            RepositoryState::Normal => {
                // Done (Continue or Abort): drop the message it left behind.
                if let Some(old) = self.operation_message.take() {
                    if self.message.read(cx).value().trim() == old {
                        self.set_message(String::new(), window, cx);
                    }
                }
                return;
            }
            RepositoryState::Rebasing => git_dir.join("rebase-merge").join("message"),
            _ => git_dir.join("MERGE_MSG"),
        };
        let Ok(text) = std::fs::read_to_string(file) else { return };
        let text: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        let text = text.join("\n").trim().to_owned();
        if text.is_empty() || self.operation_message.as_deref() == Some(text.as_str()) {
            return;
        }
        // Never over a message the user is writing.
        if !self.message.read(cx).value().trim().is_empty() {
            return;
        }
        self.operation_message = Some(text.clone());
        self.set_message(text, window, cx);
    }

    fn set_message(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.message.update(cx, |state, cx| state.set_value(text, window, cx));
        self.spelling.update(cx, |spelling, cx| spelling.recheck(cx));
    }

    pub fn set_in_dialog(&mut self, in_dialog: bool, cx: &mut Context<Self>) {
        self.in_dialog = in_dialog;
        cx.notify();
    }

    pub fn focus_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.message.update(cx, |state, cx| state.focus(window, cx));
    }

    /// Commit, after IntelliJ's pre-commit checks: detached HEAD, CRLF line
    /// separators, and files too large for hosting services.
    fn commit(&mut self, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::git::merge::conflicts(self.model.read(cx).project_status()).is_empty() {
            return;
        }
        // IntelliJ keeps Commit enabled and says what is missing
        // (CommitProgressPanel.buildErrorText).
        self.changes_error = !self.has_changes() && !self.amend;
        self.message_error = self.message.read(cx).value().trim().is_empty();
        if self.changes_error || self.message_error {
            if self.message_error {
                self.focus_message(window, cx);
            }
            cx.notify();
            return;
        }
        let Some(repository) = self.model.read(cx).repository().cloned() else { return };
        let settings = Settings::get(cx).clone();
        let paths = self.commit_paths(cx);
        let mut warnings: Vec<String> = Vec::new();
        if settings.warn_detached_head && self.model.read(cx).refs().current_branch.is_none() {
            warnings.push(match self.model.read(cx).state() {
                crate::git::RepositoryState::Rebasing => "A rebase is in progress. The commit will be part of the rebased history.".into(),
                _ => "The Git repository is in the detached HEAD state. You can look around, make experimental changes and commit them, \
                      but be sure to checkout a branch not to lose your work. Otherwise you risk losing your changes."
                    .into(),
            });
        }
        let _ = repository;
        // In each root its own files (paths come back relative to the project).
        let routed = self.model.read(cx).route_all(&paths);
        let in_project = |repository: &crate::git::Repository, path: String| {
            let prefix = self.model.read(cx).prefix_of(repository.root());
            if prefix.is_empty() { path } else { format!("{prefix}/{path}") }
        };
        let crlf: Vec<String> = if settings.warn_crlf {
            routed.iter().flat_map(|(repo, own)| status::crlf_files(repo, own).into_iter().map(|p| in_project(repo, p))).collect()
        } else {
            Vec::new()
        };
        if !crlf.is_empty() {
            warnings.push(format!(
                "{} file{} with CRLF line separators will be committed as is: {}",
                crlf.len(),
                if crlf.len() == 1 { "" } else { "s" },
                crlf.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        if settings.large_file_mb > 0 {
            let limit = settings.large_file_mb as u64;
            let large = routed.iter().flat_map(|(repo, own)| {
                status::large_files(repo, own, limit * 1024 * 1024).into_iter().map(|(p, size)| (in_project(repo, p), size))
            });
            for (path, size) in large.collect::<Vec<_>>() {
                // One decimal, so a 1.9 MB file doesn't read "1 MB, larger than 1 MB".
                let mb = size as f64 / (1024.0 * 1024.0);
                warnings.push(format!("{path} is {mb:.1} MB, larger than {limit} MB; Git hosts may reject it."));
            }
        }
        if warnings.is_empty() {
            return self.do_commit(push, window, cx);
        }
        let entity = cx.entity();
        let has_crlf = !crlf.is_empty();
        window.open_dialog(cx, move |dialog, _, cx| {
            let palette = cx.palette().clone();
            let (commit_entity, fix_entity) = (entity.clone(), entity.clone());
            let mut footer = gpui_kit::component::dialog::DialogFooter::new()
                .gap_2()
                .child(gpui_kit::component::dialog::DialogClose::new().child(Button::new("warn-cancel").label("Cancel").outline()));
            if has_crlf {
                // A button with its own click handler isn't closed by DialogClose; close first.
                footer = footer.child(
                    Button::new("warn-fix").label("Fix and Commit").outline().on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        fix_entity.update(cx, |this, cx| {
                            if let Some(repo) = this.model.read(cx).repository() {
                                // Like IntelliJ: let git convert line separators on
                                // commit, for every repository (global config).
                                let value = if cfg!(windows) { "true" } else { "input" };
                                let _ = repo.run(["config", "--global", "core.autocrlf", value]);
                            }
                            this.do_commit(push, window, cx)
                        })
                    }),
                );
            }
            footer = footer.child(Button::new("warn-commit").label("Commit Anyway").primary().on_click(move |_, window, cx| {
                window.close_dialog(cx);
                commit_entity.update(cx, |this, cx| this.do_commit(push, window, cx))
            }));
            dialog
                .title("Commit")
                .w(px(520.))
                .child(v_flex().gap_2().children(warnings.iter().map(|w| {
                    h_flex()
                        .gap_2()
                        .items_start()
                        .text_sm()
                        .child(Icon::new(icons::STATUS_WARNING).small().text_color(palette.status_conflict))
                        .child(div().flex_1().min_w_0().child(w.clone()))
                })))
                .footer(crate::ui::dialogs::in_platform_order(footer))
        });
    }

    /// The files a commit would include.
    fn commit_paths(&self, cx: &Context<Self>) -> Vec<String> {
        if self.staging {
            let _ = cx;
            self.groups.iter().find(|g| g.scope == STAGED_SCOPE).map(|g| g.files.iter().map(|(p, _)| p.clone()).collect()).unwrap_or_default()
        } else {
            let mut paths: Vec<String> = self.included.iter().cloned().collect();
            paths.sort();
            paths
        }
    }

    fn do_commit(&mut self, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        // What's committed is what the editors show, as IntelliJ saves first.
        crate::ui::file_editor::documents::save_all_documents_now(cx);
        let message = self.message.read(cx).value().trim().to_owned();
        if message.is_empty() {
            return;
        }
        let staged_only = self.staging;
        // In a multi-root project each root gets its own commit, with the
        // same message; staged-only commits go to the roots with staged files.
        let all_paths = self.commit_paths(cx);
        let unversioned_paths: HashSet<String> =
            all_paths.iter().filter(|p| self.kinds.get(*p) == Some(&StatusKind::Unversioned)).cloned().collect();
        let unversioned: HashSet<String> = self
            .model
            .read(cx)
            .route_all(&unversioned_paths.into_iter().collect::<Vec<_>>())
            .into_iter()
            .flat_map(|(repo, own)| own.into_iter().map(move |p| format!("{}\u{0}{p}", repo.root().display())))
            .collect();
        let settings = Settings::get(cx).clone();
        let author = self.author.read(cx).value().trim().to_owned();
        let gpg_sign = self.gpg_default(cx);
        let request = CommitRequest {
            message: message.clone(),
            amend: self.amend,
            paths: Vec::new(),
            unversioned: Vec::new(),
            sign_off: settings.sign_off,
            staged_only,
            author: (!author.is_empty()).then_some(author),
            gpg_sign,
            run_hooks: settings.run_hooks,
            cleanup: settings.cleanup_message,
            excluded_hunks: if staged_only { Default::default() } else { ExcludedHunks::get(cx).clone() },
        };
        let committed: HashSet<String> = self.model.read(cx).route_all(&all_paths).into_iter().flat_map(|(_, own)| own).collect();
        ExcludedHunks::update(cx, |map| map.retain(|path, _| !committed.contains(path)));
        crate::settings::remember_message(&message);
        self.push_after_commit = push;
        // The message, Amend and the author are reset once the commit succeeds
        // (see the "Commit" notification above).
        let _ = window;
        self.model.update(cx, |model, cx| {
            model.run_in_roots("Commit", all_paths, move |repo, own| {
                let mut request = request.clone();
                let count = own.len();
                let root = repo.root().display().to_string();
                request.unversioned = own.iter().filter(|p| unversioned.contains(&format!("{root}\u{0}{p}"))).cloned().collect();
                if !staged_only {
                    request.paths = own;
                }
                let hash = status::commit(repo, &request)?;
                Ok(format!("{count} file{} committed: {}", if count == 1 { "" } else { "s" }, &hash[..8]))
            }, cx)
        });
        cx.notify();
    }

    /// Files included in the commit (staged ones with the staging area).
    fn has_changes(&self) -> bool {
        if self.staging {
            self.groups.iter().find(|g| g.scope == STAGED_SCOPE).is_some_and(|g| !g.files.is_empty())
        } else {
            !self.included.is_empty()
        }
    }

    /// Commit is enabled unless merge conflicts are unresolved; no files or
    /// an empty message are reported on click, as IntelliJ does.
    fn can_commit(&self, cx: &gpui_kit::App) -> bool {
        crate::git::merge::conflicts(self.model.read(cx).project_status()).is_empty()
    }

    /// IntelliJ's commit error text for what Commit found missing.
    fn commit_error(&self) -> Option<&'static str> {
        match (self.changes_error, self.message_error) {
            (true, true) => Some("Select files to commit and specify commit message"),
            (true, false) => Some("Select files to commit"),
            (false, true) => Some("Specify commit message"),
            (false, false) => None,
        }
    }

    fn on_message_history(&mut self, _: &ShowMessageHistory, window: &mut Window, cx: &mut Context<Self>) {
        let history = crate::settings::message_history();
        let entity = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let palette = cx.palette().clone();
            let mut list = v_flex().id("message-history").max_h(px(360.)).overflow_y_scroll().gap_px();
            if history.is_empty() {
                list = list.child(div().p_2().text_sm().text_color(palette.text_secondary).child("No recent commit messages"));
            }
            for (ix, message) in history.iter().enumerate() {
                let (entity, chosen) = (entity.clone(), message.clone());
                list = list.child(
                    v_flex()
                        .id(("history-message", ix))
                        .px_2()
                        .py_1()
                        .rounded(px(4.))
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(palette.hover))
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let chosen = chosen.clone();
                            entity.update(cx, |this, cx| {
                                this.set_message(chosen, window, cx);
                                this.focus_message(window, cx);
                            });
                        })
                        .child(div().child(message.lines().next().unwrap_or_default().to_owned()))
                        .when(message.lines().count() > 1, |el| {
                            el.child(div().text_xs().text_color(palette.text_secondary).child(format!("{} more lines", message.lines().count() - 1)))
                        }),
                );
            }
            dialog.title("Commit Message History").w(px(520.)).child(list)
        });
    }

    fn gpg_default(&self, cx: &gpui_kit::App) -> bool {
        self.gpg_sign.unwrap_or_else(|| self.model.read(cx).repository().is_some_and(status::gpg_sign_default))
    }

    /// The gear next to Commit: IntelliJ's Commit Options.
    fn render_options(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let author = self.author.clone();
        Popover::new("commit-options")
            .anchor(gpui_kit::Anchor::BottomLeft)
            .trigger(
                Button::new("commit-options-button")
                    .ghost()
                    .small()
                    .icon(Icon::new(icons::SETTINGS))
                    .tooltip("Commit Options"),
            )
            .content(move |_, _, cx| {
                let palette = cx.palette().clone();
                let settings = Settings::get(cx).clone();
                let gpg = entity.read(cx).gpg_default(cx);
                let gpg_entity = entity.clone();
                let toggle = |id: &'static str, label: &'static str, value: bool, set: fn(&mut Settings, bool)| {
                    Checkbox::new(id).label(label).checked(value).on_change(move |v, _, cx| Settings::update(cx, |s| set(s, *v)))
                };
                v_flex()
                    .w(px(300.))
                    .gap_2()
                    .p_1()
                    .text_sm()
                    .child(div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Git"))
                    .child(h_flex().gap_2().child(div().w(px(50.)).child("Author:")).child(div().flex_1().child(Input::new(&author).small())))
                    .child(toggle("opt-signoff", "Sign-off commit", settings.sign_off, |s, v| s.sign_off = v))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Checkbox::new("opt-gpg").label("Sign commit with GPG").checked(gpg).on_change({
                                let gpg_entity = gpg_entity.clone();
                                move |v, _, cx| {
                                    gpg_entity.update(cx, |this, cx| {
                                        this.gpg_sign = Some(*v);
                                        cx.notify();
                                    })
                                }
                            }))
                            .child(Button::new("opt-gpg-configure").link().small().label("Configure…").on_click(move |_, window, cx| {
                                let model = gpg_entity.read(cx).model.clone();
                                crate::ui::dialogs::configure_gpg(model, window, cx)
                            })),
                    )
                    .child(div().pt_1().font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Before Commit"))
                    .child(toggle("opt-hooks", "Run Git hooks", settings.run_hooks, |s, v| s.run_hooks = v))
                    .child(toggle("opt-cleanup", "Clean up commit message", settings.cleanup_message, |s, v| s.cleanup_message = v))
                    .child(div().text_xs().text_color(palette.text_secondary).child("Removes # comment lines and surrounding whitespace"))
            })
    }
}

impl CommitView {
    /// Speed search: typing in the tree selects the next row whose name matches.
    fn on_tree_key(&mut self, event: &gpui_kit::KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let m = k.modifiers;
        let plain = !m.control && !m.alt && !m.platform && !m.function;
        if self.search.is_some() {
            match k.key.as_str() {
                "escape" => self.search = None,
                "backspace" => {
                    if let Some(q) = &mut self.search {
                        q.pop();
                    }
                    self.jump_match(0, true, cx);
                }
                _ => match k.key_char.as_ref().filter(|_| plain) {
                    Some(ch) if k.key != "enter" => {
                        self.search.get_or_insert_with(String::new).push_str(ch);
                        self.jump_match(0, true, cx);
                    }
                    // Any other key closes the search and does its usual thing.
                    _ => {
                        self.search = None;
                        cx.notify();
                        return;
                    }
                },
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }
        let Some(ch) = k.key_char.as_ref().filter(|c| plain && !c.trim().is_empty()) else { return };
        self.search = Some(ch.clone());
        self.jump_match(0, true, cx);
        cx.notify();
        cx.stop_propagation();
    }

    fn search_matches(&self, label: &str) -> bool {
        let Some(q) = self.search.as_deref().filter(|q| !q.is_empty()) else { return false };
        crate::index::nav::fuzzy_score(q, label).is_some()
    }

    /// Selects the first visible row matching the speed search at or after the
    /// selection (`offset` rows on), wrapping around.
    fn jump_match(&mut self, offset: usize, forward: bool, cx: &mut Context<Self>) -> bool {
        let tree = self.tree.read(cx);
        let rows: Vec<String> = (0..).map_while(|ix| tree.entry(ix).map(|e| e.item().label.to_string())).collect();
        let n = rows.len();
        if n == 0 {
            return false;
        }
        let from = tree.selected_index().unwrap_or(0) + offset;
        for step in 0..n {
            let ix = if forward { (from + step) % n } else { (from + n * 2 - step) % n };
            if self.search_matches(&rows[ix]) {
                self.tree.update(cx, |tree, cx| {
                    tree.set_selected_index(Some(ix), cx);
                    tree.scroll_to_item(ix, gpui_kit::ScrollStrategy::Center);
                });
                return true;
            }
        }
        false
    }

    /// The selected node's file, for the tree's keyboard shortcuts.
    fn selected_file(&self) -> Option<String> {
        self.last_selection.as_deref().and_then(Self::path_of).map(|(_, p)| p.to_owned())
    }

    /// The selected file, or every file under the selected folder or group:
    /// what Delete, Rollback and Move act on, as in IntelliJ (not the checked files).
    fn selected_paths(&self) -> Vec<String> {
        match self.selected_file() {
            Some(file) => vec![file],
            None => self.last_selection.as_deref().map(|id| self.paths_under(id)).unwrap_or_default(),
        }
    }

    fn on_show_diff(&mut self, _: &ShowDiff, _: &mut Window, cx: &mut Context<Self>) {
        self.show_diff(cx);
    }

    /// Show Diff (Ctrl+D, the toolbar button, Enter, a double click): the
    /// selected file's diff, with the keyboard in it.
    fn show_diff(&mut self, cx: &mut Context<Self>) {
        if let Some(source) = self.last_selection.clone().and_then(|id| self.diff_source(&id)) {
            cx.emit(CommitEvent::ShowDiff(source));
        }
    }

    /// Escape in the diff preview closes it and comes back here.
    pub fn focus_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tree.update(cx, |tree, cx| tree.focus(window, cx));
    }

    fn on_rollback(&mut self, _: &RollbackFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.rollback(None, window, cx);
    }

    fn on_add_to_vcs(&mut self, _: &AddToVcs, _: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.selected_paths().into_iter().filter(|p| self.kinds.get(p) == Some(&StatusKind::Unversioned)).collect();
        if !paths.is_empty() {
            crate::ui::file_menus::add_to_vcs(&self.model, paths, cx);
        }
    }

    fn on_delete(&mut self, _: &DeleteFiles, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.model.read(cx).project_root().map(|r| r.to_path_buf());
        if let Some(root) = root {
            crate::ui::file_menus::delete_files(root, self.selected_paths(), self.file_actions(), window, cx);
        }
    }

    fn on_edit_source(&mut self, _: &EditSource, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.selected_file() {
            cx.emit(CommitEvent::EditSource(path));
        }
    }

    fn on_move_to_changelist(&mut self, _: &MoveToChangelist, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.selected_paths().into_iter().filter(|p| self.kinds.get(p) != Some(&StatusKind::Unversioned)).collect();
        if !self.staging && !paths.is_empty() {
            self.move_dialog(paths, window, cx);
        }
    }

    /// Rollback…: the clicked file, else the selected node (the checked files
    /// when nothing is selected); in staging mode unstaged changes come back
    /// from the index, staged ones from HEAD. Confirmed in the Rollback Changes dialog.
    pub fn rollback(&mut self, file: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::rollback_dialog::{self, RollbackFrom};
        let (paths, from) = if self.staging && file.is_none() {
            let Some(id) = self.last_selection.clone() else { return };
            let scope = self.group_of(&id).map(|g| g.scope.clone());
            if scope.as_deref() == Some(UNVERSIONED_SCOPE) {
                return;
            }
            let from = if scope.as_deref() == Some(UNSTAGED_SCOPE) { RollbackFrom::Index } else { RollbackFrom::Head };
            (self.paths_under(&id), from)
        } else {
            let paths = match file {
                Some(file) => vec![file.to_owned()],
                None if self.last_selection.is_some() => self.selected_paths(),
                None => self.action_paths(None),
            };
            (paths, RollbackFrom::Head)
        };
        let files = paths.into_iter().map(|p| {
            let kind = self.kinds.get(&p).copied().unwrap_or(StatusKind::Modified);
            (p, kind)
        });
        rollback_dialog::rollback(self.model.clone(), files.collect(), from, window, cx);
    }
}

/// The context menu of a changelist node.
fn changelist_menu(
    menu: gpui_kit::component::menu::PopupMenu,
    entity: &Entity<CommitView>,
    list: String,
) -> gpui_kit::component::menu::PopupMenu {
    let is_default = list == changelists::DEFAULT_NAME;
    let (new, active, edit, delete) = (entity.clone(), entity.clone(), entity.clone(), entity.clone());
    let (active_list, edit_list, delete_list) = (list.clone(), list.clone(), list.clone());
    menu.item(PopupMenuItem::new("New Changelist…").on_click(move |_, window, cx| {
        new.update(cx, |this, cx| this.new_changelist(None, window, cx))
    }))
    .item(PopupMenuItem::new("Set Active Changelist").on_click(move |_, window, cx| {
        let name = active_list.clone();
        active.update(cx, |this, cx| this.set_active_changelist(name, window, cx))
    }))
    .item(PopupMenuItem::new("Edit Changelist…").on_click(move |_, window, cx| {
        let name = edit_list.clone();
        edit.update(cx, |this, cx| this.changelist_dialog(Some(name), None, window, cx))
    }))
    .item(PopupMenuItem::new("Delete Changelist").disabled(is_default).on_click(move |_, _, cx| {
        let name = delete_list.clone();
        delete.update(cx, |this, cx| this.update_changelists(cx, |lists| lists.remove(&name)))
    }))
}

impl CommitView {
    /// Refresh, Rollback, Diff, Shelve, Stash, Update, View Options, Expand /
    /// Collapse, and Stage / Unstage in staging mode.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let staging = self.staging;
        let by_directory = Settings::get(cx).commit_group_by_directory;
        h_flex()
            .h(px(crate::ui::common::toolbar_height()))
            .px_1()
            .gap_0p5()
            .border_b_1()
            .border_color(palette.border)
            .child(tool_button("commit-refresh", icons::REFRESH, "Refresh").on_click(cx.listener(
                |this, _, _, cx| this.model.update(cx, |m, cx| m.reload(cx)),
            )))
            .child(
                tool_button("commit-rollback", icons::VCS_REVERT, "Rollback…")
                    .on_click(cx.listener(|this, _, window, cx| this.rollback(None, window, cx))),
            )
            .child(tool_button("commit-diff", icons::VCS_DIFF, "Show Diff").on_click(cx.listener(|this, _, _, cx| this.show_diff(cx))))
            .child(
                tool_button("commit-shelve", icons::VCS_CHANGELIST, "Shelve Changes…")
                    .on_click(cx.listener(|this, _, window, cx| this.shelve(window, cx))),
            )
            .child(
                tool_button("commit-stash", icons::VCS_SHELVE, "Stash Changes…")
                    .on_click(cx.listener(|this, _, window, cx| crate::ui::dialogs::stash(this.model.clone(), window, cx))),
            )
            .child(
                tool_button("commit-update", icons::VCS_UPDATE, crate::ui::keymap::tooltip("Update Project…", "workspace::UpdateProject", cx))
                    .on_click(cx.listener(|this, _, window, cx| crate::ui::dialogs::update_project(this.model.clone(), window, cx))),
            )
            .child(div().w(px(1.)).h(px(16.)).mx_1().bg(palette.border))
            .child(
                Button::new("commit-view-options")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(icons::SHOW))
                    .tooltip("View Options")
                    .dropdown_menu({
                        let entity = cx.entity();
                        let settings = Settings::get(cx);
                        let (by_dir, by_module, by_repo, show_ignored) = (
                            by_directory,
                            settings.commit_group_by_module,
                            settings.commit_group_by_repository,
                            settings.commit_show_ignored,
                        );
                        move |menu, _, _| {
                            let (e1, e2, e3, e4) = (entity.clone(), entity.clone(), entity.clone(), entity.clone());
                            menu.label("Group By")
                                .item(PopupMenuItem::new("Repository").checked(by_repo).on_click(move |_, _, cx| {
                                    Settings::update(cx, |s| s.commit_group_by_repository = !by_repo);
                                    e3.update(cx, |this, cx| this.rebuild(cx));
                                }))
                                .item(PopupMenuItem::new("Module").checked(by_module).on_click(move |_, _, cx| {
                                    Settings::update(cx, |s| s.commit_group_by_module = !by_module);
                                    e4.update(cx, |this, cx| this.rebuild(cx));
                                }))
                                .item(PopupMenuItem::new("Directory").checked(by_dir).on_click(move |_, _, cx| {
                                    Settings::update(cx, |s| s.commit_group_by_directory = !by_dir);
                                    e1.update(cx, |this, cx| this.rebuild(cx));
                                }))
                                .separator()
                                .item(PopupMenuItem::new("Show Ignored Files").checked(show_ignored).on_click(move |_, _, cx| {
                                    Settings::update(cx, |s| s.commit_show_ignored = !show_ignored);
                                    e2.update(cx, |this, cx| this.rebuild(cx));
                                }))
                        }
                    }),
            )
            .child(tool_button("commit-expand", icons::EXPAND_ALL, "Expand All").on_click(cx.listener(|this, _, _, cx| {
                this.expand_all = true;
                this.rebuild(cx);
            })))
            .child(tool_button("commit-collapse", icons::COLLAPSE_ALL, "Collapse All").on_click(cx.listener(|this, _, _, cx| {
                this.expand_all = false;
                this.rebuild(cx);
            })))
            .when(staging, |el| {
                el.child(div().w(px(1.)).h(px(16.)).mx_1().bg(palette.border))
                    .child(
                        tool_button("commit-stage", icons::ADD, "Stage")
                            .on_click(cx.listener(|this, _, _, cx| this.stage_selected(false, cx))),
                    )
                    .child(
                        tool_button("commit-unstage", icons::REMOVE, "Unstage")
                            .on_click(cx.listener(|this, _, _, cx| this.stage_selected(true, cx))),
                    )
            })
    }

    /// The changes tree with its checkboxes, plus the speed search overlay.
    fn render_tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let submodules = self.model.read(cx).submodule_paths().clone();
        let palette = cx.palette().clone();
        let staging = self.staging;
        let by_directory = Settings::get(cx).commit_group_by_directory;
        let included = self.included.clone();
        let counts = self.counts.clone();
        let entity = cx.entity();

        // Per node: the paths under it (for group/dir checkboxes), its color,
        // and whether it is a group or belongs to the Staged tree.
        let paths_by_node = self.node_paths.clone();
        let kinds = self.node_kinds.clone();
        let group_ids: Vec<String> = self.groups.iter().map(|g| g.id.clone()).collect();
        let changelist_of: HashMap<String, String> =
            self.groups.iter().filter_map(|g| g.changelist.clone().map(|c| (g.id.clone(), c))).collect();
        let list_names: Vec<String> = self.changelists.lists.iter().map(|l| l.name.clone()).collect();
        let active_list = self.changelists.active.clone();
        let partial_paths: HashSet<String> =
            if staging { HashSet::new() } else { ExcludedHunks::get(cx).keys().cloned().collect() };

        let tree_palette = palette.clone();
        let repo_branches = self.repo_branches.clone();
        let multi_root = self.repo_branches.len() > 1;
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .key_context(TREE_CONTEXT)
            .on_key_down(cx.listener(Self::on_tree_key))
            .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.search.take().is_some() {
                    cx.notify();
                }
            }))
            .on_action(cx.listener(Self::on_show_diff))
            .on_action(cx.listener(|this, _: &ShowDiffOnEnter, _, cx| this.show_diff(cx)))
            .on_action(cx.listener(Self::on_rollback))
            .on_action(cx.listener(Self::on_add_to_vcs))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_edit_source))
            .on_action(cx.listener(Self::on_move_to_changelist))
            .child(
            tree(&self.tree, {
            let tree_state = self.tree.clone();
            move |ix, entry, _, _, cx| {
                let palette = &tree_palette;
                let item = entry.item();
                let id = item.id.clone();
                let file = CommitView::path_of(&id).map(|(_, p)| p.to_owned());
                let (checked, partial) = match &file {
                    Some(path) => (included.contains(path), false),
                    None => {
                        let paths = paths_by_node.get(&id).map(Vec::as_slice).unwrap_or_default();
                        let n = paths.iter().filter(|p| included.contains(*p)).count();
                        (n > 0 && n == paths.len(), n > 0 && n < paths.len())
                    }
                };
                let color = kinds.get(id.as_ref()).map_or(palette.text, |k| common::status_color(*k, palette));
                let is_group = group_ids.iter().any(|g| g.as_str() == id.as_ref());
                let group_list = changelist_of.get(id.as_ref()).cloned();
                let is_active = group_list.as_deref() == Some(active_list.as_str()) && list_names.len() > 1;
                let in_staged = id.starts_with(STAGED_SCOPE) || id.as_ref() == "grp:staged";
                let in_conflicts = id.starts_with(CONFLICTS_SCOPE) || id.as_ref() == "grp:conflicts";
                let toggle_entity = entity.clone();
                let toggle_id = id.clone();
                let stage_entity = entity.clone();
                let stage_id = id.clone();
                let n = counts.get(&id).copied().unwrap_or(0);
                let (menu_entity, menu_id, menu_file) = (entity.clone(), id.clone(), file.clone());
                // A repository node shows its branch next to its name.
                let repo_branch = id
                    .split_once(':')
                    .and_then(|(_, rest)| rest.strip_prefix(common::REPO_PREFIX))
                    .and_then(|prefix| repo_branches.get(prefix).cloned());
                let (open_entity, is_file) = (entity.clone(), file.is_some());
                ListItem::new(ix)
                    .py_0()
                    .px_1()
                    .h(px(row_height()))
                    // IntelliJ's double click on a file: its diff, with the keyboard in it.
                    .on_click(move |event, _, cx| {
                        if is_file && event.click_count() == 2 {
                            open_entity.update(cx, |this, cx| this.show_diff(cx));
                        }
                    })
                    .child(
                    h_flex()
                        .w_full()
                        .gap_1()
                        .group("commit-row")
                        .pl(px(entry.depth() as f32 * 14.))
                        .text_sm()
                        .child(common::tree_chevron(&tree_state, ix, entry, palette.text_secondary))
                        .when(
                            !staging
                                && !id.starts_with(CONFLICTS_SCOPE)
                                && id.as_ref() != "grp:conflicts"
                                && !id.starts_with(IGNORED_SCOPE)
                                && id.as_ref() != "grp:ignored",
                            |el| {
                            // A click on a folder's box must not also fold the folder.
                            let theme = gpui_kit::component::ActiveTheme::theme(&*cx);
                            let (mark_bg, mark_fg) = (theme.primary, theme.primary_foreground);
                            el.child(
                                div()
                                    .relative()
                                    .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .child(
                                        Checkbox::new(SharedString::from(format!("check-{id}")))
                                            .checked(checked)
                                            .on_change(move |value, _, cx| {
                                                // A partly included node includes everything on click, as in IntelliJ.
                                                let value = partial || *value;
                                                let id = toggle_id.clone();
                                                toggle_entity.update(cx, |this, cx| this.toggle(&id, value, cx));
                                            }),
                                    )
                                    // IntelliJ's three-state box: a dash when only some files are included.
                                    .when(partial, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .rounded(px(3.))
                                                .bg(mark_bg)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(div().w(px(8.)).h(px(2.)).bg(mark_fg)),
                                        )
                                    }),
                            )
                            },
                        )
                        // A multi-root project's repository node: its Log root color, as IntelliJ shows it.
                        // (In place of the folder icon, as IntelliJ draws it.)
                        .when_some(repo_branch.as_ref().filter(|_| multi_root).map(|(_, ix)| *ix), |el, ix| {
                            el.child(div().size(px(14.)).rounded(px(3.)).bg(common::root_color(ix)))
                        })
                        .when(!is_group && !(multi_root && repo_branch.is_some()), |el| {
                            el.child(
                                Icon::new(match &file {
                                    Some(p) if submodules.contains(p.as_str()) => Icon::from(icons::MODULE),
                                    Some(p) => common::file_icon(p),
                                    None if id.split_once(':').is_some_and(|(_, r)| r.starts_with(common::REPO_PREFIX)) => Icon::from(icons::MODULE),
                                    None if id.split_once(':').is_some_and(|(_, r)| r.starts_with(common::MODULE_PREFIX)) => Icon::from(icons::MODULE),
                                    None => Icon::from(icons::FOLDER),
                                })
                                .small()
                                .text_color(palette.text_secondary),
                            )
                        })
                        .child(
                            div()
                                .text_color(color)
                                .when(is_active, |el| el.font_weight(gpui_kit::FontWeight::BOLD))
                                .child(item.label.clone()),
                        )
                        .when_some(file.as_ref().filter(|_| !by_directory).and_then(|f| f.rsplit_once('/')).map(|(dir, _)| dir.to_owned()), |el, dir| {
                            el.child(div().text_xs().text_color(palette.text_secondary).child(dir))
                        })
                        .when(file.as_ref().is_some_and(|f| partial_paths.contains(f)), |el| {
                            el.child(div().text_xs().text_color(palette.text_secondary).child("partially included"))
                        })
                        .when(file.is_none(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(palette.text_secondary)
                                    .child(format!("{n} {}", if n == 1 { "file" } else { "files" })),
                            )
                        })
                        // A repository node's branch, in IntelliJ's grey tag.
                        .when_some(repo_branch, |el, (branch, _)| {
                            el.child(div().px_1().rounded(px(3.)).bg(palette.selection_inactive).text_xs().text_color(palette.text).child(branch))
                        })
                        // Staging mode: a +/- button appears on hover, as in IntelliJ.
                        .when(staging && (n > 0 || file.is_some()) && !in_conflicts, |el| {
                            el.child(div().flex_1()).child(
                                div().opacity(0.).group_hover("commit-row", |s| s.opacity(1.)).child(
                                    tool_button(
                                        SharedString::from(format!("stage-{id}")),
                                        if in_staged { icons::REMOVE } else { icons::ADD },
                                        if in_staged { "Unstage" } else { "Stage" },
                                    )
                                    .on_click(move |_, _, cx| {
                                        let id = stage_id.clone();
                                        stage_entity.update(cx, |this, cx| this.stage_node(&id, cx));
                                    }),
                                ),
                            )
                        })
                        .context_menu(move |menu, window, cx| {
                            menu::commit_menu(menu, &menu_entity, &menu_id, menu_file.clone(), group_list.clone(), window, cx)
                        }),
                )
            }
        })
            .size_full(),
        )
        .when_some(self.search.clone(), |el, q| {
            let found = q.is_empty() || {
                let tree = self.tree.read(cx);
                (0..).map_while(|ix| tree.entry(ix)).any(|e| self.search_matches(&e.item().label))
            };
            el.child(
                h_flex()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(24.))
                    .px_2()
                    .gap_1()
                    .text_sm()
                    .bg(gpui_kit::Hsla { a: 1.0, ..palette.panel })
                    .border_b_1()
                    .border_color(palette.border)
                    .shadow_sm()
                    .child(common::icon(icons::SEARCH).text_color(palette.text_secondary))
                    .child(div().text_color(if found { palette.text } else { palette.status_unversioned }).child(q)),
            )
        })
    }

    /// Amend, the message editor, and the Commit / Commit and Push buttons.
    fn render_commit_area(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let can_commit = self.can_commit(cx);
        let busy = self.model.read(cx).busy().is_some();
        let history_entity = cx.entity();
        // First-line length against Settings › Commit › subject limit.
        let subject_hint = {
            let text = self.message.read(cx).value();
            let len = text.lines().next().unwrap_or_default().chars().count();
            (len > 0).then_some((len, Settings::get(cx).commit_subject_limit))
        };
        v_flex()
            .border_t_1()
            .border_color(palette.border)
            .p_2()
            .gap_2()
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        Checkbox::new("amend")
                            .label("Amend")
                            .checked(self.amend)
                            .on_change(cx.listener(|this, value, window, cx| this.set_amend(*value, window, cx))),
                    )
                    .child(div().flex_1())
                    .when_some(subject_hint, |el, (len, limit)| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(if len > limit { palette.status_conflict } else { palette.text_secondary })
                                .child(format!("{len}/{limit}")),
                        )
                    })
                    .child(
                        Button::new("commit-history")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(icons::HISTORY))
                            .tooltip(crate::ui::keymap::tooltip("Commit Message History", "commit_view::ShowMessageHistory", cx))
                            .dropdown_menu({
                                let entity = history_entity.clone();
                                move |mut menu, _, _| {
                                    let history = crate::settings::message_history();
                                    if history.is_empty() {
                                        return menu.item(PopupMenuItem::new("No recent commit messages").disabled(true));
                                    }
                                    for message in history {
                                        let subject: String = message.lines().next().unwrap_or_default().chars().take(70).collect();
                                        let entity = entity.clone();
                                        menu = menu.item(PopupMenuItem::new(subject).on_click(move |_, window, cx| {
                                            let message = message.clone();
                                            entity.update(cx, |this, cx| this.set_message(message, window, cx))
                                        }));
                                    }
                                    menu.max_h(px(360.))
                                }
                            }),
                    ),
            )
            .child({
                // The commit message uses the editor font with a right margin
                // line at the subject limit, as IntelliJ's commit editor does.
                let mono = gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone();
                let font_size = gpui_kit::rems(0.875).to_pixels(window.rem_size());
                let font = gpui_kit::font(mono.clone());
                let advance = window
                    .text_system()
                    .advance(window.text_system().resolve_font(&font), font_size, 'm')
                    .map(|size| size.width)
                    .unwrap_or(px(7.));
                let margin = px(12.) + advance * Settings::get(cx).commit_subject_limit as f32;
                div()
                    .relative()
                    .overflow_hidden()
                    .font_family(mono)
                    .key_context(crate::ui::spell_overlay::EDITOR_CONTEXT)
                    .on_action(cx.listener(|this, _: &crate::ui::spell_overlay::ShowSpellingFixes, window, cx| {
                        this.spelling.update(cx, |spelling, cx| spelling.show_at_cursor(window, cx))
                    }))
                    .child(Textarea::new(&self.message).h(px(110.)))
                    .when_some(self.commit_error(), |el, error| {
                        el.child(
                            div()
                                .absolute()
                                .bottom(px(6.))
                                .right(px(8.))
                                .px_2()
                                .py_0p5()
                                .rounded(px(4.))
                                .text_xs()
                                .text_color(palette.status_conflict)
                                .bg(gpui_kit::Hsla { a: 1.0, ..palette.panel })
                                .border_1()
                                .border_color(palette.status_conflict)
                                .child(error),
                        )
                    })
                    .child(div().absolute().top(px(4.)).bottom(px(4.)).left(margin).w(px(1.)).bg(palette.border))
                    .child(self.spelling.clone())
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("do-commit")
                            .primary()
                            .small()
                            .label(if self.amend { "Amend Commit" } else { "Commit" })
                            .disabled(!can_commit || busy)
                            .tooltip(crate::ui::keymap::tooltip("Commit", "commit_view::CommitChanges", cx))
                            .on_click(cx.listener(|this, _, window, cx| this.commit(false, window, cx))),
                    )
                    .child(
                        Button::new("do-commit-push")
                            .outline()
                            .small()
                            .label(if self.amend { "Amend Commit and Push…" } else { "Commit and Push…" })
                            .disabled(!can_commit || busy)
                            .tooltip(crate::ui::keymap::tooltip("Commit and Push", "commit_view::CommitAndPush", cx))
                            .on_click(cx.listener(|this, _, window, cx| this.commit(true, window, cx))),
                    )
                    .child(div().flex_1())
                    .child(self.render_options(cx)),
            )
    }
}

impl Render for CommitView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.model.read(cx).unversioned() {
            return crate::ui::vcs_empty_state::commit(&self.model, cx).into_any_element();
        }
        let commit_area = Settings::get(cx).non_modal_commit || self.in_dialog;
        v_flex()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_message_history))
            .on_action(cx.listener(|this, _: &ShelveSilently, _, cx| this.shelve_silently(cx)))
            .on_action(cx.listener(|this, _: &CommitChanges, window, cx| {
                if this.can_commit(cx) && this.model.read(cx).busy().is_none() {
                    this.commit(false, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &CommitAndPush, window, cx| {
                if this.can_commit(cx) && this.model.read(cx).busy().is_none() {
                    this.commit(true, window, cx)
                }
            }))
            .size_full()
            .child(self.render_toolbar(cx))
            .child(self.render_tree(cx))
            .when(commit_area, |el| el.child(self.render_commit_area(window, cx)))
            .into_any_element()
    }
}
