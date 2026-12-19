//! The Stash tab of the Commit tool window: stashes, their files, and
//! Apply / Pop / Drop / Clear / Unstash as Branch.

use std::collections::HashMap;
use crate::ui::as_icons as icons;

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, h_flex,
    list::ListItem,
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    scroll::ScrollableElement as _,
    tree::{TreeState, tree},
    v_flex, v_resizable, resizable_panel,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::git::ops::{self, Stash};
use crate::git::FileChangeKind;
use crate::model::{RepoEvent, RepoModel};
use crate::theme::ActivePalette as _;
use crate::ui::common::{self, DIR_PREFIX, FILE_PREFIX, row_height, tool_button};
use crate::ui::dialogs;
use crate::ui::diff_view::DiffSource;

pub enum StashEvent {
    OpenDiff(DiffSource),
    /// Show Diff: the diff with the keyboard in it.
    ShowDiff(DiffSource),
    OpenDiffInNewTab(DiffSource),
}

impl EventEmitter<StashEvent> for StashView {}

pub struct StashView {
    model: Entity<RepoModel>,
    stashes: Vec<Stash>,
    /// Each stash's repository and its root's name (a multi-root project
    /// lists every root's stashes under the root, as IntelliJ does).
    owners: Vec<(crate::git::Repository, String)>,
    selected: Option<usize>,
    files: Entity<TreeState>,
    kinds: HashMap<String, FileChangeKind>,
    last_file: Option<SharedString>,
    _load: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl StashView {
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
                        cx.emit(StashEvent::OpenDiff(source));
                    }
                }
            }),
        ];
        let mut this = Self {
            model,
            stashes: Vec::new(),
            owners: Vec::new(),
            selected: None,
            files,
            kinds: HashMap::new(),
            last_file: None,
            _load: None,
            _subscriptions: subscriptions,
        };
        this.reload(cx);
        this
    }

    /// The selected stash's root becomes the active one: its diff, Unstash
    /// As and the rest work there.
    fn focus_owner(&self, cx: &mut Context<Self>) {
        let Some((repository, _)) = self.selected.and_then(|ix| self.owners.get(ix)).cloned() else { return };
        self.model.update(cx, |m, cx| m.focus_root_at(repository.root(), cx));
    }

    /// The diff of the stashed file `id` (a file row's id); its stash's
    /// root becomes the active one.
    fn file_diff(&self, id: Option<&str>, cx: &mut Context<Self>) -> Option<DiffSource> {
        let path = id?.strip_prefix(FILE_PREFIX)?.to_owned();
        let stash = self.selected.and_then(|ix| self.stashes.get(ix))?.clone();
        self.focus_owner(cx);
        Some(DiffSource::Commit { hash: stash.hash, path, old_path: None })
    }

    /// Show Diff (Ctrl+D, Enter, a double click): the selected file's
    /// diff with the keyboard in it, as IntelliJ's stash tree does.
    fn show_diff(&mut self, cx: &mut Context<Self>) {
        let selected = self.files.read(cx).selected_item().map(|i| i.id.clone());
        if let Some(source) = self.file_diff(selected.as_deref(), cx) {
            cx.emit(StashEvent::ShowDiff(source));
        }
    }

    /// The first stashed file under the tree row `id`: the file, or a folder's first file.
    fn first_file_of(&self, id: &str) -> Option<String> {
        if let Some(path) = id.strip_prefix(FILE_PREFIX) {
            return Some(path.to_owned());
        }
        let prefix = id.strip_prefix(DIR_PREFIX).map(|d| format!("{d}/"));
        self.kinds.keys().filter(|p| prefix.as_ref().is_none_or(|d| p.starts_with(d.as_str()))).min().cloned()
    }

    /// The file tree's context menu, as IntelliJ's `SavedPatchesChangesBrowser`:
    /// Show Diff, Show Diff in a New Tab and Compare with Local.
    fn file_menu(menu: PopupMenu, entity: &Entity<Self>, id: &str, cx: &App) -> PopupMenu {
        let this = entity.read(cx);
        let first = this.first_file_of(id);
        let local = first.as_ref().zip(this.owner(cx)).is_some_and(|(f, r)| r.root().join(f).is_file());
        let id = first.map(|f| format!("{FILE_PREFIX}{f}"));
        let with = |f: fn(&mut StashView, DiffSource, &mut Context<StashView>)| {
            let (entity, id) = (entity.clone(), id.clone());
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                entity.update(cx, |this, cx| {
                    if let Some(source) = this.file_diff(id.as_deref(), cx) {
                        f(this, source, cx)
                    }
                })
            }
        };
        let none = id.is_none();
        menu.item(crate::ui::file_menus::action_entry("Show Diff", "changes_view::ShowDiff", cx).icon(Icon::new(icons::VCS_DIFF)).disabled(none).on_click(with(|_, source, cx| cx.emit(StashEvent::ShowDiff(source)))))
            .item(crate::ui::file_menus::entry("Show Diff in a New Tab", "").icon(Icon::new(icons::VCS_DIFF)).disabled(none).on_click(with(|_, source, cx| cx.emit(StashEvent::OpenDiffInNewTab(source)))))
            .item(crate::ui::file_menus::entry("Compare with Local", "").disabled(none || !local).on_click(with(|_, source, cx| {
                if let DiffSource::Commit { hash, path, .. } = source {
                    cx.emit(StashEvent::ShowDiff(DiffSource::Between { old: hash, new: None, path, old_path: None }));
                }
            })))
    }

    /// Escape in the diff preview closes it and comes back here.
    pub fn focus_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.update(cx, |tree, cx| tree.focus(window, cx));
    }

    fn owner(&self, cx: &App) -> Option<crate::git::Repository> {
        self.selected.and_then(|ix| self.owners.get(ix)).map(|(r, _)| r.clone()).or_else(|| self.model.read(cx).repository().cloned())
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let repositories: Vec<(crate::git::Repository, String)> =
            model.repositories().into_iter().map(|r| { let label = model.root_label(r.root()); (r, label) }).collect();
        self._load = Some(cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(async move {
                    let mut stashes = Vec::new();
                    let mut owners = Vec::new();
                    for (repository, label) in repositories {
                        for stash in ops::stash_list(&repository).unwrap_or_default() {
                            stashes.push(stash);
                            owners.push((repository.clone(), label.clone()));
                        }
                    }
                    (stashes, owners)
                })
                .await;
            this.update(cx, |this, cx| {
                let previous = this.selected.and_then(|ix| this.stashes.get(ix)).map(|s| s.hash.clone());
                (this.stashes, this.owners) = listed;
                let ix = previous.and_then(|h| this.stashes.iter().position(|s| s.hash == h));
                this.select(ix.or(if this.stashes.is_empty() { None } else { Some(0) }), cx);
            })
            .ok();
        }));
    }

    fn select(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        self.selected = ix;
        self.kinds.clear();
        self.last_file = None;
        let Some(stash) = ix.and_then(|ix| self.stashes.get(ix)).cloned() else {
            self.files.update(cx, |tree, cx| tree.set_items(Vec::new(), cx));
            cx.notify();
            return;
        };
        let Some(repository) = self.owner(cx) else { return };
        self._load = Some(cx.spawn(async move |this, cx| {
            let changes = cx
                .background_spawn(async move { ops::stash_files(&repository, &stash.name).unwrap_or_default() })
                .await;
            this.update(cx, |this, cx| {
                this.kinds = changes.iter().map(|c| (c.path.clone(), c.kind)).collect();
                let items = common::file_tree(changes.into_iter().map(|c| c.path), "");
                this.files.update(cx, |tree, cx| tree.set_items(items, cx));
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn drop_stash(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stash) = self.selected.and_then(|ix| self.stashes.get(ix)).cloned() else { return };
        let entity = cx.entity();
        dialogs::confirm(
            "Drop Stash",
            format!("Do you want to remove {}?\n{}", stash.name, stash.message),
            "Drop",
            move |cx| entity.update(cx, |this, cx| this.stash_op("Drop Stash", "drop", cx)),
            window,
            cx,
        );
    }

    fn clear(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stashes.is_empty() {
            return;
        }
        let model = self.model.clone();
        // (The selected stash's root, in a multi-root project.)
        let Some(repository) = self.owner(cx) else { return };
        let count = if self.owners.is_empty() { self.stashes.len() } else { self.owners.iter().filter(|(r, _)| r.root() == repository.root()).count() };
        let stashes = if count == 1 { "the stash".to_owned() } else { format!("all {count} stashes") };
        dialogs::confirm(
            "Clear Stashes",
            format!("Do you want to remove {stashes}? This can't be undone."),
            "Clear",
            move |cx| {
                let repository = repository.clone();
                model.update(cx, |m, cx| {
                    m.run_operation_in(repository, "Clear Stashes", |repo| {
                        repo.run(["stash", "clear"])?;
                        Ok("All stashes removed".into())
                    }, cx)
                })
            },
            window,
            cx,
        );
    }

    fn unstash_as(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stash) = self.selected.and_then(|ix| self.stashes.get(ix)).cloned() else { return };
        self.focus_owner(cx);
        dialogs::unstash_as(self.model.clone(), stash.name, stash.message, window, cx);
    }

    fn stash_op(&self, title: &'static str, verb: &'static str, cx: &mut Context<Self>) {
        let Some(stash) = self.selected.and_then(|ix| self.stashes.get(ix)).cloned() else { return };
        let Some(repository) = self.owner(cx) else { return };
        self.model.update(cx, |model, cx| {
            model.run_operation_in(repository, title, move |repo| {
                repo.run(["stash", verb, &stash.name])?;
                Ok(format!("{title}: {}", stash.message))
            }, cx)
        });
    }
}

impl Render for StashView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let has_selection = self.selected.is_some();
        let entity = cx.entity();

        let mut list = v_flex();
        let multi = self.model.read(cx).is_multi_root();
        for (ix, stash) in self.stashes.iter().enumerate() {
            let selected = self.selected == Some(ix);
            // A root's name over its stashes.
            let root = self.owners.get(ix).map(|(r, label)| (r.root(), label));
            if multi && root.is_some() && (ix == 0 || self.owners.get(ix - 1).map(|(r, _)| r.root()) != root.map(|(r, _)| r)) {
                list = list.child(
                    h_flex()
                        .h(px(row_height() + 2.))
                        .px_2()
                        .gap_1p5()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(Icon::new(icons::VCS_SHELVE).small().text_color(palette.text_secondary))
                        .child(root.map(|(_, l)| l.clone()).unwrap_or_default()),
                );
            }
            let menu_entity = entity.clone();
            list = list.child(
                h_flex()
                    .id(SharedString::from(format!("stash-{}", stash.hash)))
                    .h(px(row_height() + 4.))
                    .pl(px(if multi { 24. } else { 8. }))
                    .pr_2()
                    .gap_2()
                    .text_sm()
                    .when(selected, |el| el.bg(palette.selection))
                    .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(Some(ix), cx)))
                    // A right-click selects the row (and shows its files) first.
                    .on_mouse_down(
                        gpui_kit::MouseButton::Right,
                        cx.listener(move |this, _, _, cx| {
                            if this.selected != Some(ix) {
                                this.select(Some(ix), cx)
                            }
                        }),
                    )
                    .context_menu(move |menu, _, _| {
                        let (a, p, d) = (menu_entity.clone(), menu_entity.clone(), menu_entity.clone());
                        let (u, c) = (menu_entity.clone(), menu_entity.clone());
                        menu.item(PopupMenuItem::new("Apply").on_click(move |_, _, cx| {
                            a.update(cx, |this, cx| {
                                this.selected = Some(ix);
                                this.stash_op("Apply Stash", "apply", cx)
                            })
                        }))
                        .item(PopupMenuItem::new("Pop").on_click(move |_, _, cx| {
                            p.update(cx, |this, cx| {
                                this.selected = Some(ix);
                                this.stash_op("Pop Stash", "pop", cx)
                            })
                        }))
                        .item(PopupMenuItem::new("Unstash As…").on_click(move |_, window, cx| {
                            u.update(cx, |this, cx| {
                                this.selected = Some(ix);
                                this.unstash_as(window, cx)
                            })
                        }))
                        .separator()
                        .item(PopupMenuItem::new("Drop…").on_click(move |_, window, cx| {
                            d.update(cx, |this, cx| {
                                this.selected = Some(ix);
                                this.drop_stash(window, cx)
                            })
                        }))
                        .item(PopupMenuItem::new("Clear…").on_click(move |_, window, cx| {
                            c.update(cx, |this, cx| {
                                // The right-clicked stash's repository.
                                this.selected = Some(ix);
                                this.clear(window, cx)
                            })
                        }))
                    })
                    .child(Icon::new(icons::VCS_SHELVE).small().text_color(palette.text_secondary))
                    .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(stash.message.clone()))
                    .when_some(stash.branch.clone(), |el, branch| {
                        el.child(div().text_xs().text_color(palette.ref_local).child(branch))
                    })
                    .child(div().text_xs().text_color(palette.text_secondary).child(common::format_date(stash.time))),
            );
        }
        if self.stashes.is_empty() {
            list = list.child(div().p_3().text_sm().text_color(palette.text_secondary).child("No stashes"));
        }

        let kinds = self.kinds.clone();
        let tree_palette = palette.clone();
        let open_entity = cx.entity();
        let files = tree(&self.files, {
            let tree_state = self.files.clone();
            move |ix, entry, _, _, _| {
            let palette = &tree_palette;
            let item = entry.item();
            let path = item.id.strip_prefix(FILE_PREFIX).map(str::to_owned);
            let color = path.as_ref().and_then(|p| kinds.get(p)).map_or(palette.text, |k| common::change_color(*k, palette));
            let open = open_entity.clone();
            let (menu_entity, menu_id) = (open_entity.clone(), item.id.to_string());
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
            .child(
                h_flex()
                    .h(px(crate::ui::common::toolbar_height()))
                    .px_1()
                    .gap_0p5()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(tool_button("stash-new", icons::ADD, "Stash Changes…").on_click(cx.listener(
                        |this, _, window, cx| dialogs::stash(this.model.clone(), window, cx),
                    )))
                    .child(tool_button("stash-apply", icons::CHECKED, "Apply").disabled(!has_selection).on_click(
                        cx.listener(|this, _, _, cx| this.stash_op("Apply Stash", "apply", cx)),
                    ))
                    .child(tool_button("stash-pop", icons::VCS_PUSH, "Pop").disabled(!has_selection).on_click(
                        cx.listener(|this, _, _, cx| this.stash_op("Pop Stash", "pop", cx)),
                    ))
                    .child(tool_button("stash-unstash-as", icons::BRANCH, "Unstash As…").disabled(!has_selection).on_click(
                        cx.listener(|this, _, window, cx| this.unstash_as(window, cx)),
                    ))
                    .child(tool_button("stash-drop", icons::CLOSE, "Drop…").disabled(!has_selection).on_click(
                        cx.listener(|this, _, window, cx| this.drop_stash(window, cx)),
                    ))
                    .child(tool_button("stash-clear", icons::DELETE, "Clear…").disabled(self.stashes.is_empty()).on_click(
                        cx.listener(|this, _, window, cx| this.clear(window, cx)),
                    ))
                    .child(tool_button("stash-refresh", icons::REFRESH, "Refresh").on_click(cx.listener(
                        |this, _, _, cx| this.reload(cx),
                    ))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    v_resizable("stash-split")
                        .child(resizable_panel().child(div().id("stash-list").size_full().overflow_y_scrollbar().child(list)))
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
