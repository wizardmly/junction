//! The Bookmarks tool window (Alt+2), as IntelliJ's: the project's
//! bookmark list, named after the project, with a node per file (its name
//! and directory) and its line bookmarks below it ("42: ", IntelliJ's
//! `LineNode` under a `FileNode`, grouped by file by default). Double-click
//! or Enter goes to a bookmark, Delete removes it.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::bookmarks::{Bookmark, Bookmarks};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common::tool_button;

const ROW: f32 = 22.;
const INDENT: f32 = 16.;

pub enum BookmarksEvent {
    Open(Bookmark),
    Hide,
}

/// A file with bookmarks: its own (a file bookmark) and its lines'.
struct FileEntry {
    path: String,
    name: SharedString,
    dir: SharedString,
    file_bookmark: Option<Bookmark>,
    lines: Vec<Bookmark>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    List,
    File(usize),
    Line(usize, usize),
}

impl Row {
    fn depth(self) -> usize {
        match self {
            Row::List => 0,
            Row::File(_) => 1,
            Row::Line(..) => 2,
        }
    }
}

pub struct BookmarksView {
    project: Rc<dyn Fn(&App) -> Option<PathBuf>>,
    files: Vec<FileEntry>,
    list_collapsed: bool,
    collapsed: HashSet<String>,
    rows: Vec<Row>,
    selected: Option<Row>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<BookmarksEvent> for BookmarksView {}

impl Focusable for BookmarksView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The project's bookmarks by file, files in the order their first
/// bookmark was added and each file's lines in theirs.
fn by_file(list: &[Bookmark], root: Option<&Path>) -> Vec<(String, Option<Bookmark>, Vec<Bookmark>)> {
    let mut out: Vec<(String, Option<Bookmark>, Vec<Bookmark>)> = Vec::new();
    for b in list.iter().filter(|b| b.in_project(root)) {
        let at = match out.iter().position(|(f, ..)| *f == b.file) {
            Some(at) => at,
            None => {
                out.push((b.file.clone(), None, Vec::new()));
                out.len() - 1
            }
        };
        if b.whole_file {
            out[at].1 = Some(b.clone());
        } else {
            out[at].2.push(b.clone());
        }
    }
    out
}

impl BookmarksView {
    pub fn new(project: Rc<dyn Fn(&App) -> Option<PathBuf>>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.observe_global::<Bookmarks>(|this, cx| this.refresh(cx))];
        let mut this = Self {
            project,
            files: Vec::new(),
            list_collapsed: false,
            collapsed: HashSet::new(),
            rows: Vec::new(),
            selected: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.refresh(cx);
        this
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let root = (self.project)(cx);
        let keep = self.selected.and_then(|row| self.bookmark(row)).map(|b| (b.file.clone(), b.place()));
        self.files = by_file(&Bookmarks::get(cx).list, root.as_deref())
            .into_iter()
            .map(|(path, file_bookmark, lines)| {
                let (name, dir) = crate::ui::item_tree::name_and_dir(Path::new(&path), root.as_deref());
                FileEntry { path, name, dir, file_bookmark, lines }
            })
            .collect();
        self.rebuild();
        self.selected = keep.and_then(|(file, place)| self.rows.iter().copied().find(|r| self.bookmark(*r).is_some_and(|b| b.file == file && b.place() == place)));
        cx.notify();
    }

    fn rebuild(&mut self) {
        self.rows.clear();
        if self.files.is_empty() {
            return;
        }
        self.rows.push(Row::List);
        if self.list_collapsed {
            return;
        }
        for (f, file) in self.files.iter().enumerate() {
            self.rows.push(Row::File(f));
            if !self.collapsed.contains(&file.path) {
                self.rows.extend((0..file.lines.len()).map(|l| Row::Line(f, l)));
            }
        }
    }

    /// The bookmark a row stands for: a line's, or a file's own.
    fn bookmark(&self, row: Row) -> Option<&Bookmark> {
        match row {
            Row::List => None,
            Row::File(f) => self.files.get(f)?.file_bookmark.as_ref(),
            Row::Line(f, l) => self.files.get(f)?.lines.get(l),
        }
    }

    fn expandable(&self, row: Row) -> bool {
        match row {
            Row::List => true,
            Row::File(f) => !self.files[f].lines.is_empty(),
            Row::Line(..) => false,
        }
    }

    fn is_collapsed(&self, row: Row) -> bool {
        match row {
            Row::List => self.list_collapsed,
            Row::File(f) => self.collapsed.contains(&self.files[f].path),
            Row::Line(..) => false,
        }
    }

    fn set_collapsed(&mut self, row: Row, collapsed: bool, cx: &mut Context<Self>) {
        match row {
            Row::List => self.list_collapsed = collapsed,
            Row::File(f) => {
                let path = self.files[f].path.clone();
                if collapsed {
                    self.collapsed.insert(path);
                } else {
                    self.collapsed.remove(&path);
                }
            }
            Row::Line(..) => return,
        }
        self.rebuild();
        cx.notify();
    }

    /// Opens a bookmark; a file node without its own opens the file.
    fn open(&mut self, row: Row, cx: &mut Context<Self>) {
        let bookmark = match row {
            Row::File(f) => Some(self.files[f].file_bookmark.clone().unwrap_or_else(|| Bookmark { file: self.files[f].path.clone(), line: 0, mnemonic: None, text: String::new(), whole_file: true, description: String::new() })),
            _ => self.bookmark(row).cloned(),
        };
        if let Some(bookmark) = bookmark {
            cx.emit(BookmarksEvent::Open(bookmark));
        }
    }

    /// Delete: the selected bookmark, or all of a file's.
    fn delete(&mut self, row: Row, cx: &mut Context<Self>) {
        let doomed: Vec<(String, Option<u32>)> = match row {
            Row::List => return,
            Row::File(f) => self.files[f].file_bookmark.iter().chain(&self.files[f].lines).map(|b| (b.file.clone(), b.place())).collect(),
            Row::Line(..) => self.bookmark(row).map(|b| vec![(b.file.clone(), b.place())]).unwrap_or_default(),
        };
        let at = self.rows.iter().position(|r| *r == row);
        Bookmarks::update(cx, |b| b.list.retain(|bm| !doomed.contains(&(bm.file.clone(), bm.place()))));
        self.refresh(cx);
        // The row that took its place, as a tree selects after a removal.
        self.selected = at.and_then(|at| self.rows.get(at).or_else(|| self.rows.last()).copied());
        cx.notify();
    }

    fn select(&mut self, row: Row, cx: &mut Context<Self>) {
        self.selected = Some(row);
        if let Some(ix) = self.rows.iter().position(|r| *r == row) {
            self.scroll.scroll_to_item(ix, gpui_kit::ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let at = self.selected.and_then(|s| self.rows.iter().position(|r| *r == s));
        match event.keystroke.key.as_str() {
            "down" => {
                let ix = at.map_or(0, |i| (i + 1).min(self.rows.len().saturating_sub(1)));
                if let Some(row) = self.rows.get(ix).copied() {
                    self.select(row, cx);
                }
            }
            "up" => {
                let ix = at.map_or(0, |i| i.saturating_sub(1));
                if let Some(row) = self.rows.get(ix).copied() {
                    self.select(row, cx);
                }
            }
            "enter" | "f4" => {
                if let Some(row) = self.selected {
                    self.open(row, cx);
                }
            }
            "delete" | "backspace" => {
                if let Some(row) = self.selected {
                    self.delete(row, cx);
                }
            }
            "right" => {
                let (Some(row), Some(at)) = (self.selected, at) else { return };
                if self.expandable(row) {
                    if self.is_collapsed(row) {
                        self.set_collapsed(row, false, cx);
                    } else if let Some(next) = self.rows.get(at + 1).copied() {
                        self.select(next, cx);
                    }
                }
            }
            "left" => {
                let (Some(row), Some(at)) = (self.selected, at) else { return };
                if self.expandable(row) && !self.is_collapsed(row) {
                    self.set_collapsed(row, true, cx);
                } else if let Some(parent) = self.rows[..at].iter().rev().find(|r| r.depth() + 1 == row.depth()).copied() {
                    self.select(parent, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// A bookmark's mark: its mnemonic in a box, or the bookmark icon.
    fn mark(bookmark: &Bookmark, cx: &App) -> AnyElement {
        let palette = cx.palette().clone();
        match bookmark.mnemonic {
            Some(m) => div()
                .size(px(14.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .border_1()
                .border_color(palette.text_secondary)
                .text_size(px(10.))
                .child(m.to_string())
                .into_any_element(),
            None => Icon::new(icons::TW_BOOKMARKS).xsmall().into_any_element(),
        }
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = cx.palette().clone();
        let focused = self.focus.contains_focused(window, cx);
        let project = (self.project)(cx).and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "Bookmarks".into());
        range
            .filter_map(|ix| self.rows.get(ix).copied().map(|r| (ix, r)))
            .map(|(ix, row)| {
                let selected = self.selected == Some(row);
                let expandable = self.expandable(row);
                let collapsed = self.is_collapsed(row);
                let content: Vec<AnyElement> = match row {
                    Row::List => vec![Icon::new(icons::TW_BOOKMARKS).xsmall().into_any_element(), div().child(project.clone()).into_any_element()],
                    Row::File(f) => {
                        let file = &self.files[f];
                        let mut parts = Vec::new();
                        if let Some(b) = &file.file_bookmark {
                            parts.push(Self::mark(b, cx));
                        }
                        parts.push(crate::ui::common::file_icon(&file.name).xsmall().into_any_element());
                        parts.push(div().child(file.name.clone()).into_any_element());
                        if let Some(b) = file.file_bookmark.as_ref().filter(|b| !b.description.is_empty()) {
                            parts.push(div().pl_1().child(b.description.clone()).into_any_element());
                        }
                        parts.push(div().pl_1().text_color(palette.text_secondary).child(file.dir.clone()).into_any_element());
                        parts
                    }
                    Row::Line(f, l) => {
                        let b = &self.files[f].lines[l];
                        let mut parts = vec![Self::mark(b, cx), div().text_color(palette.text_secondary).child(format!("{}: ", b.line + 1)).into_any_element()];
                        // The description first, then the line's text greyed.
                        if !b.description.is_empty() {
                            parts.push(div().pr_1().child(b.description.clone()).into_any_element());
                        }
                        parts.push(div().when(!b.description.is_empty(), |el| el.text_color(palette.text_secondary)).child(b.text.clone()).into_any_element());
                        parts
                    }
                };
                h_flex()
                    .id(("bookmarks-row", ix))
                    .h(px(ROW))
                    .w_full()
                    .pl(px(4. + INDENT * row.depth() as f32))
                    .gap_1()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .when(selected, |el| el.bg(if focused { palette.selection } else { palette.selection_inactive }))
                    .when(!selected, |el| el.hover(|el| el.bg(palette.hover)))
                    .child(
                        div()
                            .id(("bookmarks-chevron", ix))
                            .w(px(16.))
                            .flex_none()
                            .when(expandable, |el| {
                                el.child(Icon::new(if collapsed { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }).xsmall()).on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let collapsed = this.is_collapsed(row);
                                    this.set_collapsed(row, !collapsed, cx);
                                }))
                            }),
                    )
                    .children(content)
                    .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.selected = Some(row);
                        if event.click_count() >= 2 {
                            if row == Row::List {
                                this.set_collapsed(row, !this.list_collapsed, cx);
                            } else {
                                this.open(row, cx);
                            }
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }
}

impl Render for BookmarksView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let header = h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_2()
            .gap_1()
            .flex_shrink_0()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Bookmarks"))
            .child(div().flex_1())
            .child(tool_button("bookmarks-hide", icons::HIDE, "Hide").on_click(cx.listener(|_, _, _, cx| cx.emit(BookmarksEvent::Hide))));
        let body = if self.rows.is_empty() {
            // IntelliJ's status text (BookmarkBundle), as the popup shows it.
            let shortcut = {
                let keymap = cx.key_bindings();
                let keymap = keymap.borrow();
                keymap
                    .bindings_for_action(&crate::ui::file_editor::ToggleBookmark)
                    .last()
                    .map(|b| b.keystrokes().iter().map(|k| gpui_kit::component::kbd::Kbd::format(k.inner())).collect::<Vec<_>>().join(" "))
            };
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(palette.text_secondary)
                .child("No bookmarks added.")
                .child(match shortcut {
                    Some(shortcut) => format!("Add Bookmark ({shortcut}) to code lines,"),
                    None => "Add Bookmark to code lines,".to_owned(),
                })
                .child("symbols, files, and directories.")
                .into_any_element()
        } else {
            uniform_list("bookmarks-rows", self.rows.len(), cx.processor(Self::render_rows)).track_scroll(&self.scroll).size_full().into_any_element()
        };
        v_flex()
            .size_full()
            .bg(palette.panel)
            .child(header)
            .child(div().flex_1().min_h_0().text_sm().track_focus(&self.focus).on_key_down(cx.listener(Self::on_key)).child(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(file: &str, line: Option<u32>) -> Bookmark {
        Bookmark { file: file.into(), line: line.unwrap_or(0), mnemonic: None, text: String::new(), whole_file: line.is_none(), description: String::new() }
    }

    #[test]
    fn groups_by_file_in_the_order_added() {
        let list = vec![mark("/p/b.kt", Some(9)), mark("/p/a.kt", Some(3)), mark("/p/b.kt", Some(2)), mark("/p/a.kt", None), mark("/other/c.kt", Some(1))];
        let files = by_file(&list, Some(Path::new("/p")));
        let names: Vec<&str> = files.iter().map(|(f, ..)| f.as_str()).collect();
        assert_eq!(&names[..2], ["/p/b.kt", "/p/a.kt"]);
        assert_eq!(files[0].2.iter().map(|b| b.line).collect::<Vec<_>>(), vec![9, 2]);
        assert!(files[0].1.is_none() && files[1].1.is_some());
        assert_eq!(files[1].2.len(), 1);
    }
}
