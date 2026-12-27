//! The Shelf tab of the Commit tool window: shelved changelists, their files,
//! Unshelve, Rename, Delete, Recently Deleted, and Import Patches.

use std::collections::HashMap;
use crate::ui::as_icons as icons;

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _, h_flex,
    input::{Input, InputState},
    list::ListItem,
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement as _,
    tree::{TreeState, tree},
    v_flex, v_resizable, resizable_panel,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
    div, prelude::FluentBuilder as _, px,
};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::component::checkbox::Checkbox;

use crate::git::FileChangeKind;
use crate::git::changelists::Changelists;
use crate::git::patch::{self, ApplyOutcome, Shelf};
use crate::model::{RepoEvent, RepoModel};
use crate::theme::ActivePalette as _;
use crate::ui::common::{self, DIR_PREFIX, FILE_PREFIX, row_height, tool_button};
use crate::ui::dialogs::{focus_input, footer};
use crate::ui::diff_view::DiffSource;

pub enum ShelfEvent {
    OpenDiff(DiffSource),
    /// Show Diff: the diff with the keyboard in it.
    ShowDiff(DiffSource),
    OpenDiffInNewTab(DiffSource),
}

impl EventEmitter<ShelfEvent> for ShelfView {}

gpui_kit::actions!(shelf_view, [UnshelveSilently]);
const CONTEXT: &str = "Shelf";

pub fn init(cx: &mut App) {
    cx.bind_keys([gpui_kit::KeyBinding::new("secondary-alt-u", UnshelveSilently, Some(CONTEXT))]);
}

pub struct ShelfView {
    model: Entity<RepoModel>,
    shelves: Vec<Shelf>,
    /// The repositories shelves were read from (every root's, in a
    /// multi-root project) with their names, and each shelf's among them.
    roots: Vec<(crate::git::Repository, String)>,
    owner: Vec<usize>,
    /// `root index|shelf id`: shelves of two roots can share an id.
    selected: Option<String>,
    show_deleted: bool,
    files: Entity<TreeState>,
    /// The shelf list's, for the view's shortcuts once a row is clicked.
    focus: gpui_kit::FocusHandle,
    kinds: HashMap<String, FileChangeKind>,
    old_paths: HashMap<String, String>,
    last_file: Option<SharedString>,
    _load: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl ShelfView {
    pub fn new(model: Entity<RepoModel>, cx: &mut Context<Self>) -> Self {
        let files = cx.new(|cx| TreeState::new(cx));
        let subscriptions = vec![
            cx.subscribe(&model, |this, _, event, cx| {
                if matches!(event, RepoEvent::Reloaded) {
                    this.reload(cx);
                }
            }),
            cx.observe(&files, |this, files, cx| {
                let selected = files.read(cx).selected_item().map(|i| i.id.clone());
                if selected != this.last_file {
                    this.last_file = selected.clone();
                    if let Some(source) = this.file_diff(selected.as_deref(), cx) {
                        cx.emit(ShelfEvent::OpenDiff(source));
                    }
                }
            }),
        ];
        let mut this = Self {
            model,
            shelves: Vec::new(),
            roots: Vec::new(),
            owner: Vec::new(),
            selected: None,
            show_deleted: false,
            files,
            focus: cx.focus_handle(),
            kinds: HashMap::new(),
            old_paths: HashMap::new(),
            last_file: None,
            _load: None,
            _subscriptions: subscriptions,
        };
        this.reload(cx);
        this
    }

    /// The diff of the shelved file `id` (a file row's id); its shelf's
    /// root becomes the active one, as the diff opens there.
    fn file_diff(&self, id: Option<&str>, cx: &mut Context<Self>) -> Option<DiffSource> {
        let path = id?.strip_prefix(FILE_PREFIX)?.to_owned();
        let shelf = self.current().filter(|s| !s.commit.is_empty())?.clone();
        if let Some(root) = self.owner_repository(cx).map(|r| r.root().to_path_buf()) {
            self.model.update(cx, |m, cx| m.focus_root_at(&root, cx));
        }
        let old_path = self.old_paths.get(&path).cloned();
        Some(DiffSource::Between { old: shelf.base.clone(), new: Some(shelf.commit.clone()), path, old_path })
    }

    /// Show Diff (Ctrl+D, Enter, a double click): the selected file's
    /// diff with the keyboard in it, as IntelliJ's `ShelveEditorDiffPreview`.
    fn show_diff(&mut self, cx: &mut Context<Self>) {
        let selected = self.files.read(cx).selected_item().map(|i| i.id.clone());
        if let Some(source) = self.file_diff(selected.as_deref(), cx) {
            cx.emit(ShelfEvent::ShowDiff(source));
        }
    }

    /// The shelved files under the tree row `id`: the file, or a folder's files.
    fn files_of(&self, id: &str) -> Vec<String> {
        if let Some(path) = id.strip_prefix(FILE_PREFIX) {
            return vec![path.to_owned()];
        }
        let prefix = id.strip_prefix(DIR_PREFIX).map(|d| format!("{d}/"));
        let mut files: Vec<String> = self.kinds.keys().filter(|p| prefix.as_ref().is_none_or(|d| p.starts_with(d.as_str()))).cloned().collect();
        files.sort();
        files
    }

    /// The file tree's context menu, as IntelliJ's `SavedPatchesChangesBrowser`:
    /// Show Diff, Show Diff in a New Tab, Compare with Local, then Unshelve
    /// and Unshelve and Remove for the row's files.
    fn file_menu(menu: PopupMenu, entity: &Entity<Self>, id: &str, cx: &App) -> PopupMenu {
        let this = entity.read(cx);
        let files = this.files_of(id);
        let shelf = this.current().cloned();
        let has_commit = shelf.as_ref().is_some_and(|s| !s.commit.is_empty());
        let deleted = shelf.as_ref().is_some_and(|s| s.deleted);
        let first = files.first().map(|f| format!("{FILE_PREFIX}{f}"));
        let local = files.first().zip(this.owner_repository(cx)).is_some_and(|(f, r)| r.root().join(f).is_file());
        let with = |f: fn(&mut ShelfView, Option<&str>, Vec<String>, &mut Context<ShelfView>)| {
            let (entity, first, files) = (entity.clone(), first.clone(), files.clone());
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| entity.update(cx, |this, cx| f(this, first.as_deref(), files.clone(), cx))
        };
        menu.item(crate::ui::file_menus::action_entry("Show Diff", "changes_view::ShowDiff", cx).icon(Icon::new(icons::VCS_DIFF)).disabled(!has_commit || files.is_empty()).on_click(with(|this, first, _, cx| {
            if let Some(source) = this.file_diff(first, cx) {
                cx.emit(ShelfEvent::ShowDiff(source));
            }
        })))
        .item(crate::ui::file_menus::entry("Show Diff in a New Tab", "").icon(Icon::new(icons::VCS_DIFF)).disabled(!has_commit || files.is_empty()).on_click(with(|this, first, _, cx| {
            if let Some(source) = this.file_diff(first, cx) {
                cx.emit(ShelfEvent::OpenDiffInNewTab(source));
            }
        })))
        .item(crate::ui::file_menus::entry("Compare with Local", "").disabled(!has_commit || !local).on_click(with(|this, first, _, cx| {
            if let Some(DiffSource::Between { new, path, .. }) = this.file_diff(first, cx) {
                cx.emit(ShelfEvent::ShowDiff(DiffSource::Between { old: new.unwrap_or_default(), new: None, path, old_path: None }));
            }
        })))
        .separator()
        .item(crate::ui::file_menus::entry("Unshelve", "").icon(Icon::new(icons::VCS_PUSH)).disabled(!has_commit || files.is_empty()).on_click(with(|this, _, files, cx| this.unshelve_files(files, false, cx))))
        .item(crate::ui::file_menus::entry("Unshelve and Remove", "").disabled(!has_commit || deleted || files.is_empty()).on_click(with(|this, _, files, cx| this.unshelve_files(files, true, cx))))
    }

    /// Unshelve / Unshelve and Remove for some of the shelf's files.
    fn unshelve_files(&mut self, paths: Vec<String>, remove: bool, cx: &mut Context<Self>) {
        let Some(shelf) = self.current().cloned() else { return };
        let Some(repository) = self.owner_repository(cx) else { return };
        self.model.update(cx, |model, cx| {
            model.run_operation_in(repository, "Unshelve", move |repo| {
                let outcome = patch::unshelve(repo, &shelf, Some(&paths), true)?;
                if remove && outcome != ApplyOutcome::Conflicts {
                    patch::remove_from_shelf(repo, &shelf, &paths)?;
                }
                let what = if paths.len() == 1 { paths[0].clone() } else { format!("{} files", paths.len()) };
                Ok(match outcome {
                    ApplyOutcome::Clean => format!("Unshelved {what} from \u{201c}{}\u{201d}", shelf.name),
                    ApplyOutcome::Merged => format!("Unshelved {what} from \u{201c}{}\u{201d} with a three-way merge", shelf.name),
                    ApplyOutcome::Conflicts => format!("Unshelved {what} from \u{201c}{}\u{201d} with conflicts", shelf.name),
                })
            }, cx)
        });
    }

    /// Escape in the diff preview closes it and comes back here.
    pub fn focus_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.update(cx, |tree, cx| tree.focus(window, cx));
    }

    fn key(&self, ix: usize) -> String {
        format!("{}|{}", self.owner.get(ix).copied().unwrap_or(0), self.shelves[ix].id)
    }

    fn current_ix(&self) -> Option<usize> {
        let key = self.selected.as_deref()?;
        (0..self.shelves.len()).find(|&ix| self.key(ix) == key)
    }

    fn current(&self) -> Option<&Shelf> {
        self.current_ix().map(|ix| &self.shelves[ix])
    }

    /// The selected shelf's repository.
    fn owner_repository(&self, cx: &App) -> Option<crate::git::Repository> {
        self.current_ix()
            .and_then(|ix| self.roots.get(self.owner[ix]))
            .map(|(r, _)| r.clone())
            .or_else(|| self.model.read(cx).repository().cloned())
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let roots: Vec<(crate::git::Repository, String)> =
            model.repositories().into_iter().map(|r| { let label = model.root_label(r.root()); (r, label) }).collect();
        self._load = Some(cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(async move {
                    let mut shelves = Vec::new();
                    let mut owner = Vec::new();
                    for (ix, (repository, _)) in roots.iter().enumerate() {
                        for shelf in patch::shelves(repository) {
                            shelves.push(shelf);
                            owner.push(ix);
                        }
                    }
                    (roots, shelves, owner)
                })
                .await;
            this.update(cx, |this, cx| {
                (this.roots, this.shelves, this.owner) = listed;
                let show_deleted = this.show_deleted;
                let keep = this.selected.clone().filter(|key| {
                    (0..this.shelves.len()).any(|ix| this.key(ix) == *key && (!this.shelves[ix].deleted || show_deleted))
                });
                let first = (0..this.shelves.len()).find(|&ix| !this.shelves[ix].deleted).map(|ix| this.key(ix));
                this.select(keep.or(first), cx);
            })
            .ok();
        }));
    }

    fn select(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.selected = id;
        self.kinds.clear();
        self.old_paths.clear();
        self.last_file = None;
        let Some(shelf) = self.current().cloned() else {
            self.files.update(cx, |tree, cx| tree.set_items(Vec::new(), cx));
            cx.notify();
            return;
        };
        let Some(repository) = self.owner_repository(cx) else { return };
        self._load = Some(cx.spawn(async move |this, cx| {
            let changes = cx
                .background_spawn(async move { patch::shelf_files(&repository, &shelf).unwrap_or_default() })
                .await;
            this.update(cx, |this, cx| {
                this.kinds = changes.iter().map(|c| (c.path.clone(), c.kind)).collect();
                this.old_paths =
                    changes.iter().filter_map(|c| c.old_path.clone().map(|o| (c.path.clone(), o))).collect();
                let items = common::file_tree(changes.into_iter().map(|c| c.path), "");
                this.files.update(cx, |tree, cx| tree.set_items(items, cx));
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// IntelliJ's Unshelve Changes dialog: the changelist to put the changes
    /// in (an existing one or a new name) and whether to remove them from the shelf.
    fn unshelve_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shelf) = self.current().cloned() else { return };
        // Changelists live in the project's store (the Commit window's), whichever root shelved.
        let Some(repository) = self.model.read(cx).project_repository().cloned().or_else(|| self.owner_repository(cx)) else { return };
        let lists = Changelists::load(&repository);
        let names: Vec<String> = lists.lists.iter().map(|l| l.name.clone()).collect();
        let selected = Rc::new(RefCell::new(lists.active.clone()));
        let remove = Rc::new(Cell::new(!shelf.deleted));
        let new_name = cx.new(|cx| InputState::new(window, cx).placeholder("New changelist name"));
        let entity = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let palette = cx.palette().clone();
            let mut list = v_flex().gap_0p5();
            for (ix, name) in names.iter().enumerate() {
                let chosen = *selected.borrow() == *name;
                let (select, name_owned) = (selected.clone(), name.clone());
                list = list.child(
                    h_flex()
                        .id(SharedString::from(format!("unshelve-target-{ix}")))
                        .px_2()
                        .h(px(26.))
                        .rounded_sm()
                        .text_sm()
                        .cursor_pointer()
                        .when(chosen, |el| el.bg(palette.selection))
                        .child(name.clone())
                        .on_click(move |_, window, _| {
                            *select.borrow_mut() = name_owned.clone();
                            window.refresh();
                        }),
                );
            }
            let (remove_set, remove_ok) = (remove.clone(), remove.clone());
            let (selected, new_name_ok, entity, shelf) = (selected.clone(), new_name.clone(), entity.clone(), shelf.clone());
            dialog
                .title("Unshelve Changes")
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().text_color(palette.text_secondary).child("Changelist:"))
                        .child(list)
                        .child(div().text_sm().text_color(palette.text_secondary).child("Or a new changelist:"))
                        .child(Input::new(&new_name))
                        .child(
                            Checkbox::new("unshelve-remove")
                                .label("Remove successfully applied files from the shelf")
                                .checked(remove.get())
                                .on_change(move |value, window, _| {
                                    remove_set.set(*value);
                                    window.refresh();
                                }),
                        ),
                )
                .footer(footer("Unshelve"))
                .on_ok(move |_, _, cx| {
                    let new = new_name_ok.read(cx).value().trim().to_owned();
                    let target = if new.is_empty() { selected.borrow().clone() } else { new };
                    let keep = !remove_ok.get();
                    let shelf = shelf.clone();
                    entity.update(cx, |this, cx| this.unshelve_to(shelf, keep, Some(target), cx));
                    true
                })
        });
    }

    fn unshelve(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(shelf) = self.current().cloned() else { return };
        self.unshelve_to(shelf, keep, None, cx);
    }

    /// Ctrl+Alt+U: straight into the active changelist, no dialog. The shelf
    /// stays, as with IntelliJ's "Remove successfully applied files from
    /// the shelf" off, its default.
    fn unshelve_silently(&mut self, cx: &mut Context<Self>) {
        self.unshelve(true, cx);
    }

    /// Unshelves `shelf`, filing its files into `changelist` when given.
    fn unshelve_to(&mut self, shelf: Shelf, keep: bool, changelist: Option<String>, cx: &mut Context<Self>) {
        let Some(repository) = self.owner_repository(cx) else { return };
        // Changelists hold project paths in the project's store.
        let project = self.model.read(cx).project_repository().cloned().unwrap_or_else(|| repository.clone());
        let prefix = self.model.read(cx).prefix_of(repository.root());
        self.model.update(cx, |model, cx| {
            model.run_operation_in(repository, "Unshelve", move |repo| {
                let keep = keep || shelf.deleted;
                let outcome = patch::unshelve(repo, &shelf, None, keep)?;
                if let Some(target) = changelist {
                    let files: Vec<String> = patch::shelf_files(repo, &shelf)?
                        .into_iter()
                        .map(|f| if prefix.is_empty() { f.path } else { format!("{prefix}/{}", f.path) })
                        .collect();
                    let mut lists = Changelists::load(&project);
                    lists.add(&target, "", false);
                    lists.move_files(&files, &target);
                    lists.save(&project);
                }
                Ok(match outcome {
                    ApplyOutcome::Clean => format!("Unshelved \u{201c}{}\u{201d}", shelf.name),
                    ApplyOutcome::Merged => format!("Unshelved \u{201c}{}\u{201d} with a three-way merge", shelf.name),
                    ApplyOutcome::Conflicts => format!("Unshelved \u{201c}{}\u{201d} with conflicts", shelf.name),
                })
            }, cx)
        });
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        let Some(shelf) = self.current().cloned() else { return };
        let Some(repository) = self.owner_repository(cx) else { return };
        self.model.update(cx, |model, cx| {
            model.run_operation_in(repository, "Delete Shelf", move |repo| {
                patch::delete_shelf(repo, &shelf)?;
                Ok(if shelf.deleted {
                    format!("Deleted \u{201c}{}\u{201d} permanently", shelf.name)
                } else {
                    format!("Moved \u{201c}{}\u{201d} to Recently Deleted", shelf.name)
                })
            }, cx)
        });
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        let Some(shelf) = self.current().cloned() else { return };
        let Some(repository) = self.owner_repository(cx) else { return };
        self.model.update(cx, |model, cx| {
            model.run_operation_in(repository, "Restore Shelf", move |repo| {
                patch::set_deleted(repo, &shelf, false)?;
                Ok(format!("Restored \u{201c}{}\u{201d}", shelf.name))
            }, cx)
        });
    }

    fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shelf) = self.current().cloned() else { return };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(shelf.name.clone()));
        let model = self.model.clone();
        let Some(repository) = self.owner_repository(cx) else { return };
        let focus = input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let input = input.clone();
            let model = model.clone();
            let shelf = shelf.clone();
            let repository = repository.clone();
            dialog
                .title("Rename Shelved Changelist")
                .w(px(420.))
                .child(Input::new(&input))
                .on_ok(move |_, _, cx| {
                    let name = input.read(cx).value().trim().to_owned();
                    if name.is_empty() {
                        return false;
                    }
                    let shelf = shelf.clone();
                    let repository = repository.clone();
                    model.update(cx, |model, cx| {
                        model.run_operation_in(repository, "Rename Shelf", move |repo| {
                            patch::rename_shelf(repo, &shelf, &name)?;
                            Ok(format!("Renamed to \u{201c}{name}\u{201d}"))
                        }, cx)
                    });
                    true
                })
                .footer(footer("Rename"))
        });
        focus_input(&focus, window, cx);
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Import Patches".into()),
        });
        let model = self.model.clone();
        cx.spawn(async move |_, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else { return };
            model.update(cx, |model, cx| {
                model.run_operation("Import Patches", move |repo| {
                    for path in &paths {
                        let text = std::fs::read_to_string(path)?;
                        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        patch::import_patch(repo, &name, &text)?;
                    }
                    Ok(format!("Imported {} patch{}", paths.len(), if paths.len() == 1 { "" } else { "es" }))
                }, cx)
            });
        })
        .detach();
    }

    fn render_row(&self, ix: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let shelf = &self.shelves[ix];
        let id = self.key(ix);
        let selected = self.selected.as_deref() == Some(id.as_str());
        let deleted = shelf.deleted;
        let menu_entity = cx.entity();
        let menu_id = id.clone();
        h_flex()
            .id(SharedString::from(format!("shelf-{id}")))
            .h(px(row_height() + 4.))
            .px_2()
            .gap_2()
            .text_sm()
            .when(selected, |el| el.bg(palette.selection))
            .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
            .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.select(Some(id.clone()), cx);
                if event.click_count() == 2 && !deleted {
                    this.unshelve_dialog(window, cx);
                }
            }))
            // A right-click selects the row (and shows its files) first.
            .on_mouse_down(gpui_kit::MouseButton::Right, {
                let id = menu_id.clone();
                cx.listener(move |this, _, _, cx| {
                    if this.selected.as_deref() != Some(id.as_str()) {
                        this.select(Some(id.clone()), cx);
                    }
                })
            })
            .context_menu(move |menu, _, cx| {
                let entity = menu_entity.clone();
                let id = menu_id.clone();
                let act = move |f: fn(&mut ShelfView, &mut Window, &mut Context<ShelfView>)| {
                    let entity = entity.clone();
                    let id = id.clone();
                    move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
                        entity.update(cx, |this, cx| {
                            if this.selected.as_deref() != Some(id.as_str()) {
                                this.select(Some(id.clone()), cx);
                            }
                            f(this, window, cx)
                        })
                    }
                };
                menu.item(PopupMenuItem::new("Unshelve…").on_click(act(|this, window, cx| this.unshelve_dialog(window, cx))))
                    .item(crate::ui::file_menus::action_entry("Unshelve Silently", "shelf_view::UnshelveSilently", cx).on_click(act(|this, _, cx| this.unshelve_silently(cx))))
                    .item(PopupMenuItem::new("Unshelve and Keep in Shelf").on_click(act(|this, _, cx| this.unshelve(true, cx))))
                    .separator()
                    .when(deleted, |menu| menu.item(PopupMenuItem::new("Restore").on_click(act(|this, _, cx| this.restore(cx)))))
                    .item(PopupMenuItem::new("Rename…").on_click(act(|this, window, cx| this.rename(window, cx))))
                    .item(PopupMenuItem::new(if deleted { "Delete Permanently" } else { "Delete" }).on_click(act(|this, _, cx| this.delete(cx))))
            })
            .child(Icon::new(icons::VCS_CHANGELIST).small().text_color(palette.text_secondary))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(deleted, |el| el.text_color(palette.text_secondary))
                    .child(shelf.name.clone()),
            )
            .child(div().text_xs().text_color(palette.text_secondary).child(common::format_date(shelf.time)))
    }
}

impl Render for ShelfView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let current = self.current().cloned();
        let has_selection = current.is_some();
        let deleted_count = self.shelves.iter().filter(|s| s.deleted).count();

        let mut list = v_flex();
        let active: Vec<usize> = (0..self.shelves.len()).filter(|&ix| !self.shelves[ix].deleted).collect();
        let multi = self.model.read(cx).is_multi_root();
        for (n, &ix) in active.iter().enumerate() {
            // A root's name over its shelves.
            if multi && (n == 0 || self.owner[active[n - 1]] != self.owner[ix]) {
                let label = self.roots.get(self.owner[ix]).map(|(_, l)| l.clone()).unwrap_or_default();
                list = list.child(
                    h_flex()
                        .h(px(row_height() + 2.))
                        .px_2()
                        .gap_1p5()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(Icon::new(icons::VCS_CHANGELIST).small().text_color(palette.text_secondary))
                        .child(label),
                );
            }
            list = list.child(div().when(multi, |el| el.pl_4()).child(self.render_row(ix, cx)));
        }
        if active.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child("No shelved changes. Use Shelve Changes in the Commit tab to put changes aside."),
            );
        }
        if deleted_count > 0 {
            list = list.child(
                h_flex()
                    .id("shelf-deleted")
                    .h(px(row_height() + 4.))
                    .px_2()
                    .gap_1()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_deleted = !this.show_deleted;
                        cx.notify();
                    }))
                    .child(Icon::new(if self.show_deleted { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }).xsmall())
                    .child(format!("Recently Deleted ({deleted_count})")),
            );
            if self.show_deleted {
                let deleted: Vec<usize> = (0..self.shelves.len()).filter(|&ix| self.shelves[ix].deleted).collect();
                for ix in deleted {
                    list = list.child(div().pl_3().child(self.render_row(ix, cx)));
                }
            }
        }

        let kinds = self.kinds.clone();
        let tree_palette = palette.clone();
        let entity = cx.entity();
        let files = tree(&self.files, {
            let tree_state = self.files.clone();
            move |ix, entry, _, _, _| {
            let palette = &tree_palette;
            let item = entry.item();
            let path = item.id.strip_prefix(FILE_PREFIX).map(str::to_owned);
            let color = path.as_ref().and_then(|p| kinds.get(p)).map_or(palette.text, |k| common::change_color(*k, palette));
            let open = entity.clone();
            let (menu_entity, menu_id) = (entity.clone(), item.id.to_string());
            ListItem::new(ix).py_0().px_1().h(px(row_height())).on_click(move |event, _, cx| {
                if event.click_count() == 2 {
                    open.update(cx, |this, cx| this.show_diff(cx));
                }
            }).child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .pl(px(entry.depth() as f32 * 14.))
                    .text_sm()
                    .when(entry.is_folder(), |el| el.child(common::tree_chevron(&tree_state, ix, entry, palette.text_secondary)))
                    .child(
                        Icon::new(match &path {
                            Some(p) => common::file_icon(p),
                            None => Icon::from(icons::FOLDER),
                        })
                        .small()
                        .text_color(palette.text_secondary),
                    )
                    .child(div().text_color(color).child(item.label.clone()))
                    .context_menu(move |menu, _, cx| Self::file_menu(menu, &menu_entity, &menu_id, cx)),
            )
        }
        });

        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &UnshelveSilently, _, cx| this.unshelve_silently(cx)))
            .child(
                h_flex()
                    .h(px(crate::ui::common::toolbar_height()))
                    .px_1()
                    .gap_0p5()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(
                        tool_button("shelf-unshelve", icons::VCS_PUSH, "Unshelve")
                            .disabled(!has_selection)
                            .on_click(cx.listener(|this, _, window, cx| this.unshelve_dialog(window, cx))),
                    )
                    .child(
                        tool_button("shelf-delete", icons::CLOSE, "Delete")
                            .disabled(!has_selection)
                            .on_click(cx.listener(|this, _, _, cx| this.delete(cx))),
                    )
                    .child(tool_button("shelf-import", icons::VCS_UPDATE, "Import Patches…").on_click(
                        cx.listener(|this, _, _, cx| this.import(cx)),
                    ))
                    .child(tool_button("shelf-refresh", icons::REFRESH, "Refresh").on_click(cx.listener(
                        |this, _, _, cx| this.reload(cx),
                    ))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    v_resizable("shelf-split")
                        .child(resizable_panel().child(div().id("shelf-list").size_full().overflow_y_scrollbar().child(list)))
                        .child(resizable_panel().size(px(220.)).child(div()
                            .size_full()
                            .key_context(crate::ui::changes_view::TREE_CONTEXT)
                            .on_action(cx.listener(|this, _: &crate::ui::changes_view::ShowDiff, _, cx| this.show_diff(cx)))
                            .on_action(cx.listener(|this, _: &crate::ui::changes_view::ShowDiffOnEnter, _, cx| this.show_diff(cx)))
                            .child(files.size_full()))),
                ),
            )
    }
}
