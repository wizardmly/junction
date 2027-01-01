//! Context menus of files and folders in the Project, Commit and Changes
//! tool windows, laid out as IntelliJ's: each item with its shortcut on the
//! right, the same separators, and the shared Git submenu.

use std::cell::RefCell;
use crate::ui::as_icons as icons;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::{
    Icon, WindowExt as _, h_flex,
    input::{Input, InputState},
    menu::{PopupMenu, PopupMenuItem},
};
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, Entity, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::git::StatusKind;
use crate::model::RepoModel;
use crate::theme::ActivePalette as _;
use crate::ui::dialogs;
use crate::ui::file_conflicts;

/// What a menu asks the workspace to do.
pub enum FileAction {
    /// The file's local changes.
    ShowDiff(String),
    OpenFile(String),
    /// The IDE made these files or folders: Git's "Add File to Git".
    Created(Vec<String>),
    /// New › Module…
    NewModule,
    /// New › Vector Asset, asked from this folder (relative).
    NewVectorAsset(String),
    /// Open with the caret at a 0-based line and column.
    OpenAt { path: String, line: u32, col: u32 },
    /// Open in Right Split.
    OpenInSplit(String),
    Annotate(String),
    ShowHistory(String),
    /// Compare with Revision: the file's revisions to pick from.
    CompareWithRevision(String),
    /// Compare with Branch: a branch, tag or revision to type or pick.
    CompareWithBranch(String),
    /// Compare With…: another file picked from disk.
    CompareWithFile(String),
    /// Compare With… on two selected files: the first against the second.
    CompareFiles { path: String, other: PathBuf },
    /// Compare with Clipboard: the clipboard's text against the file.
    CompareWithClipboard(String),
    /// Commit File(s)…: the Commit tool window with only these included.
    CommitFiles(Vec<String>),
    Branches,
    Unstash,
    /// Files were created, renamed or deleted on disk.
    FilesChanged,
    /// A file or folder moved (Rename, Cut and Paste), project-relative paths.
    Moved { from: String, to: String },
    /// Find / Replace in Files scoped to a project-relative folder.
    FindInPath { dir: String, replace: bool },
    /// Local History › Show History… of a file.
    ShowLocalHistory(String),
    /// Local History › Put Label….
    PutLocalHistoryLabel,
    /// Local History › Recent Changes.
    RecentChanges,
    /// Mark Directory As › Excluded (true) / Cancel Exclusion (false).
    SetExcluded { dir: String, excluded: bool },
    /// Repair IDE on File: re-index the files and reload them from disk.
    RepairFiles(Vec<String>),
    /// Override File Type (`Some` language) / Revert File Type Override.
    SetFileType { path: String, language: Option<String> },
    /// Find Usages of a source file: of its class, as IntelliJ's.
    FindUsages(String),
    /// Rename of a resource's file or a class's own file, with their references.
    RefactorRename(String),
    /// Delete after searching for usages of what the files declare.
    SafeDelete(Vec<String>),
    /// Move code to other packages, keeping its references: (from, to).
    MoveCode(Vec<(String, String)>),
    /// Analyze › Inspect Code… on the items (path, is folder) of a scope.
    InspectCode { items: Vec<(String, bool)>, scope: String },
    /// Analyze › Analyze Dependencies… on a scope.
    AnalyzeDependencies { items: Vec<(String, bool)>, scope: String },
    /// Reformat Code / Optimize Imports on the selected files and folders.
    CleanUp { items: Vec<(String, bool)>, clean_up: crate::usecase::clean_up_files::CleanUp },
}

pub type FileActions = Rc<dyn Fn(FileAction, &mut Window, &mut App)>;

/// A menu item with its shortcut on the right, as IntelliJ shows them.
pub fn entry(label: impl Into<SharedString>, shortcut: &'static str) -> PopupMenuItem {
    labeled_entry(label.into(), shortcut_label(shortcut).into())
}

/// Use the active shortcut, already formatted for the current platform.
pub fn action_entry(label: &'static str, action: &str, cx: &App) -> PopupMenuItem {
    let keys = crate::ui::keymap::first_shortcut(action, cx).flatten().unwrap_or_default();
    labeled_entry(label.into(), keys.into())
}

fn labeled_entry(label: SharedString, shortcut: SharedString) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        let palette = cx.palette().clone();
        h_flex()
            .w_full()
            .min_w(px(220.))
            .gap_6()
            .child(div().flex_1().child(label.clone()))
            .when(!shortcut.is_empty(), |el| el.child(div().text_color(palette.text_secondary).child(shortcut.clone())))
    })
}

/// A Windows / Linux shortcut as written in the menus ("Ctrl+Alt+Z"), in the
/// platform's own form: macOS uses IntelliJ's mac keymap symbols (⌥⌘Z).
pub fn shortcut_label(shortcut: &str) -> String {
    if !cfg!(target_os = "macos") || shortcut.is_empty() {
        return shortcut.to_owned();
    }
    // IntelliJ's macOS keymap moves a few shortcuts rather than swapping Ctrl for ⌘.
    let moved = match shortcut {
        "Delete" => Some("⌘⌫"),
        "F4" => Some("⌘↓"),
        "Alt+Shift+M" => Some("⇧⌘M"),
        "Ctrl+F4" => Some("⌘W"),
        "Ctrl+G" => Some("⌘L"),
        "Ctrl+Alt+Left" => Some("⌘["),
        "Ctrl+Alt+Right" => Some("⌘]"),
        "Ctrl+Alt+S" => Some("⌘,"),
        "Alt+`" => Some("⌃V"),
        "Ctrl+N" => Some("⌘O"),
        "Ctrl+Shift+N" => Some("⇧⌘O"),
        "Ctrl+Alt+Shift+N" => Some("⌥⌘O"),
        "Alt+Insert" => Some("⌘N"),
        _ => None,
    };
    if let Some(moved) = moved {
        return moved.to_owned();
    }
    let mut modifiers = String::new();
    let mut key = "";
    for part in shortcut.split('+') {
        match part {
            "Ctrl" => modifiers.push('⌘'),
            "Alt" => modifiers.push('⌥'),
            "Shift" => modifiers.push('⇧'),
            "" => key = "+",
            other => key = other,
        }
    }
    // macOS orders modifiers ⌃⌥⇧⌘.
    let mut ordered: Vec<char> = modifiers.chars().collect();
    ordered.sort_by_key(|c| "⌃⌥⇧⌘".chars().position(|m| m == *c));
    ordered.into_iter().collect::<String>() + key
}

/// A submenu whose items this client has no counterpart for (Analyze,
/// Refactor, Bookmarks, …): kept so the menu reads as IntelliJ's.
pub fn stub_submenu(
    menu: PopupMenu,
    label: &'static str,
    items: &'static [(&'static str, &'static str)],
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    menu.submenu(label, window, cx, move |mut m, _, _| {
        for (label, shortcut) in items {
            m = m.item(entry(*label, shortcut).disabled(true));
        }
        m
    })
}

/// Mark Directory As: Excluded, or Cancel Exclusion on an excluded folder.
/// The source and resource roots come from the Gradle build, as in
/// Android Studio, where marks made here are lost on the next sync.
fn mark_directory_submenu(menu: PopupMenu, target: &ProjectTarget, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let marked = crate::infra::excluded_store::load(&target.root).is_marked(&target.path);
    let (actions, dir) = (target.actions.clone(), target.path.clone());
    menu.submenu("Mark Directory As", window, cx, move |m, _, _| {
        let (actions, dir) = (actions.clone(), dir.clone());
        let m = ["Sources Root", "Test Sources Root", "Resources Root", "Test Resources Root"].iter().fold(m, |m, label| m.item(entry(*label, "").disabled(true)));
        let label = if marked { "Cancel Exclusion" } else { "Excluded" };
        m.item(entry(label, "").icon(Icon::new(icons::EXCLUDE_ROOT)).on_click(move |_, window, cx| actions(FileAction::SetExcluded { dir: dir.clone(), excluded: !marked }, window, cx)))
    })
}

/// Override File Type…, or Revert File Type Override on an overridden file
/// (`path` is project-relative, `root` the project).
pub fn override_file_type_item(menu: PopupMenu, root: &Path, path: &str, actions: FileActions) -> PopupMenu {
    let current = crate::infra::file_type_store::language_of(&root.join(path));
    let path = path.to_owned();
    if current.is_some() {
        return menu.item(entry("Revert File Type Override", "").on_click(move |_, window, cx| actions(FileAction::SetFileType { path: path.clone(), language: None }, window, cx)));
    }
    menu.item(entry("Override File Type", "").on_click(move |_, window, cx| {
        let shown = crate::ui::file_editor::language_for(&path);
        let (path, actions) = (path.clone(), actions.clone());
        override_file_type_dialog(&path.clone(), shown, Rc::new(move |language, window, cx| actions(FileAction::SetFileType { path: path.clone(), language: Some(language) }, window, cx)), window, cx)
    }))
}

/// IntelliJ's "Override File Type for 'name'" chooser: the file types, the
/// one the file opens as now selected; a click picks one.
fn override_file_type_dialog(path: &str, shown: &str, on_pick: Rc<dyn Fn(String, &mut Window, &mut App)>, window: &mut Window, cx: &mut App) {
    use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};
    let name = path.rsplit('/').next().unwrap_or(path).to_owned();
    let shown = shown.to_owned();
    window.open_dialog(cx, move |dialog, _, cx| {
        let palette = cx.palette().clone();
        let rows = crate::domain::file_type_overrides::FILE_TYPES.iter().enumerate().map(|(ix, (label, language))| {
            let selected = *language == shown;
            let on_pick = on_pick.clone();
            h_flex()
                .id(("file-type", ix))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_sm()
                .cursor_pointer()
                .when(selected, |el| el.bg(palette.selection))
                .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
                .child(*label)
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    on_pick(language.to_string(), window, cx)
                })
        });
        dialog
            .title(format!("Override File Type for '{name}'"))
            .w(px(360.))
            .child(gpui_kit::component::v_flex().id("file-types").max_h(px(420.)).overflow_y_scroll().children(rows))
    });
}

/// Local History: the history of a file or folder, the project's, Recent
/// Changes, and Put Label….
pub fn local_history_submenu(menu: PopupMenu, file: Option<String>, actions: FileActions, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    menu.submenu("Local History", window, cx, move |m, _, _| {
        let (show, project, recent, label) = (actions.clone(), actions.clone(), actions.clone(), actions.clone());
        let file = file.clone();
        m.item(entry("Show History…", "").disabled(file.is_none()).on_click(move |_, window, cx| {
            if let Some(file) = file.clone() {
                show(FileAction::ShowLocalHistory(file), window, cx)
            }
        }))
        .item(entry("Show Project History…", "").on_click(move |_, window, cx| project(FileAction::ShowLocalHistory(String::new()), window, cx)))
        .item(entry("Recent Changes", "Alt+Shift+C").on_click(move |_, window, cx| recent(FileAction::RecentChanges, window, cx)))
        .separator()
        .item(entry("Put Label…", "").on_click(move |_, window, cx| label(FileAction::PutLocalHistoryLabel, window, cx)))
    })
}

/// The files a Git submenu acts on.
#[derive(Clone)]
pub struct GitTarget {
    pub model: Entity<RepoModel>,
    /// Repository-relative paths; a folder's files, or one file.
    pub paths: Vec<String>,
    /// The file itself, when one was clicked (not a folder).
    pub file: Option<String>,
    pub actions: FileActions,
}

impl GitTarget {
    fn kinds(&self, cx: &App) -> HashMap<String, StatusKind> {
        self.model.read(cx).project_status().entries.iter().map(|e| (e.path.clone(), e.kind)).collect()
    }
}

pub fn git_submenu(menu: PopupMenu, target: GitTarget, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    if target.model.read(cx).unversioned() {
        return menu;
    }
    menu.submenu("Git", window, cx, move |m, _, cx| git_items(m, &target, cx))
}

fn git_items(menu: PopupMenu, target: &GitTarget, cx: &mut Context<PopupMenu>) -> PopupMenu {
    // IntelliJ's Git actions here work on the clicked file's repository.
    // A folder acts in the repository that holds the folder itself.
    if let Some(path) = target.file.clone().or_else(|| common_dir(&target.paths)) {
        target.model.update(cx, |m, cx| {
            m.focus_path(&path, cx);
        });
    }
    let kinds = target.kinds(cx);
    let changed: Vec<String> = target.paths.iter().filter(|p| kinds.get(*p).is_some_and(|k| *k != StatusKind::Unversioned)).cloned().collect();
    let unversioned: Vec<String> = target.paths.iter().filter(|p| kinds.get(*p) == Some(&StatusKind::Unversioned)).cloned().collect();
    let file = target.file.clone();
    let file_tracked = file.as_ref().is_some_and(|f| !matches!(kinds.get(f), Some(StatusKind::Unversioned | StatusKind::Added)));
    let file_changed = file.as_ref().is_some_and(|f| kinds.contains_key(f));
    let any_tracked = target.paths.iter().any(|p| kinds.get(p) != Some(&StatusKind::Unversioned));
    let model = target.model.clone();
    let actions = target.actions.clone();
    let act = |action: fn(String) -> FileAction| {
        let (actions, file) = (actions.clone(), file.clone());
        move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
            if let Some(file) = file.clone() {
                actions(action(file), window, cx)
            }
        }
    };
    let dialog = |f: fn(Entity<RepoModel>, &mut Window, &mut App)| {
        let model = model.clone();
        move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| f(model.clone(), window, cx)
    };
    let commit_label = if target.file.is_some() { "Commit File…" } else { "Commit Files…" };
    menu.item(entry(commit_label, "").disabled(changed.is_empty() && unversioned.is_empty()).on_click({
        let (actions, paths) = (actions.clone(), target.paths.clone());
        move |_, window, cx| actions(FileAction::CommitFiles(paths.clone()), window, cx)
    }))
    // Add also marks conflicted files resolved, as in IntelliJ.
    .item(entry("Add", "Ctrl+Alt+A").disabled(unversioned.is_empty() && !target.paths.iter().any(|p| kinds.get(p) == Some(&StatusKind::Conflicted))).on_click({
        let conflicted = target.paths.iter().filter(|p| kinds.get(*p) == Some(&StatusKind::Conflicted)).cloned();
        let (model, paths) = (model.clone(), unversioned.iter().cloned().chain(conflicted).collect::<Vec<_>>());
        move |_, _, cx| add_to_vcs(&model, paths.clone(), cx)
    }))
    .item(entry(".git/info/exclude", "").disabled(unversioned.is_empty()).on_click({
        let (model, paths) = (model.clone(), unversioned.clone());
        move |_, _, cx| ignore(&model, paths.clone(), true, cx)
    }))
    .separator()
    .item(entry("Annotate with Git Blame", "").disabled(!file_tracked).on_click(act(FileAction::Annotate)))
    .item(entry("Show Diff", "").disabled(!file_changed).on_click(act(FileAction::ShowDiff)))
    .item(entry("Compare with Revision…", "").disabled(!file_tracked).on_click(act(FileAction::CompareWithRevision)))
    .item(entry("Compare with Branch…", "").disabled(!file_tracked).on_click(act(FileAction::CompareWithBranch)))
    .item(entry("Show History", "").disabled(!any_tracked).on_click({
        let (actions, path) = (actions.clone(), file.clone().or_else(|| common_dir(&target.paths)));
        move |_, window, cx| {
            if let Some(path) = path.clone() {
                actions(FileAction::ShowHistory(path), window, cx)
            }
        }
    }))
    .item(entry("Show History for Selection", "").disabled(true))
    .separator()
    .item(entry("Rollback…", "Ctrl+Alt+Z").icon(Icon::new(icons::VCS_REVERT)).disabled(changed.is_empty()).on_click({
        let model = model.clone();
        let files: Vec<(String, StatusKind)> = changed.iter().map(|p| (p.clone(), kinds[p])).collect();
        move |_, window, cx| {
            crate::ui::rollback_dialog::rollback(model.clone(), files.clone(), crate::ui::rollback_dialog::RollbackFrom::Head, window, cx)
        }
    }))
    .separator()
    .item(entry("Push…", "Ctrl+Shift+K").on_click(dialog(dialogs::push)))
    .item(entry("Pull…", "").on_click(dialog(crate::ui::remote_dialogs::pull)))
    .item(entry("Fetch", "").on_click({
        let model = model.clone();
        move |_, _, cx| {
            model.update(cx, |m, cx| m.fetch_all(cx))
        }
    }))
    .separator()
    .item(entry("Merge…", "").on_click(dialog(dialogs::merge)))
    .item(entry("Rebase…", "").on_click(dialog(dialogs::rebase)))
    .separator()
    .item(entry("Branches…", "Ctrl+Shift+`").on_click({
        let actions = actions.clone();
        move |_, window, cx| actions(FileAction::Branches, window, cx)
    }))
    .item(entry("New Branch…", "").on_click(dialog(|m, w, cx| dialogs::new_branch(m, "HEAD".into(), w, cx))))
    .item(entry("New Tag…", "").on_click(dialog(|m, w, cx| dialogs::new_tag(m, "HEAD".into(), w, cx))))
    .item(entry("Reset HEAD…", "").on_click(dialog(|m, w, cx| dialogs::reset_to(m, "HEAD".into(), w, cx))))
    .separator()
    .item(entry("Stash Changes…", "").on_click(dialog(dialogs::stash)))
    .item(entry("Unstash Changes…", "").on_click({
        let actions = actions.clone();
        move |_, window, cx| actions(FileAction::Unstash, window, cx)
    }))
    .separator()
    .item(entry("Manage Remotes…", "").on_click(dialog(crate::ui::remote_dialogs::manage_remotes)))
    .item(entry("Clone…", "").on_click(dialog(crate::ui::clone_dialog::clone)))
}

/// The deepest folder holding all `paths`.
fn common_dir(paths: &[String]) -> Option<String> {
    let first = paths.first()?;
    let mut dir: Vec<&str> = first.split('/').collect();
    dir.pop();
    for path in &paths[1..] {
        let parts: Vec<&str> = path.split('/').collect();
        let same = dir.iter().zip(&parts).take_while(|(a, b)| a == b).count();
        dir.truncate(same.min(parts.len().saturating_sub(1)));
    }
    Some(dir.join("/"))
}

pub fn add_to_vcs(model: &Entity<RepoModel>, paths: Vec<String>, cx: &mut App) {
    model.update(cx, |m, cx| {
        m.run_in_roots("Add to VCS", paths, move |repo, paths| {
            let mut args = vec!["add".to_owned(), "--".into()];
            args.extend(paths.iter().cloned());
            repo.run(&args)?;
            Ok(format!("Added {} file{}", paths.len(), if paths.len() == 1 { "" } else { "s" }))
        }, cx)
    });
}

/// Add to .gitignore (the root one) or to .git/info/exclude.
pub fn ignore(model: &Entity<RepoModel>, paths: Vec<String>, exclude: bool, cx: &mut App) {
    // Each root's own .gitignore (or exclude file), with its own paths.
    model.update(cx, |m, cx| {
        m.run_in_roots("Ignore", paths, move |repo, paths| {
            let file = if exclude { repo.git_dir().join("info").join("exclude") } else { repo.root().join(".gitignore") };
            crate::git::status::append_ignore(&file, &paths)?;
            Ok(format!("Ignored {} file{}", paths.len(), if paths.len() == 1 { "" } else { "s" }))
        }, cx)
    });
}

/// Delete…: asks first, then removes the files (and folders) from disk.
pub fn delete_files(root: PathBuf, paths: Vec<String>, actions: FileActions, window: &mut Window, cx: &mut App) {
    if paths.is_empty() {
        return;
    }
    let message = match paths.as_slice() {
        [one] => format!("Delete \u{201c}{one}\u{201d}?"),
        many => format!("Delete {} files?", many.len()),
    };
    let window_handle = window.window_handle();
    // What may be used elsewhere: folders, code and resources.
    let searchable = paths.iter().any(|p| root.join(p).is_dir() || p.ends_with(".kt") || p.ends_with(".java") || crate::domain::android_resources::file_resource(p).is_some());
    if !searchable {
        return dialogs::confirm("Delete", message, "Delete", move |cx| {
            let (root, paths, actions) = (root.clone(), paths.clone(), actions.clone());
            // The dialog's OK runs while its window is being updated; go on once that's done.
            cx.defer(move |cx| {
                window_handle.update(cx, |_, window, cx| delete_now(&root, &paths, &actions, window, cx)).ok();
            });
        }, window, cx);
    }
    // IntelliJ's Delete dialog: "Safe delete (with usage search)", remembered.
    let safe = Rc::new(std::cell::Cell::new(crate::settings::Settings::get(cx).diff.safe_delete_when_delete));
    window.open_dialog(cx, move |dialog, _, _| {
        let (toggle, chosen) = (safe.clone(), safe.clone());
        let (root, paths, actions) = (root.clone(), paths.clone(), actions.clone());
        let checkbox = gpui_kit::component::checkbox::Checkbox::new("safe-delete").label("Safe delete (with usage search)").checked(safe.get()).on_click(move |checked: &bool, window, _| {
            toggle.set(*checked);
            window.refresh();
        });
        dialog
            .title("Delete")
            .w(px(420.))
            .child(gpui_kit::component::v_flex().gap_3().child(gpui_kit::div().text_sm().child(message.clone())).child(checkbox))
            .footer(dialogs::footer("Delete"))
            .on_ok(move |_, _, cx| {
                let search = chosen.get();
                if crate::settings::Settings::get(cx).diff.safe_delete_when_delete != search {
                    crate::settings::Settings::update(cx, |s| s.diff.safe_delete_when_delete = search);
                }
                let (root, paths, actions) = (root.clone(), paths.clone(), actions.clone());
                cx.defer(move |cx| {
                    window_handle
                        .update(cx, |_, window, cx| {
                            if search {
                                actions(FileAction::SafeDelete(paths), window, cx)
                            } else {
                                delete_now(&root, &paths, &actions, window, cx)
                            }
                        })
                        .ok();
                });
                true
            })
    });
}

pub fn delete_now(root: &Path, paths: &[String], actions: &FileActions, window: &mut Window, cx: &mut App) {
    remove(root, paths);
    actions(FileAction::FilesChanged, window, cx);
}

/// Removes files and folders from the disk.
pub fn remove(root: &Path, paths: &[String]) {
    for path in paths {
        let full = root.join(path);
        let _ = if full.is_dir() { std::fs::remove_dir_all(&full) } else { std::fs::remove_file(&full) };
    }
}

/// A one-field dialog (New File, New Directory, Rename).
pub fn prompt_name(title: String, initial: String, ok_label: &'static str, on_ok: impl Fn(String, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let name = cx.new(|cx| InputState::new(window, cx).default_value(initial));
    let focus = name.clone();
    let on_ok = Rc::new(on_ok);
    window.open_dialog(cx, move |dialog, _, _| {
        let (name, on_ok) = (name.clone(), on_ok.clone());
        dialog.title(title.clone()).w(px(400.)).child(Input::new(&name)).footer(dialogs::footer(ok_label)).on_ok(move |_, window, cx| {
            let value = name.read(cx).value().trim().to_owned();
            if value.is_empty() {
                return false;
            }
            on_ok(value, window, cx);
            true
        })
    });
    dialogs::focus_input(&focus, window, cx);
}

/// Cut / Copy in the Project view: absolute paths, and whether they move.
pub type FileClipboard = Rc<RefCell<Option<(Vec<PathBuf>, bool)>>>;

/// The target of a Project view menu.
#[derive(Clone)]
pub struct ProjectTarget {
    pub model: Entity<RepoModel>,
    pub root: PathBuf,
    /// Repository-relative; empty for the root folder.
    pub path: String,
    pub is_dir: bool,
    /// Files under a folder (for Git, Create Gist); with several items
    /// selected, the files of all of them.
    pub files: Vec<String>,
    /// Every selected item, (path, is folder), the clicked one included:
    /// what Cut, Copy, Delete and Git act on, as in IntelliJ.
    pub items: Vec<(String, bool)>,
    pub actions: FileActions,
    pub clipboard: FileClipboard,
}

impl ProjectTarget {
    fn full(&self) -> PathBuf {
        if self.path.is_empty() { self.root.clone() } else { self.root.join(&self.path) }
    }

    /// The project folder or a Gradle module's: Open Module Settings.
    fn is_module(&self) -> bool {
        self.is_dir && !self.multi() && (self.path.is_empty() || ["build.gradle", "build.gradle.kts"].iter().any(|f| self.full().join(f).is_file()))
    }

    /// The folder New and Paste put things in.
    fn folder(&self) -> PathBuf {
        let full = self.full();
        if self.is_dir { full } else { full.parent().map(Path::to_path_buf).unwrap_or(full) }
    }

    fn name(&self) -> String {
        self.full().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// More than one item is selected.
    fn multi(&self) -> bool {
        self.items.len() > 1
    }

    fn item_full(&self, path: &str) -> PathBuf {
        if path.is_empty() { self.root.clone() } else { self.root.join(path) }
    }

    /// The selected items on disk.
    fn fulls(&self) -> Vec<PathBuf> {
        self.items.iter().map(|(p, _)| self.item_full(p)).collect()
    }

    /// The selected items that can be cut or deleted (not the project root).
    fn removable(&self) -> Vec<String> {
        self.items.iter().map(|(p, _)| p.clone()).filter(|p| !p.is_empty()).collect()
    }

    /// The selected items' absolute paths, one per line (the system clipboard).
    fn fulls_text(&self) -> String {
        self.fulls().iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n")
    }

    /// Cut / Copy: the selected items (Cut leaves the project root out).
    fn put_on_clipboard(&self, cut: bool, cx: &mut App) {
        let fulls: Vec<PathBuf> = if cut { self.removable().iter().map(|p| self.item_full(p)).collect() } else { self.fulls() };
        if fulls.is_empty() {
            return;
        }
        let text = fulls.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
        *self.clipboard.borrow_mut() = Some((fulls, cut));
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    /// Two files selected: Compare With… compares them with each other.
    fn file_pair(&self) -> Option<(String, String)> {
        match self.items.as_slice() {
            [(a, false), (b, false)] => Some((a.clone(), b.clone())),
            _ => None,
        }
    }

    fn compare(&self, window: &mut Window, cx: &mut App) {
        match self.file_pair() {
            Some((a, b)) => {
                // The clicked file on the left, the other one on the right.
                let (path, other) = if b == self.path { (b, a) } else { (a, b) };
                let other = self.item_full(&other);
                (self.actions)(FileAction::CompareFiles { path, other }, window, cx)
            }
            None => (self.actions)(FileAction::CompareWithFile(self.path.clone()), window, cx),
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) const EXPLORER: &str = "Explorer";
#[cfg(target_os = "macos")]
pub(crate) const EXPLORER: &str = "Finder";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(crate) const EXPLORER: &str = "Files";

/// Run / Debug 'Tests in …' for a folder of tests (a package, a test
/// source set, a module), Run / Debug 'ExampleTest' for a test file, as
/// Android Studio's context run configurations; nothing elsewhere.
fn run_tests_items(menu: PopupMenu, target: &ProjectTarget, cx: &App) -> PopupMenu {
    use crate::domain::testing;
    use crate::ui::{debug_service::DebugService, test_service::TestService};
    if target.multi() {
        return menu;
    }
    let full = target.full();
    if target.is_dir {
        let Some((build_root, module, request)) = TestService::folder_tests(&full, cx) else { return menu };
        let name = request.name.clone();
        let debug = (build_root.clone(), module.clone(), request.clone());
        let mut covered = request.clone();
        covered.coverage = true;
        let cover = (build_root.clone(), module.clone(), covered);
        let unit = request.kind == testing::TestKind::Unit;
        return menu
            .item(entry(format!("Run '{name}'"), "Ctrl+Shift+F10").icon(Icon::new(icons::RUN)).on_click(move |_, _, cx| {
                let (build_root, module, request) = (build_root.clone(), module.clone(), request.clone());
                TestService::global(cx).update(cx, |s, cx| s.run_folder(build_root, module, request, None, cx));
            }))
            .item(entry(format!("Debug '{name}'"), "").icon(Icon::new(icons::DEBUG)).on_click(move |_, _, cx| {
                let (build_root, module, request) = debug.clone();
                DebugService::global(cx).update(cx, |s, cx| s.debug_folder(build_root, module, request, cx));
            }))
            .when(unit, |menu| {
                menu.item(entry(format!("Run '{name}' with Coverage"), "").icon(Icon::new(icons::RUN_WITH_COVERAGE)).on_click(move |_, _, cx| {
                    let (build_root, module, request) = cover.clone();
                    TestService::global(cx).update(cx, |s, cx| s.run_folder(build_root, module, request, None, cx));
                }))
            })
            .separator();
    }
    if testing::test_kind(&full.to_string_lossy()).is_none() || !matches!(full.extension().and_then(|e| e.to_str()), Some("kt" | "java")) {
        return menu;
    }
    let Ok(text) = std::fs::read_to_string(&full) else { return menu };
    let marks = testing::find_tests(&text);
    let Some(mark) = marks.iter().find(|m| m.method.is_none()).cloned() else { return menu };
    let name = mark.name();
    let unit = testing::test_kind(&full.to_string_lossy()) == Some(testing::TestKind::Unit);
    let cover = (full.clone(), marks.clone(), mark.clone());
    let (run, debug) = ((full.clone(), marks.clone(), mark.clone()), (full, marks, mark));
    menu.item(entry(format!("Run '{name}'"), "Ctrl+Shift+F10").icon(Icon::new(icons::RUN)).on_click(move |_, _, cx| {
        let (path, marks, mark) = run.clone();
        TestService::global(cx).update(cx, |s, cx| s.run_mark(path, marks, &mark, None, cx));
    }))
    .item(entry(format!("Debug '{name}'"), "").icon(Icon::new(icons::DEBUG)).on_click(move |_, _, cx| {
        let (path, marks, mark) = debug.clone();
        DebugService::global(cx).update(cx, |s, cx| s.debug_test(path, marks, &mark, cx));
    }))
    .when(unit, |menu| {
        menu.item(entry(format!("Run '{name}' with Coverage"), "").icon(Icon::new(icons::RUN_WITH_COVERAGE)).on_click(move |_, _, cx| {
            let (path, marks, mark) = cover.clone();
            TestService::global(cx).update(cx, |s, cx| s.cover_mark(path, marks, &mark, cx));
        }))
    })
    .separator()
}

/// Project view: right-click on a file or a folder.
pub fn project_menu(menu: PopupMenu, target: ProjectTarget, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let is_dir = target.is_dir;
    let t = target.clone();
    let menu = menu.submenu("New", window, cx, move |m, _, _| new_menu(m, &t));
    let has_clipboard = target.clipboard.borrow().is_some();
    let (t_cut, t_copy, t_paste) = (target.clone(), target.clone(), target.clone());
    let t = target.clone();
    let menu = menu
        .separator()
        .item(entry("Cut", "Ctrl+X").icon(Icon::new(icons::CUT)).disabled(target.removable().is_empty()).on_click(move |_, _, cx| t_cut.put_on_clipboard(true, cx)))
        .item(entry("Copy", "Ctrl+C").icon(Icon::new(icons::COPY)).on_click(move |_, _, cx| t_copy.put_on_clipboard(false, cx)))
        .item(entry("Copy Path/Reference…", "").on_click(move |_, window, cx| {
            let paths: Vec<String> = t.items.iter().map(|(p, _)| p.clone()).collect();
            let at = window.mouse_position();
            crate::ui::copy_path::open_for(&t.model, paths, None, Some(at), window, cx);
        }))
        .item(entry("Paste", "Ctrl+V").icon(Icon::new(icons::PASTE)).disabled(!has_clipboard).on_click(move |_, window, cx| paste(&t_paste, window, cx)))
        .separator()
        .item(entry("Find Usages", "Alt+F7").disabled(is_dir || target.multi() || !(target.path.ends_with(".java") || target.path.ends_with(".kt"))).on_click({
            let t = target.clone();
            move |_, window, cx| (t.actions)(FileAction::FindUsages(t.path.clone()), window, cx)
        }))
        .when(is_dir, |m| {
            let (t_find, t_replace) = (target.clone(), target.clone());
            m.item(entry("Find in Files…", "Ctrl+Shift+F").on_click(move |_, window, cx| {
                (t_find.actions)(FileAction::FindInPath { dir: t_find.path.clone(), replace: false }, window, cx)
            }))
            .item(entry("Replace in Files…", "Ctrl+Shift+R").on_click(move |_, window, cx| {
                (t_replace.actions)(FileAction::FindInPath { dir: t_replace.path.clone(), replace: true }, window, cx)
            }))
        });
    let menu = analyze_submenu(menu, &target, window, cx);
    let t_rename = target.clone();
    let menu = menu
        .separator()
        .item(entry("Rename…", "Shift+F6").disabled(target.path.is_empty() || target.multi()).on_click(move |_, window, cx| rename(&t_rename, window, cx)));
    let t = target.clone();
    let menu = menu.submenu("Refactor", window, cx, move |m, _, _| {
        let (t_rename, t_delete) = (t.clone(), t.clone());
        m.item(entry("Rename…", "Shift+F6").disabled(t.path.is_empty() || t.multi()).on_click(move |_, window, cx| rename(&t_rename, window, cx)))
            .item(entry("Move…", "F6").disabled(t.removable().is_empty()).on_click({
                let t = t.clone();
                move |_, window, cx| move_or_copy(&t, false, window, cx)
            }))
            .item(entry("Copy…", "F5").on_click({
                let t = t.clone();
                move |_, window, cx| move_or_copy(&t, true, window, cx)
            }))
            .item(entry("Safe Delete…", "Alt+Delete").disabled(t.removable().is_empty()).on_click(move |_, window, cx| {
                delete_files(t_delete.root.clone(), t_delete.removable(), t_delete.actions.clone(), window, cx)
            }))
    });
    let menu = if is_dir || target.multi() {
        stub_submenu(menu.separator(), "Bookmarks", &[("Add Bookmark", "F11"), ("Add Mnemonic Bookmark…", "Ctrl+F11"), ("Show All Bookmarks", "Shift+F11")], window, cx)
    } else {
        bookmarks_submenu(menu.separator(), target.full().to_string_lossy().into_owned(), window, cx)
    };
    let t_delete = target.clone();
    let menu = menu
        .separator()
        .item(entry("Reformat Code", "Ctrl+Alt+L").icon(Icon::new(icons::FILE_TEXT)).on_click({
            let t = target.clone();
            move |_, window, cx| clean_up(&t, crate::usecase::clean_up_files::CleanUp::Reformat, window, cx)
        }))
        .item(entry("Optimize Imports", "Ctrl+Alt+O").on_click({
            let t = target.clone();
            move |_, window, cx| clean_up(&t, crate::usecase::clean_up_files::CleanUp::OptimizeImports, window, cx)
        }))
        .when(!target.removable().is_empty(), |m| {
            m.item(entry("Delete…", "Delete").on_click(move |_, window, cx| {
                delete_files(t_delete.root.clone(), t_delete.removable(), t_delete.actions.clone(), window, cx)
            }))
        })
        .when(!is_dir && !target.multi(), |m| override_file_type_item(m, &target.root, &target.path, target.actions.clone()))
        .separator();
    let menu = run_tests_items(menu, &target, cx);
    let t_split = target.clone();
    let menu = menu.when(!is_dir, |m| {
        m.item(entry("Open in Right Split", "Shift+Enter").icon(Icon::new(icons::SPLIT_VERTICALLY)).on_click(move |_, window, cx| {
            (t_split.actions)(FileAction::OpenInSplit(t_split.path.clone()), window, cx)
        }))
    });
    let menu = open_in_submenu(menu, target.full(), is_dir, window, cx);
    let menu = local_history_submenu(menu.separator(), (!target.multi()).then(|| target.path.clone()), target.actions.clone(), window, cx);
    let git = GitTarget {
        model: target.model.clone(),
        paths: if is_dir || target.multi() { target.files.clone() } else { vec![target.path.clone()] },
        file: (!is_dir && !target.multi()).then(|| target.path.clone()),
        actions: target.actions.clone(),
    };
    let menu = git_submenu(menu, git, window, cx);
    let (t_reload, t_compare, t_clip, t_gist, t_deps) = (target.clone(), target.clone(), target.clone(), target.clone(), target.clone());
    let t_repair = target.clone();
    let menu = menu.item(entry("Repair IDE on File", "").on_click(move |_, window, cx| {
            let files = if t_repair.is_dir || t_repair.multi() { t_repair.files.clone() } else { vec![t_repair.path.clone()] };
            (t_repair.actions)(FileAction::RepairFiles(files), window, cx)
        }))
        .item(entry("Reload from Disk", "").icon(Icon::new(icons::REFRESH)).on_click(move |_, window, cx| {
            (t_reload.actions)(FileAction::FilesChanged, window, cx)
        }))
        .separator()
        .item(entry("Compare With…", "Ctrl+D").icon(Icon::new(icons::VCS_DIFF)).disabled(if target.multi() { target.file_pair().is_none() } else { is_dir }).on_click(move |_, window, cx| {
            t_compare.compare(window, cx)
        }))
        .when(!is_dir && !target.multi(), |m| {
            m.item(entry("Compare with Clipboard", "").icon(Icon::new(icons::PASTE)).on_click(move |_, window, cx| {
                (t_clip.actions)(FileAction::CompareWithClipboard(t_clip.path.clone()), window, cx)
            }))
        })
        .when(target.is_module(), |m| m.item(entry("Open Module Settings", "F4").on_click(|_, window, cx| window.dispatch_action(Box::new(crate::ui::workspace::ProjectStructure), cx))))
        .separator();
    let menu = if is_dir && !target.multi() && !target.path.is_empty() {
        mark_directory_submenu(menu, &target, window, cx)
    } else {
        menu
    };
    menu.item(entry("Create Gist…", "").on_click(move |_, window, cx| {
            let paths = if t_gist.is_dir || t_gist.multi() { t_gist.files.clone() } else { vec![t_gist.path.clone()] };
            let files: Vec<(String, String)> = paths
                .iter()
                .take(30)
                .filter_map(|p| Some((p.rsplit('/').next().unwrap_or(p).to_owned(), std::fs::read_to_string(t_gist.root.join(p)).ok()?)))
                .collect();
            crate::ui::github_dialogs::create_gist(t_gist.model.clone(), files, window, cx)
        }))
        .when(is_dir, |m| {
            m.item(entry("Analyze Dependencies…", "").on_click(move |_, window, cx| {
                let actions = t_deps.actions.clone();
                scope_dialog("Specify Dependency Analysis Scope", "Analyze", &t_deps, Rc::new(move |items, scope, window, cx| actions(FileAction::AnalyzeDependencies { items, scope }, window, cx)), window, cx)
            }))
        })
}

/// Open In: the file manager, a terminal in the folder, the system's app for the file.
pub fn open_in_submenu(menu: PopupMenu, full: PathBuf, is_dir: bool, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    menu.submenu("Open In", window, cx, move |m, _, _| {
        let (explorer, app) = (full.clone(), full.clone());
        let folder = if is_dir { full.clone() } else { full.parent().map(Path::to_path_buf).unwrap_or_else(|| full.clone()) };
        m.item(entry(EXPLORER, "").on_click(move |_, _, cx| reveal(&explorer, cx)))
            .item(entry("Terminal", "").on_click(move |_, _, _| open_terminal(&folder)))
            .when(!is_dir, |m| m.item(entry("Associated Application", "").on_click(move |_, _, cx| open_with_system(&app, cx))))
    })
}

/// Bookmarks on a file itself (the Project view, an editor tab), as IntelliJ's.
pub fn bookmarks_submenu(menu: PopupMenu, file: String, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    menu.submenu("Bookmarks", window, cx, move |m, _, cx| {
        let current = crate::bookmarks::Bookmarks::get(cx).at(&file, None).cloned();
        let (f1, f2) = (file.clone(), file.clone());
        let name = Path::new(&file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        m.item(entry(if current.is_some() { "Remove Bookmark" } else { "Add Bookmark" }, "F11").on_click(move |_, _, cx| {
            crate::bookmarks::Bookmarks::update(cx, |b| b.toggle(&f1, None, ""));
        }))
        .item(entry(if current.as_ref().is_some_and(|b| b.mnemonic.is_some()) { "Edit Mnemonic…" } else { "Add Mnemonic Bookmark…" }, "Ctrl+F11").on_click(
            move |_, window, cx| crate::ui::bookmark_dialog::choose_mnemonic(f2.clone(), None, name.clone(), window, cx),
        ))
        .item(entry("Show All Bookmarks", "Shift+F11").on_click(|_, window, cx| window.dispatch_action(Box::new(crate::ui::workspace::ShowBookmarks), cx)))
    })
}

/// The New menu of `target`'s folder: the templates it offers, File and
/// Directory.
pub fn new_menu(mut menu: PopupMenu, target: &ProjectTarget) -> PopupMenu {
    use crate::domain::new_file::NewKind;
    let folder = target.folder();
    let relative = folder.strip_prefix(&target.root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let offered = crate::domain::new_file::offered(&relative);
    for &kind in &offered {
        let icon = match kind {
            NewKind::Kotlin => crate::ui::as_icons::KOTLIN,
            NewKind::Java => crate::ui::as_icons::CLASS,
            _ => crate::ui::as_icons::FILE_XML,
        };
        let target = target.clone();
        menu = menu.item(entry(kind.label(), "").icon(Icon::new(icon)).on_click(move |_, window, cx| new_from_template(&target, kind, window, cx)));
    }
    let (file, dir) = (target.clone(), target.clone());
    if target.is_module() {
        let actions = target.actions.clone();
        menu = menu.item(entry("Module…", "").icon(Icon::new(icons::FOLDER)).on_click(move |_, window, cx| actions(FileAction::NewModule, window, cx)));
    }
    if target.is_module() || relative.split('/').any(|part| part == "res") {
        let (actions, folder) = (target.actions.clone(), relative.clone());
        menu = menu.item(entry("Vector Asset", "").icon(Icon::new(crate::ui::as_icons::FILE_XML)).on_click(move |_, window, cx| actions(FileAction::NewVectorAsset(folder.clone()), window, cx)));
    }
    menu.when(!offered.is_empty() || target.is_module(), |m| m.separator())
        .item(entry("File", "").icon(Icon::new(icons::FILE_TEXT)).on_click(move |_, window, cx| new_entry(&file, false, window, cx)))
        .item(entry("Directory", "").icon(Icon::new(icons::FOLDER)).on_click(move |_, window, cx| new_entry(&dir, true, window, cx)))
}

fn new_from_template(target: &ProjectTarget, kind: crate::domain::new_file::NewKind, window: &mut Window, cx: &mut App) {
    let folder = target.folder();
    let (root, actions) = (target.root.clone(), target.actions.clone());
    let relative = folder.strip_prefix(&root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    crate::ui::new_file_dialog::open(kind, folder, relative, move |path, caret, window, cx| {
        actions(FileAction::FilesChanged, window, cx);
        let Ok(relative) = path.strip_prefix(&root) else { return };
        let path = relative.to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
        let (line, col) = crate::index::nav::position(&text, caret);
        actions(FileAction::OpenAt { path: path.clone(), line, col }, window, cx);
        actions(FileAction::Created(vec![path]), window, cx);
    }, window, cx);
}

pub fn new_entry(target: &ProjectTarget, directory: bool, window: &mut Window, cx: &mut App) {
    let folder = target.folder();
    let (root, actions) = (target.root.clone(), target.actions.clone());
    let title = if directory { "New Directory" } else { "New File" };
    prompt_name(title.into(), String::new(), "OK", move |name, window, cx| {
        let path = folder.join(&name);
        let new = !directory && !path.exists();
        if directory {
            let _ = std::fs::create_dir_all(&path);
        } else {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if !path.exists() {
                let _ = std::fs::write(&path, "");
            }
        }
        actions(FileAction::FilesChanged, window, cx);
        if !directory {
            if let Ok(relative) = path.strip_prefix(&root) {
                let relative = relative.to_string_lossy().replace('\\', "/");
                actions(FileAction::OpenFile(relative.clone()), window, cx);
                if new {
                    actions(FileAction::Created(vec![relative]), window, cx);
                }
            }
        }
    }, window, cx);
}

pub fn rename(target: &ProjectTarget, window: &mut Window, cx: &mut App) {
    // A package's folder, a resource's file and a class's own file are
    // renamed as what they are, with their references (Android Studio's
    // refactorings).
    let refactored = if target.is_dir {
        crate::domain::rename::package_of(&target.path).is_some() && target.files.iter().any(|f| f.ends_with(".kt") || f.ends_with(".java"))
    } else {
        crate::domain::android_resources::file_resource(&target.path).is_some()
            || std::fs::read_to_string(target.root.join(&target.path)).is_ok_and(|text| crate::index::file_rename::class_named_after_file(&target.path, &text).is_some())
    };
    if refactored {
        return (target.actions)(FileAction::RefactorRename(target.path.clone()), window, cx);
    }
    let (root, path, actions, model) = (target.root.clone(), target.path.clone(), target.actions.clone(), target.model.clone());
    let title = if target.is_dir { "Rename Directory" } else { "Rename File" };
    prompt_name(title.into(), target.name(), "Refactor", move |name, window, cx| {
        let from = root.join(&path);
        let Some(to) = from.parent().map(|p| p.join(&name)) else { return };
        if to == from || to.exists() {
            return;
        }
        // The repository holding the path (a nested root), with its own path.
        let routed = model.read(cx).route(&path);
        match &routed {
            Some((repo, own)) => crate::git::ops::rename_path(Some(repo), own, &from, &to),
            None => crate::git::ops::rename_path(model.read(cx).repository(), &path, &from, &to),
        }
        let renamed = std::path::Path::new(&path).with_file_name(&name).to_string_lossy().replace('\\', "/");
        actions(FileAction::Moved { from: path.clone(), to: renamed }, window, cx);
    }, window, cx);
}

/// The Project view's keyboard shortcuts for the menu's items (the ones the
/// menu shows on the right), on the selected row: what to run, if the key is one.
/// (Run it outside the view's own update, as a menu click is.)
pub fn project_shortcut(target: &ProjectTarget, keystroke: &gpui_kit::Keystroke) -> Option<Box<dyn FnOnce(&mut Window, &mut App)>> {
    let m = keystroke.modifiers;
    let ctrl = m.control || m.platform;
    let root = target.path.is_empty();
    let removable = !target.removable().is_empty();
    let t = target.clone();
    let full = target.fulls_text();
    let run: Box<dyn FnOnce(&mut Window, &mut App)> = match (ctrl, m.alt, m.shift, keystroke.key.as_str()) {
        (true, false, false, "x") if removable => Box::new(move |_, cx| t.put_on_clipboard(true, cx)),
        (true, false, false, "c") => Box::new(move |_, cx| t.put_on_clipboard(false, cx)),
        (true, false, false, "v") if target.clipboard.borrow().is_some() => Box::new(move |window, cx| paste(&t, window, cx)),
        (true, false, true, "c") => Box::new(move |_, cx| cx.write_to_clipboard(ClipboardItem::new_string(full))),
        (false, false, true, "f6") if !root && !target.multi() => Box::new(move |window, cx| rename(&t, window, cx)),
        (false, false, false, "f6") if removable => Box::new(move |window, cx| move_or_copy(&t, false, window, cx)),
        (false, false, false, "f5") => Box::new(move |window, cx| move_or_copy(&t, true, window, cx)),
        (false, true, false, "f7") if !target.is_dir && !target.multi() => Box::new(move |window, cx| (t.actions)(FileAction::FindUsages(t.path.clone()), window, cx)),
        (true, true, false, "l" | "o") => {
            let kind = if keystroke.key == "l" { crate::usecase::clean_up_files::CleanUp::Reformat } else { crate::usecase::clean_up_files::CleanUp::OptimizeImports };
            Box::new(move |window, cx| clean_up(&t, kind, window, cx))
        }
        (false, false, false, "f4") if target.is_module() => Box::new(move |window, cx| window.dispatch_action(Box::new(crate::ui::workspace::ProjectStructure), cx)),
        (false, _, false, "delete") if removable => Box::new(move |window, cx| delete_files(t.root.clone(), t.removable(), t.actions.clone(), window, cx)),
        (false, false, true, "enter") if !target.is_dir => Box::new(move |window, cx| (t.actions)(FileAction::OpenInSplit(t.path.clone()), window, cx)),
        (true, false, true, "f" | "r") => {
            let replace = keystroke.key == "r";
            let dir = if target.is_dir { target.path.clone() } else { Path::new(&target.path).parent().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default() };
            Box::new(move |window, cx| (t.actions)(FileAction::FindInPath { dir, replace }, window, cx))
        }
        (true, false, false, "d") if (!target.multi() && !target.is_dir) || target.file_pair().is_some() => Box::new(move |window, cx| t.compare(window, cx)),
        _ => return None,
    };
    Some(run)
}

fn paste(target: &ProjectTarget, window: &mut Window, cx: &mut App) {
    let Some((sources, cut)) = target.clipboard.borrow().clone() else { return };
    transfer(target, &sources, cut, window, cx);
    if cut {
        *target.clipboard.borrow_mut() = None;
    }
}

/// Drag and drop in the Project view onto a folder: IntelliJ's Move dialog
/// (Ctrl held: Copy) for the dragged items.
pub fn drop_items(target: &ProjectTarget, sources: Vec<PathBuf>, copy: bool, window: &mut Window, cx: &mut App) {
    let folder = target.folder();
    // Nothing to do when every item is already there (or is the folder itself).
    let sources: Vec<PathBuf> = sources
        .into_iter()
        .filter(|s| copy || (s.parent() != Some(folder.as_path()) && !folder.starts_with(s)))
        .collect();
    // An item inside a dragged folder moves with the folder.
    let sources: Vec<PathBuf> = sources.iter().filter(|s| !sources.iter().any(|o| o != *s && s.starts_with(o))).cloned().collect();
    if sources.is_empty() {
        return;
    }
    let what = match sources.as_slice() {
        [one] => format!("\u{201c}{}\u{201d}", one.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        many => format!("{} items", many.len()),
    };
    let to = folder.strip_prefix(&target.root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let to = if to.is_empty() { target.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { to };
    let (title, ok) = if copy { ("Copy", "Copy") } else { ("Move", "Refactor") };
    let message = format!("{title} {what} to directory \u{201c}{to}\u{201d}?");
    let (target, window_handle) = (target.clone(), window.window_handle());
    dialogs::confirm(title, message, ok, move |cx| {
        let (target, sources) = (target.clone(), sources.clone());
        // The dialog's OK runs while its window is being updated; move once that's done.
        cx.defer(move |cx| {
            window_handle.update(cx, |_, window, cx| transfer(&target, &sources, !copy, window, cx)).ok();
        });
    }, window, cx);
}

/// Refactor › Move… (F6) and Copy… (F5): IntelliJ's dialogs for the
/// selected items, with the directory to put them in (project-relative,
/// created when missing) and, copying one item, its new name.
pub(crate) fn move_or_copy(target: &ProjectTarget, copy: bool, window: &mut Window, cx: &mut App) {
    let sources: Vec<PathBuf> = if copy { target.fulls() } else { target.removable().iter().map(|p| target.item_full(p)).collect() };
    let Some(first) = sources.first().cloned() else { return };
    let rel = |p: &Path| p.strip_prefix(&target.root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let what = match sources.as_slice() {
        [one] => format!("{} {}", if one.is_dir() { "directory" } else { "file" }, rel(one)),
        many => format!("{} items", many.len()),
    };
    let title = format!("{} {what}", if copy { "Copy" } else { "Move" });
    let directory = cx.new(|cx| InputState::new(window, cx).default_value(first.parent().map(|p| rel(p)).unwrap_or_default()));
    let single = sources.len() == 1;
    let name = cx.new(|cx| InputState::new(window, cx).default_value(first.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let focus = if copy && single { name.clone() } else { directory.clone() };
    let (target, window_handle) = (target.clone(), window.window_handle());
    // IntelliJ's "Open copy in editor", offered copying one file.
    let offers_open = copy && single && first.is_file();
    let open = Rc::new(std::cell::Cell::new(crate::settings::Settings::get(cx).diff.open_copy_in_editor));
    window.open_dialog(cx, move |dialog, _, cx| {
        let palette = cx.palette().clone();
        let label = |text: &'static str| div().w(px(100.)).flex_none().text_sm().child(text);
        let (directory, name, target, sources) = (directory.clone(), name.clone(), target.clone(), sources.clone());
        let (toggle, chosen) = (open.clone(), open.clone());
        let open_box = gpui_kit::component::checkbox::Checkbox::new("copy-open").label("Open copy in editor").checked(open.get()).on_click(move |checked: &bool, window, _| {
            toggle.set(*checked);
            window.refresh();
        });
        let body = gpui_kit::component::v_flex()
            .gap_2()
            .when(copy && single, |el| el.child(h_flex().gap_2().child(label("New name:")).child(div().flex_1().child(Input::new(&name)))))
            .child(h_flex().gap_2().child(label("To directory:")).child(div().flex_1().child(Input::new(&directory))))
            .child(div().text_xs().text_color(palette.text_secondary).child("Relative to the project; a missing directory is created."))
            .when(offers_open, |el| el.child(open_box));
        dialog.title(title.clone()).w(px(520.)).child(body).footer(dialogs::footer(if copy { "OK" } else { "Refactor" })).on_ok(move |_, _, cx| {
            let dir = directory.read(cx).value().trim().trim_matches('/').to_owned();
            let folder = if dir.is_empty() { target.root.clone() } else { target.root.join(&dir) };
            let new_name = (copy && single).then(|| name.read(cx).value().trim().to_owned()).filter(|n| !n.is_empty() && !n.contains(['/', '\\']));
            if std::fs::create_dir_all(&folder).is_err() {
                return false;
            }
            let open_copy = offers_open && chosen.get();
            if offers_open && crate::settings::Settings::get(cx).diff.open_copy_in_editor != chosen.get() {
                let value = chosen.get();
                crate::settings::Settings::update(cx, |s| s.diff.open_copy_in_editor = value);
            }
            let (target, sources) = (target.clone(), sources.clone());
            // The dialog's OK runs while its window is being updated; act once that's done.
            cx.defer(move |cx| {
                window_handle.update(cx, |_, window, cx| transfer_to(&target, &folder, &sources, !copy, new_name.as_deref(), open_copy, window, cx)).ok();
            });
            true
        })
    });
    // IntelliJ preselects the name without its extension.
    if copy && single && first.is_file() {
        let stem = first.file_stem().map_or(0, |s| s.to_string_lossy().len());
        focus.update(cx, |state, cx| state.set_selected_range(0..stem, cx));
    }
    dialogs::focus_input(&focus, window, cx);
}

/// Reformat Code / Optimize Imports from the Project view: a file at once;
/// folders after IntelliJ's question naming them.
/// Analyze: Inspect Code…, Code Cleanup… and Analyze Dependencies… ask for
/// their scope first,
/// as IntelliJ's "Specify … Scope" dialogs.
fn analyze_submenu(menu: PopupMenu, target: &ProjectTarget, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let target = target.clone();
    menu.submenu("Analyze", window, cx, move |m, _, _| {
        let (inspect, cleanup, deps) = (target.clone(), target.clone(), target.clone());
        m.item(entry("Inspect Code…", "").on_click(move |_, window, cx| {
            let actions = inspect.actions.clone();
            scope_dialog("Specify Inspection Scope", "Analyze", &inspect, Rc::new(move |items, scope, window, cx| actions(FileAction::InspectCode { items, scope }, window, cx)), window, cx)
        }))
        .item(entry("Code Cleanup…", "").on_click(move |_, window, cx| {
            let actions = cleanup.actions.clone();
            let clean_up = crate::usecase::clean_up_files::CleanUp::CodeCleanup;
            scope_dialog("Specify Code Cleanup Scope", "Run", &cleanup, Rc::new(move |items, _, window, cx| actions(FileAction::CleanUp { items, clean_up }, window, cx)), window, cx)
        }))
        .item(entry("Analyze Dependencies…", "").on_click(move |_, window, cx| {
            let actions = deps.actions.clone();
            scope_dialog("Specify Dependency Analysis Scope", "Analyze", &deps, Rc::new(move |items, scope, window, cx| actions(FileAction::AnalyzeDependencies { items, scope }, window, cx)), window, cx)
        }))
    })
}

type ScopeRun = Rc<dyn Fn(Vec<(String, bool)>, String, &mut Window, &mut App)>;

/// The scopes IntelliJ offers for the selection: Whole project, the
/// Gradle module holding it, and the file, directory or selected files.
fn scope_dialog(title: &'static str, ok: &'static str, target: &ProjectTarget, run: ScopeRun, window: &mut Window, cx: &mut App) {
    use gpui_kit::component::radio::RadioGroup;
    let project = target.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut scopes: Vec<(String, Vec<(String, bool)>, String)> = vec![("Whole project".into(), vec![(String::new(), true)], format!("Project '{project}'"))];
    let first = target.items.first().map(|(p, _)| p.clone()).unwrap_or_default();
    let module = Path::new(&first)
        .ancestors()
        .map(|a| a.to_string_lossy().replace('\\', "/"))
        .find(|a| !a.is_empty() && ["build.gradle", "build.gradle.kts"].iter().any(|f| target.root.join(a).join(f).is_file()));
    if let Some(module) = module {
        let name = module.rsplit('/').next().unwrap_or(&module).to_owned();
        scopes.push((format!("Module '{name}'"), vec![(module.clone(), true)], format!("Module '{name}'")));
    }
    let own = match target.items.as_slice() {
        [(path, _)] if path.is_empty() => None,
        [(path, dir)] => {
            let name = path.rsplit('/').next().unwrap_or(path);
            let label = if *dir { format!("Directory '{path}'") } else { format!("File '{name}'") };
            Some((label.clone(), target.items.clone(), label))
        }
        [] => None,
        items => Some(("Selected files".into(), items.to_vec(), "Selected Files".into())),
    };
    let own = own.filter(|(_, items, _)| !scopes.iter().any(|(_, s, _)| s == items));
    scopes.extend(own);
    let selected = Rc::new(std::cell::Cell::new(scopes.len() - 1));
    let scopes = Rc::new(scopes);
    window.open_dialog(cx, move |dialog, _, _| {
        let (set, get, scopes_ok, run) = (selected.clone(), selected.clone(), scopes.clone(), run.clone());
        dialog
            .title(title)
            .w(px(420.))
            .child(
                RadioGroup::vertical("analysis-scope")
                    .children(scopes.iter().map(|(label, _, _)| label.clone()))
                    .selected_index(Some(selected.get()))
                    .on_change(move |ix, window, _| {
                        set.set(*ix);
                        window.refresh();
                    }),
            )
            .on_ok(move |_, window, cx| {
                if let Some((_, items, scope)) = scopes_ok.get(get.get()) {
                    run(items.clone(), scope.clone(), window, cx);
                }
                true
            })
            .footer(dialogs::footer(ok))
    });
}

fn clean_up(target: &ProjectTarget, clean_up: crate::usecase::clean_up_files::CleanUp, window: &mut Window, cx: &mut App) {
    let items = target.items.clone();
    let actions = target.actions.clone();
    let run = move |window: &mut Window, cx: &mut App| actions(FileAction::CleanUp { items: items.clone(), clean_up }, window, cx);
    let dirs: Vec<&String> = target.items.iter().filter(|(_, dir)| *dir).map(|(p, _)| p).collect();
    if dirs.is_empty() {
        return run(window, cx);
    }
    let what = match dirs.as_slice() {
        [one] if one.is_empty() => "the project".to_owned(),
        [one] => format!("directory \u{201c}{one}\u{201d}"),
        many => format!("{} directories", many.len()),
    };
    let verb = match clean_up {
        crate::usecase::clean_up_files::CleanUp::Reformat => "Reformat",
        crate::usecase::clean_up_files::CleanUp::OptimizeImports => "Optimize imports in",
        crate::usecase::clean_up_files::CleanUp::CodeCleanup => "Clean up",
    };
    let window_handle = window.window_handle();
    let run = Rc::new(run);
    let kind = if clean_up != crate::usecase::clean_up_files::CleanUp::CodeCleanup { "source" } else { "Java and Kotlin" };
    dialogs::confirm(clean_up.title(), format!("{verb} the {kind} files in {what}?"), "Run", move |cx| {
        let run = run.clone();
        cx.defer(move |cx| {
            window_handle.update(cx, |_, window, cx| run(window, cx)).ok();
        });
    }, window, cx);
}

/// Copies (or moves) `sources` into the target's folder.
fn transfer(target: &ProjectTarget, sources: &[PathBuf], cut: bool, window: &mut Window, cx: &mut App) {
    transfer_to(target, &target.folder(), sources, cut, None, false, window, cx);
}

/// Copies (or moves) `sources` into `folder`; one item may get a new name.
/// Asks before a file that is there is overwritten.
#[allow(clippy::too_many_arguments)]
fn transfer_to(target: &ProjectTarget, folder: &Path, sources: &[PathBuf], cut: bool, new_name: Option<&str>, open_copy: bool, window: &mut Window, cx: &mut App) {
    let (mut transfers, mut merged) = (Vec::new(), Vec::new());
    for source in sources {
        let Some(name) = source.file_name() else { continue };
        let name = new_name.map(std::ffi::OsStr::new).unwrap_or(name);
        let mut dest = folder.join(name);
        if dest == *source && !cut {
            dest = file_conflicts::copy_name(source);
        }
        if dest == *source || dest.starts_with(source) {
            continue;
        }
        file_conflicts::plan(source, &dest, &mut transfers, &mut merged);
    }
    // Unsaved text is on disk before a file is replaced or moved.
    crate::ui::file_editor::documents::save_all_documents_now(cx);
    let target = target.clone();
    file_conflicts::resolve(if cut { "Move" } else { "Copy" }, transfers, move |transfers, window, cx| carry_out(&target, &transfers, cut, &merged, open_copy, window, cx), window, cx);
}

/// What [`transfer_to`] planned and was allowed to do.
fn carry_out(target: &ProjectTarget, transfers: &[file_conflicts::Transfer], cut: bool, merged: &[PathBuf], open_copy: bool, window: &mut Window, cx: &mut App) {
    let relative = |p: &Path| p.strip_prefix(&target.root).ok().map(|r| r.to_string_lossy().replace('\\', "/"));
    let mut code = Vec::new();
    let mut copied = Vec::new();
    for file_conflicts::Transfer { source, dest, overwrite } in transfers {
        if *overwrite {
            // The file that goes is kept in Local History.
            if let (Some(store), Some(path), Ok(text)) = (crate::infra::local_history_store::DiskHistory::for_project(&target.root), relative(dest), std::fs::read_to_string(dest)) {
                let _ = crate::usecase::local_history::record(&store, &path, &text, crate::domain::local_history::Kind::Before, "Before overwriting");
            }
            // A move needs the place free (`git mv`); a refactoring frees
            // it itself, once its conflicts are accepted.
            let refactored = cut && relative(source).zip(relative(dest)).is_some_and(|(from, to)| changes_package(&from, &to, false));
            if cut && !refactored && std::fs::remove_file(dest).is_err() {
                continue;
            }
        }
        if cut {
            let (Some(from), Some(to)) = (relative(source), relative(dest)) else {
                let _ = std::fs::rename(source, dest);
                continue;
            };
            // Code changing package is refactored, all of it at once.
            if changes_package(&from, &to, source.is_dir()) {
                code.push((from, to));
                continue;
            }
            // A tracked file moves with `git mv` (one rename, as after Rename);
            // within its repository only.
            let model = target.model.read(cx);
            match (model.route(&from), model.route(&to)) {
                (Some((repo, own)), Some((to_repo, _))) if repo.root() == to_repo.root() => crate::git::ops::rename_path(Some(&repo), &own, source, dest),
                _ => {
                    let _ = std::fs::rename(source, dest);
                }
            }
            // Open tabs follow the moved file.
            if dest.exists() {
                (target.actions)(FileAction::Moved { from, to }, window, cx);
            }
        } else if copy_recursive(source, dest).is_ok() {
            repackage(&target.root, source, dest);
            copied.extend(relative(dest));
        }
    }
    // A folder that went into another is gone once it's empty.
    if cut && code.is_empty() {
        merged.iter().for_each(|f| crate::infra::project_files::remove_empty_folders(f));
    }
    if !code.is_empty() {
        (target.actions)(FileAction::MoveCode(code), window, cx);
    }
    (target.actions)(FileAction::FilesChanged, window, cx);
    if !copied.is_empty() {
        if open_copy {
            if let Some(path) = copied.first() {
                (target.actions)(FileAction::OpenFile(path.clone()), window, cx);
            }
        }
        (target.actions)(FileAction::Created(copied), window, cx);
    }
}

/// Whether moving `from` to `to` (project-relative) changes the package
/// its code is in.
fn changes_package(from: &str, to: &str, folder: bool) -> bool {
    use crate::domain::move_code::folder_package;
    let package = |path: &str| {
        let parent = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        folder_package(if folder { path } else { parent })
    };
    matches!((package(from), package(to)), (Some(a), Some(b)) if a != b)
}

/// A copy's Java and Kotlin files declare the package of where they are
/// now, and a class copied under a new name takes it (IntelliJ's Copy).
fn repackage(root: &Path, source: &Path, dest: &Path) {
    use crate::domain::move_code::{folder_package, set_package};
    if dest.is_dir() {
        for entry in std::fs::read_dir(dest).into_iter().flatten().flatten() {
            repackage(root, &source.join(entry.file_name()), &entry.path());
        }
        return;
    }
    let Some(extension) = dest.extension().and_then(|e| e.to_str()).filter(|e| matches!(*e, "kt" | "java")) else { return };
    let package_of = |file: &Path| folder_package(&file.parent()?.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/"));
    let (Some(was), Some(is), Ok(mut text)) = (package_of(source), package_of(dest), std::fs::read_to_string(dest)) else { return };
    let original = text.clone();
    if was != is && crate::domain::imports::header(&text).package == was {
        text = set_package(&text, extension == "kt", &is);
    }
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (old, new) = (stem(source), stem(dest));
    if old != new && crate::index::file_rename::class_named_after_file(&source.to_string_lossy(), &original).is_some() {
        if let Ok(word) = regex::Regex::new(&format!(r"\b{}\b", regex::escape(&old))) {
            text = word.replace_all(&text, regex::NoExpand(&new)).into_owned();
        }
    }
    if text != original {
        let _ = std::fs::write(dest, text);
    }
}

fn copy_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Open In › Explorer / Finder / Files: the folder with the item selected.
pub(crate) fn reveal(path: &Path, cx: &App) {
    cx.reveal_path(path);
}

/// Open In › Associated Application.
pub(crate) fn open_with_system(path: &Path, cx: &App) {
    #[cfg(target_os = "windows")]
    cx.open_with_system(&PathBuf::from(path.to_string_lossy().replace('/', "\\")));
    #[cfg(not(target_os = "windows"))]
    cx.open_with_system(path);
}

pub(crate) fn open_terminal(dir: &Path) {
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").args(["-a", "Terminal"]).arg(dir).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let result = std::process::Command::new("x-terminal-emulator").current_dir(dir).spawn();
    let _ = result;
}
