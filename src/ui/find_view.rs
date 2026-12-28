//! The Find tool window (Alt+3): one tab per search, as IntelliJ's usage
//! view. Find Usages groups by kind; Find in Files lists "Found Occurrences"
//! by directory › file › line and can replace; Search Everywhere results land
//! here as a plain list.

use std::collections::{BTreeMap, HashSet};
use crate::ui::as_icons as icons;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use std::path::PathBuf;
use crate::index::nav::SearchProgress;

use gpui_kit::component::{
    Disableable as _, Icon, Selectable as _, Sizable as _, WindowExt as _, h_flex,
    button::{Button, ButtonVariants as _},
    input::{Editor, EditorState},
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Task, UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, relative, uniform_list,
};

use crate::domain::rename::Occurrence;
use crate::domain::tree_keys::{TreeMove, TreeRow, tree_move};
use crate::index::nav::{Target, Usage};
use crate::index::service::CodeIndex;
use crate::index::text_search::{SearchResult, TextMatch};
use crate::theme::ActivePalette as _;
use crate::ui::common::{self, row_height, tool_button};
use crate::ui::find_popup::{FindRequest, highlighted, target_of};
use crate::ui::navigate::OpenTarget;

/// A Search Everywhere result shown in the Find window.
#[derive(Clone)]
pub struct FoundItem {
    pub title: String,
    /// A deprecated declaration's title is struck through.
    pub deprecated: bool,
    pub detail: String,
    pub icon: Icon,
    pub target: Target,
}

enum Content {
    /// The searched word, and its usages. Shared, not copied, by each frame.
    Usages(String, Rc<Vec<Usage>>),
    Text { request: FindRequest, result: Rc<SearchResult> },
    Items(Rc<Vec<FoundItem>>),
}

/// A refactoring's preview (IntelliJ's Refactoring Preview): the changes,
/// shown as usages, and what Do Refactor runs with the ones not excluded.
#[derive(Clone)]
pub struct Refactoring {
    pub occurrences: Vec<Occurrence>,
    pub run: Rc<dyn Fn(Vec<Occurrence>, &mut Window, &mut gpui_kit::App)>,
}

struct FindTab {
    refactoring: Option<Refactoring>,
    title: String,
    header: String,
    content: Content,
    /// Each usage's range in its row's text, when known.
    marks: Rc<Vec<Option<Range<usize>>>>,
    searching: bool,
    collapsed: HashSet<String>,
    /// Results left out of a replacement or refactoring, shown struck
    /// through (Exclude), and taken off the list (Remove).
    excluded: HashSet<usize>,
    removed: HashSet<usize>,
    selected: Option<usize>,
    _task: Option<Task<()>>,
    /// Stops a Find Usages when its tab is closed or replaced, and shows
    /// how far it is.
    cancel: Option<CancelOnDrop>,
}

struct CancelOnDrop(Arc<SearchProgress>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancelled.store(true, Ordering::Relaxed);
    }
}

pub enum FindViewEvent {
    FilesChanged(Vec<String>),
    /// Hide, or the last tab closed: the tool window goes away.
    Hide,
}

impl EventEmitter<OpenTarget> for FindView {}
impl EventEmitter<FindViewEvent> for FindView {}

pub struct FindView {
    index: Entity<CodeIndex>,
    tabs: Vec<FindTab>,
    active: usize,
    group_by_directory: bool,
    /// Preview Source: the selected result's file beside the list.
    show_preview: bool,
    /// The previewed file, and the result it shows.
    preview: Option<(String, Entity<EditorState>)>,
    previewed: Option<Target>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl Focusable for FindView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

const WINDOW_LIMIT: usize = 20_000;

/// The tab searching with `progress`, if it still is.
fn searching_tab<'a>(tabs: &'a mut [FindTab], progress: &Arc<SearchProgress>) -> Option<&'a mut FindTab> {
    tabs.iter_mut().find(|t| t.searching && t.cancel.as_ref().is_some_and(|c| Arc::ptr_eq(&c.0, progress)))
}

/// Puts the files checked so far in the header of the tab searching with
/// `progress`, and lists the uses they have, until it is done or gone.
fn show_progress(progress: Arc<SearchProgress>, word_at: Option<String>, root: Option<PathBuf>, cx: &mut Context<FindView>) {
    cx.spawn(async move |this, cx| {
        let (mut ticks, mut listed) = (0, 0);
        loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            ticks += 1;
            let searching = this.update(cx, |this, cx| {
                let Some(tab) = searching_tab(&mut this.tabs, &progress) else { return false };
                let (done, total) = (progress.done.load(Ordering::Relaxed), progress.total.load(Ordering::Relaxed));
                if total > 0 {
                    tab.header = format!("Searching… {done} of {total} files checked");
                    cx.notify();
                }
                true
            });
            if !searching.unwrap_or(false) {
                break;
            }
            // Only for a search that takes a while: a quick one would flash
            // its list, then regroup it by usage type.
            if ticks < 3 {
                continue;
            }
            let Some(mut usages) = progress.found.lock().ok().filter(|f| f.len() > listed).map(|f| f.clone()) else { continue };
            listed = usages.len();
            let (word, root) = (word_at.clone().unwrap_or_default(), root.clone());
            let (usages, marks) = cx
                .background_spawn(async move {
                    usages.sort_by(|a, b| (a.group != "Declarations", &a.group, &a.path, a.line, a.col).cmp(&(b.group != "Declarations", &b.group, &b.path, b.line, b.col)));
                    let marks = root.map(|root| crate::index::nav::usage_ranges(&root, &usages, &word)).unwrap_or_default();
                    (usages, marks)
                })
                .await;
            let word = word_at.clone().unwrap_or_default();
            this.update(cx, |this, cx| {
                this.list_usages(&progress, word, usages, marks, cx);
            })
            .ok();
        }
    })
    .detach();
}

#[derive(Clone, PartialEq)]
enum Row {
    Root(String),
    Group(String, usize),
    Dir(String, usize),
    /// `key`: what it is folded by, as a file may be in several groups.
    File { path: String, count: usize, indent: usize, key: String },
    Usage(usize, usize),
    Text(usize, usize),
    Item(usize),
}

impl FindView {
    pub fn new(index: Entity<CodeIndex>, cx: &mut Context<Self>) -> Self {
        Self { index, tabs: Vec::new(), active: 0, group_by_directory: true, show_preview: true, preview: None, previewed: None, focus: cx.focus_handle(), scroll: UniformListScrollHandle::new() }
    }

    fn place(&mut self, tab: FindTab, new_tab: bool) -> usize {
        // A pinned-less IntelliJ usage view reuses the current tab unless asked not to.
        if new_tab || self.tabs.is_empty() {
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        } else {
            self.tabs[self.active] = tab;
        }
        self.active
    }

    fn empty_tab(title: String, content: Content) -> FindTab {
        FindTab {
            refactoring: None,
            title,
            header: "Searching…".into(),
            content,
            marks: Rc::default(),
            searching: true,
            collapsed: HashSet::new(),
            excluded: HashSet::new(),
            removed: HashSet::new(),
            // As in IntelliJ (`TreeUtil.promiseSelectFirst`).
            selected: Some(0),
            _task: None,
            cancel: None,
        }
    }

    /// The uses found so far by the search of `progress`.
    fn list_usages(&mut self, progress: &Arc<SearchProgress>, word: String, usages: Vec<Usage>, marks: Vec<Option<Range<usize>>>, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|t| t.searching && t.cancel.as_ref().is_some_and(|c| Arc::ptr_eq(&c.0, progress))) else { return };
        if !word.is_empty() {
            self.tabs[ix].title = format!("Usages of {word}");
        }
        self.replace_usages(ix, word, usages, marks);
        cx.notify();
    }

    /// Sets the usages of a tab, keeping what was selected and removed.
    fn replace_usages(&mut self, ix: usize, word: String, usages: Vec<Usage>, marks: Vec<Option<Range<usize>>>) {
        let selected = self.tabs[ix].selected.filter(|_| ix == self.active).and_then(|s| self.rows().get(s).cloned());
        let tab = &mut self.tabs[ix];
        let place = |u: &Usage| (u.path.clone(), u.line, u.col);
        let (mut at, mut removed) = (None, HashSet::new());
        if let Content::Usages(_, old) = &tab.content {
            if let Some(Row::Usage(i, _)) = selected {
                at = old.get(i).map(&place);
            }
            removed = tab.removed.iter().filter_map(|i| old.get(*i).map(&place)).collect();
        }
        tab.removed = (0..usages.len()).filter(|i| removed.contains(&place(&usages[*i]))).collect();
        let found = at.and_then(|at| usages.iter().position(|u| place(u) == at));
        tab.content = Content::Usages(word, Rc::new(usages));
        tab.marks = Rc::new(marks);
        if let Some(found) = found
            && let Some(row) = self.rows().iter().position(|r| matches!(r, Row::Usage(i, _) if *i == found))
        {
            self.tabs[ix].selected = Some(row);
        }
    }

    pub fn find_usages(&mut self, path: String, text: String, offset: usize, cx: &mut Context<Self>) {
        let word_at = crate::index::nav::name_at(crate::index::lang::Lang::from_path(&path), &text, offset).map(|(word, _)| word);
        let progress = Arc::new(SearchProgress::default());
        let task = self.index.read(cx).usages_reporting(path, text, offset, progress.clone(), cx);
        let root = self.index.read(cx).root().map(|root| root.to_path_buf());
        let ix = self.place(Self::empty_tab("Usages".into(), Content::Usages(String::new(), Rc::default())), false);
        let task = cx.spawn(async move |this, cx| {
            let (word, usages) = task.await;
            // Where each usage is on its line, off the main thread: it reads the files.
            let (word, usages, marks) = cx
                .background_spawn(async move {
                    let marks = root.map(|root| crate::index::nav::usage_ranges(&root, &usages, &word)).unwrap_or_default();
                    (word, usages, marks)
                })
                .await;
            this.update(cx, |this, cx| {
                let Some(tab) = this.tabs.get_mut(ix) else { return };
                tab.searching = false;
                tab.title = if word.is_empty() { "Usages".into() } else { format!("Usages of {word}") };
                tab.header = if word.is_empty() { "Nothing to search for at the caret".into() } else { format!("Usages of {word} — {}", plural(usages.len(), "result")) };
                this.replace_usages(ix, word, usages, marks);
                cx.notify();
            })
            .ok();
        });
        self.tabs[ix]._task = Some(task);
        self.tabs[ix].cancel = Some(CancelOnDrop(progress.clone()));
        let root = self.index.read(cx).root().map(|root| root.to_path_buf());
        show_progress(progress, word_at, root, cx);
        cx.notify();
    }

    pub fn find_text(&mut self, request: FindRequest, cx: &mut Context<Self>) {
        let title = format!("{} '{}'", if request.replacement.is_some() { "Replace" } else { "Find" }, request.query.text.replace('\n', "↵"));
        let new_tab = request.new_tab;
        let ix = self.place(Self::empty_tab(title, Content::Text { request: request.clone(), result: Rc::default() }), new_tab);
        self.run_text(ix, Default::default(), cx);
    }

    /// Searches (again). `left_out`: the (path, line's text) of results to
    /// exclude and to remove once found.
    fn run_text(&mut self, ix: usize, left_out: (HashSet<(String, String)>, HashSet<(String, String)>), cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(ix) else { return };
        let Content::Text { request, .. } = &tab.content else { return };
        let request = request.clone();
        tab.searching = true;
        tab.header = "Searching…".into();
        let task = self.index.read(cx).find_text(request.query.clone(), request.scope.clone(), WINDOW_LIMIT, Arc::new(AtomicBool::new(false)), cx);
        let task = cx.spawn(async move |this, cx| {
            let found = task.await;
            this.update(cx, |this, cx| {
                let Some(tab) = this.tabs.get_mut(ix) else { return };
                tab.searching = false;
                let Content::Text { request, result } = &mut tab.content else { return };
                match found {
                    Ok(found) => {
                        let plus = if found.truncated { "+" } else { "" };
                        // The header is one line.
                        let one_line = |s: &str| s.replace('\n', "↵");
                        tab.header = match &request.replacement {
                            Some(r) => format!("Occurrences of '{}' to be replaced with '{}' in {} — {}{plus} {}", one_line(&request.query.text), one_line(r), request.scope_label, found.matches.len(), if found.matches.len() == 1 { "result" } else { "results" }),
                            None => format!("Occurrences of '{}' in {} — {}{plus} {}", one_line(&request.query.text), request.scope_label, found.matches.len(), if found.matches.len() == 1 { "result" } else { "results" }),
                        };
                        let find = |of: &HashSet<(String, String)>| -> HashSet<usize> {
                            if of.is_empty() {
                                return HashSet::new();
                            }
                            (0..found.matches.len()).filter(|&i| of.contains(&(found.matches[i].path.clone(), found.matches[i].text.clone()))).collect()
                        };
                        (tab.excluded, tab.removed) = (find(&left_out.0), find(&left_out.1));
                        *result = Rc::new(found);
                    }
                    Err(error) => {
                        tab.header = if error.is_empty() { "Nothing to search for".into() } else { error };
                        *result = Rc::default();
                    }
                }
                cx.notify();
            })
            .ok();
        });
        self.tabs[ix]._task = Some(task);
        cx.notify();
    }

    pub fn show_items(&mut self, title: String, items: Vec<FoundItem>, cx: &mut Context<Self>) {
        let mut tab = Self::empty_tab(title.clone(), Content::Items(Rc::default()));
        tab.searching = false;
        tab.header = format!("{title} — {}", plural(items.len(), "result"));
        tab.content = Content::Items(Rc::new(items));
        self.place(tab, true);
        cx.notify();
    }

    /// Rename's Preview: the occurrences of `word` to change, code first,
    /// in a tab of their own with Do Refactor and Cancel.
    pub fn show_refactoring(&mut self, word: String, header: String, mut occurrences: Vec<Occurrence>, run: Rc<dyn Fn(Vec<Occurrence>, &mut Window, &mut gpui_kit::App)>, cx: &mut Context<Self>) {
        occurrences.sort_by_key(|o| !o.code);
        let usages = occurrences
            .iter()
            .map(|o| Usage { path: o.path.clone(), line: o.line, col: o.col, text: o.text.clone(), group: if o.code { "Code usages".into() } else { "Usages in comments and strings".into() } })
            .collect();
        let mut tab = Self::empty_tab("Refactoring Preview".into(), Content::Usages(word, Rc::new(usages)));
        tab.searching = false;
        tab.header = header;
        tab.refactoring = Some(Refactoring { occurrences, run });
        self.place(tab, true);
        cx.notify();
    }

    /// Do Refactor: the changes not excluded; the preview closes.
    fn do_refactor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Some(refactoring) = tab.refactoring.clone() else { return };
        let kept = refactoring.occurrences.into_iter().enumerate().filter(|(i, _)| !tab.left_out(*i)).map(|(_, o)| o).collect();
        let ix = self.active;
        self.close_tab(ix, cx);
        (refactoring.run)(kept, window, cx);
    }

    fn close_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.tabs.len() {
            self.tabs.remove(ix);
            self.active = self.active.min(self.tabs.len().saturating_sub(1));
            if self.tabs.is_empty() {
                cx.emit(FindViewEvent::Hide);
            }
            cx.notify();
        }
    }

    fn rows(&self) -> Vec<Row> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let mut rows = Vec::new();
        match &tab.content {
            Content::Usages(_, usages) => {
                let mut last_group = None;
                let mut last_file = None;
                let mut last_line = None;
                // Counted in one pass: this runs on every frame, over up to thousands of usages.
                let kept: Vec<(usize, &Usage)> = usages.iter().enumerate().filter(|(i, _)| !tab.removed.contains(i)).collect();
                let mut per_group: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
                let mut per_file: std::collections::HashMap<(&str, &str), usize> = std::collections::HashMap::new();
                for (_, u) in &kept {
                    *per_group.entry(&u.group).or_default() += 1;
                    *per_file.entry((&u.group, &u.path)).or_default() += 1;
                }
                for (i, u) in kept {
                    if last_group != Some(u.group.as_str()) {
                        rows.push(Row::Group(u.group.clone(), per_group[u.group.as_str()]));
                        last_group = Some(u.group.as_str());
                        last_file = None;
                    }
                    if tab.collapsed.contains(&format!("g:{}", u.group)) {
                        continue;
                    }
                    let key = format!("{}:{}", u.group, u.path);
                    let open = !tab.collapsed.contains(&key);
                    if last_file != Some(u.path.as_str()) {
                        let count = per_file[&(u.group.as_str(), u.path.as_str())];
                        rows.push(Row::File { path: u.path.clone(), count, indent: 1, key });
                        last_file = Some(u.path.as_str());
                        last_line = None;
                    }
                    // Usages on one line share its row (IntelliJ's merged duplicate lines).
                    if open && last_line.replace(u.line) != Some(u.line) {
                        rows.push(Row::Usage(i, 2));
                    }
                }
            }
            Content::Text { request, result } => {
                let visible: Vec<(usize, &TextMatch)> = result.matches.iter().enumerate().filter(|(i, _)| !tab.removed.contains(i)).collect();
                if result.matches.is_empty() {
                    return rows;
                }
                rows.push(Row::Root(format!("Found Occurrences in {}", request.scope_label)));
                if tab.collapsed.contains("root") {
                    return rows;
                }
                let mut by_dir: BTreeMap<&str, Vec<(usize, &TextMatch)>> = BTreeMap::new();
                for (i, m) in &visible {
                    let dir = directory(&m.path, self.group_by_directory);
                    by_dir.entry(dir).or_default().push((*i, m));
                }
                for (dir, hits) in by_dir {
                    let file_indent = if self.group_by_directory {
                        rows.push(Row::Dir(dir.to_owned(), hits.len()));
                        if tab.collapsed.contains(&format!("d:{dir}")) {
                            continue;
                        }
                        2
                    } else {
                        1
                    };
                    let mut k = 0;
                    while k < hits.len() {
                        let path = hits[k].1.path.clone();
                        let count = hits[k..].iter().take_while(|(_, m)| m.path == path).count();
                        rows.push(Row::File { path: path.clone(), count, indent: file_indent, key: path.clone() });
                        if !tab.collapsed.contains(&path) {
                            for (i, _) in &hits[k..k + count] {
                                rows.push(Row::Text(*i, file_indent + 1));
                            }
                        }
                        k += count;
                    }
                }
            }
            Content::Items(items) => rows.extend((0..items.len()).filter(|i| !tab.removed.contains(i)).map(Row::Item)),
        }
        rows
    }

    fn row_target(&self, row: &Row) -> Option<Target> {
        let tab = self.tabs.get(self.active)?;
        match (row, &tab.content) {
            (Row::Usage(i, _), Content::Usages(_, u)) => u.get(*i).map(|u| Target { path: u.path.clone(), line: u.line, col: u.col, name: String::new(), label: u.group.clone(), container: None }),
            (Row::Text(i, _), Content::Text { result, .. }) => result.matches.get(*i).map(target_of),
            (Row::Item(i), Content::Items(items)) => items.get(*i).map(|it| it.target.clone()),
            (Row::File { path, .. }, _) => Some(Target { path: path.clone(), line: 0, col: 0, name: String::new(), label: String::new(), container: None }),
            _ => None,
        }
    }

    fn click(&mut self, ix: usize, open: bool, cx: &mut Context<Self>) {
        let rows = self.rows();
        let Some(row) = rows.get(ix).cloned() else { return };
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        tab.selected = Some(ix);
        // As in IntelliJ, a click selects, shown in the preview; a double
        // click folds a folder (its arrow folds on one click) or opens.
        if open {
            match self.row_target(&row) {
                Some(target) => cx.emit(OpenTarget(target)),
                None => self.fold(ix, cx),
            }
        }
        cx.notify();
    }

    /// The arrow keys, Enter and F4, as in IntelliJ's usage tree.
    fn on_key(&mut self, event: &gpui_kit::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let replacing = matches!(self.tabs.get(self.active).map(|t| &t.content), Some(Content::Text { request, .. }) if request.replacement.is_some());
        match (k.key.as_str(), k.modifiers.control && k.modifiers.alt) {
            ("down", true) => self.step(1, cx),
            ("up", true) => self.step(-1, cx),
            // The preview has the focus.
            _ if !self.focus.is_focused(window) => return,
            ("x", _) if k.modifiers.secondary() && !k.modifiers.shift && !k.modifiers.alt => self.remove_selected(cx),
            ("enter", _) if replacing && k.modifiers.alt && !k.modifiers.secondary() && !k.modifiers.shift => self.replace(true, window, cx),
            ("enter", _) if replacing && k.modifiers.alt && !k.modifiers.secondary() => self.replace_all(window, cx),
            _ if k.modifiers.modified() => return,
            ("delete", _) => self.exclude_selected(true, cx),
            ("insert", _) => self.exclude_selected(false, cx),
            ("enter" | "f4", _) => {
                if let Some(ix) = self.tabs.get(self.active).and_then(|t| t.selected) {
                    self.click(ix, true, cx);
                }
            }
            (key, _) => {
                let rows = self.rows();
                let Some(tab) = self.tabs.get_mut(self.active) else { return };
                let shape: Vec<TreeRow> = rows.iter().map(|row| TreeRow { depth: row.depth(), open: row.key().map(|key| !tab.collapsed.contains(&key)) }).collect();
                let page = (f32::from(self.scroll.0.borrow().base_handle.bounds().size.height) / row_height()) as usize;
                match tree_move(&shape, tab.selected, key, page) {
                    Some(TreeMove::Select(ix)) => {
                        tab.selected = Some(ix);
                        self.scroll.scroll_to_item(ix, gpui_kit::ScrollStrategy::Nearest);
                        cx.notify();
                    }
                    Some(TreeMove::Toggle(ix)) => self.fold(ix, cx),
                    None if matches!(key, "left" | "right") => {}
                    None => return,
                }
            }
        }
        cx.stop_propagation();
    }

    /// The rows' menu (IntelliJ's `UsageView.Popup`).
    fn menu(entity: &Entity<Self>, menu: PopupMenu) -> PopupMenu {
        let item = |label: &'static str, run: fn(&mut Self, &mut Context<Self>)| {
            let entity = entity.clone();
            PopupMenuItem::new(label).on_click(move |_, _, cx| entity.update(cx, |this, cx| run(this, cx)))
        };
        menu.item(item("Jump to Source", |this, cx| {
            if let Some(ix) = this.tabs.get(this.active).and_then(|t| t.selected) {
                this.click(ix, true, cx);
            }
        }))
        .item(item("Include", |this, cx| this.exclude_selected(false, cx)))
        .item(item("Exclude", |this, cx| this.exclude_selected(true, cx)))
        .item(item("Remove", |this, cx| this.remove_selected(cx)))
    }

    /// Folds or unfolds a row (its arrow, or a double click on a folder).
    fn fold(&mut self, ix: usize, cx: &mut Context<Self>) {
        let rows = self.rows();
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let Some(key) = rows.get(ix).and_then(Row::key) else { return };
        let selected = tab.selected.and_then(|s| rows.get(s)).cloned();
        if !tab.collapsed.remove(&key) {
            tab.collapsed.insert(key);
        }
        // The same row stays selected, else the one that hides it.
        let selected = selected.map(|row| self.rows().iter().position(|r| *r == row).unwrap_or(ix));
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.selected = selected;
        }
        cx.notify();
    }

    /// No search has run yet (or every tab is closed).
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Whether the active tab has results to step through.
    pub fn has_occurrences(&self) -> bool {
        self.rows().iter().any(Row::is_result)
    }

    /// Next / Previous Occurrence (Ctrl+Alt+Down / Up).
    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let rows = self.rows();
        let Some(tab) = self.tabs.get(self.active) else { return };
        let hits: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.is_result()).map(|(i, _)| i).collect();
        if hits.is_empty() {
            return;
        }
        let current = tab.selected.and_then(|s| hits.iter().position(|h| *h >= s));
        let next = match (current, delta > 0) {
            (None, _) => 0,
            (Some(p), true) if tab.selected == Some(hits[p]) => (p + 1).min(hits.len() - 1),
            (Some(p), true) => p,
            (Some(p), false) => p.saturating_sub(1),
        };
        self.scroll.scroll_to_item(hits[next], gpui_kit::ScrollStrategy::Nearest);
        self.click(hits[next], true, cx);
    }

    fn set_all_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        let keys: Vec<String> = self
            .rows()
            .into_iter()
            .filter(|r| !matches!(r, Row::Root(_)))
            .filter_map(|r| r.key())
            .collect();
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        if collapsed {
            tab.collapsed.extend(keys);
        } else {
            tab.collapsed.clear();
        }
        cx.notify();
    }

    /// Exclude (Delete) and Include (Insert) of the selected row's results;
    /// the next one is selected then, as in IntelliJ.
    fn exclude_selected(&mut self, exclude: bool, cx: &mut Context<Self>) {
        let rows = self.rows();
        let group_by_directory = self.group_by_directory;
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let Some(ix) = tab.selected.filter(|s| *s < rows.len()) else { return };
        let under = tab.results_under(&rows[ix], group_by_directory);
        if exclude {
            tab.excluded.extend(under);
        } else {
            under.iter().for_each(|i| {
                tab.excluded.remove(i);
            });
        }
        if let Some(next) = (ix + 1..rows.len()).find(|&i| rows[i].is_result()) {
            tab.selected = Some(next);
            self.scroll.scroll_to_item(next, gpui_kit::ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Remove (Ctrl+X): takes the selected row's results off the list.
    fn remove_selected(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows();
        let group_by_directory = self.group_by_directory;
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let Some(ix) = tab.selected.filter(|s| *s < rows.len()) else { return };
        let under = tab.results_under(&rows[ix], group_by_directory);
        tab.removed.extend(under);
        // The result after the removed ones, else the last one.
        let after = (ix + 1..rows.len()).find(|&i| rows[i].is_result() && !tab.results_under(&rows[i], group_by_directory).is_empty()).map(|i| rows[i].clone());
        let left = self.rows();
        let next = after.and_then(|row| left.iter().position(|r| *r == row)).or_else(|| left.iter().rposition(Row::is_result));
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.selected = next.or((!left.is_empty()).then_some(0));
        }
        cx.notify();
    }

    /// The results Replace changes (the selected row's), or Replace All;
    /// never the excluded ones.
    fn picked(&self, selected_only: bool) -> Vec<usize> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let Content::Text { result, .. } = &tab.content else { return Vec::new() };
        let under = match (selected_only, tab.selected.and_then(|s| self.rows().get(s).cloned())) {
            (false, _) => (0..result.matches.len()).collect(),
            (true, Some(row)) => tab.results_under(&row, self.group_by_directory),
            (true, None) => Vec::new(),
        };
        under.into_iter().filter(|i| !tab.left_out(*i)).collect()
    }

    /// Replace All, asked first when it changes several files.
    fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.picked(false);
        let Some(Content::Text { request, result }) = self.tabs.get(self.active).map(|tab| &tab.content) else { return };
        let files = picked.iter().map(|i| &result.matches[*i].path).collect::<HashSet<_>>().len();
        let Some(replacement) = request.replacement.clone().filter(|_| files > 0) else { return };
        if files < 2 {
            return self.replace(false, window, cx);
        }
        let occurrences: usize = picked.iter().map(|i| result.matches[*i].ranges.len()).sum();
        let message = format!("Replace {occurrences} occurrences of '{}' across {files} files with '{replacement}'?", request.query.text);
        let entity = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let entity = entity.clone();
            dialog.title("Replace All").w(px(480.)).child(div().text_sm().child(message.clone())).footer(crate::ui::dialogs::footer("Replace")).on_ok(move |_, window, cx| {
                entity.update(cx, |this, cx| this.replace(false, window, cx));
                true
            })
        });
    }

    /// Replace All / Replace in a Replace in Files tab.
    fn replace(&mut self, selected_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.picked(selected_only);
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Content::Text { request, result } = &tab.content else { return };
        let Some(replacement) = request.replacement.clone() else { return };
        if picked.is_empty() {
            return;
        }
        let Some(root) = self.index.read(cx).root().map(|r| r.to_path_buf()) else { return };
        let Ok(re) = crate::index::text_search::compile(&request.query) else { return };
        let mut by_file: BTreeMap<String, HashSet<u32>> = BTreeMap::new();
        for m in picked.iter().map(|i| &result.matches[*i]) {
            by_file.entry(m.path.clone()).or_default().insert(m.line);
        }
        let mut changed = Vec::new();
        let mut total = 0;
        for (rel, lines) in by_file {
            let path = root.join(&rel);
            let Some(text) = crate::index::text_search::read_text(&path) else { continue };
            let (new_text, count) = crate::index::text_search::replace_lines(&rel, &text, &request.query, &re, &replacement, |line| lines.contains(&line));
            if count > 0 && std::fs::write(&path, new_text).is_ok() {
                total += count;
                changed.push(rel);
            }
        }
        if !changed.is_empty() {
            cx.emit(FindViewEvent::FilesChanged(changed));
        }
        window.push_notification(format!("{} replaced", plural(total, "occurrence")), cx);
        let ix = self.active;
        // The preview shows the file as it was.
        (self.preview, self.previewed) = (None, None);
        // What was excluded or removed stays so.
        let left_out = |of: &HashSet<usize>| of.iter().filter_map(|i| result.matches.get(*i)).map(|m| (m.path.clone(), m.text.clone())).collect::<HashSet<_>>();
        let kept = (left_out(&tab.excluded), left_out(&tab.removed));
        self.run_text(ix, kept, cx);
    }

    /// Points the preview at the selected result (after a render, since
    /// it needs the window).
    fn update_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows();
        let target = self.tabs.get(self.active).and_then(|t| t.selected).and_then(|s| rows.get(s)).filter(|r| matches!(r, Row::Usage(..) | Row::Text(..) | Row::Item(_))).and_then(|r| self.row_target(r));
        if target == self.previewed {
            return;
        }
        self.previewed = target.clone();
        let Some(target) = target else {
            self.preview = None;
            return;
        };
        let fresh = self.preview.as_ref().is_none_or(|(path, _)| *path != target.path);
        let file = std::path::Path::new(&target.path);
        let file = if file.is_absolute() { file.to_path_buf() } else { self.index.read(cx).root().map(|r| r.join(file)).unwrap_or_default() };
        let text = crate::index::text_search::read_text(&file).unwrap_or_default();
        if fresh {
            let language = crate::ui::file_editor::language_for(&target.path);
            let value = text.clone();
            let tab = crate::ui::file_editor::preview_tab_size(&target.path, language, &text, cx);
            let state = cx.new(|cx| {
                let mut state = EditorState::new(window, cx).language(language).line_number(true).soft_wrap(false).tab_size(tab).default_value(value);
                state.set_readonly(true, cx);
                state
            });
            self.preview = Some((target.path.clone(), state));
        }
        let Some((_, state)) = &self.preview else { return };
        // Select the result's line and show it a few lines from the top,
        // without moving focus from where the user is.
        let line = target.line as usize;
        let start = text.split_inclusive('\n').take(line).map(str::len).sum::<usize>();
        let end = start + text[start.min(text.len())..].find('\n').unwrap_or(text.len().saturating_sub(start));
        let height = state.read(cx).line_height().unwrap_or(window.line_height());
        state.update(cx, |state, cx| {
            state.set_selected_range(start..end, cx);
            state.set_scroll_offset(gpui_kit::point(px(0.), -(height * line.saturating_sub(4) as f32)), cx);
        });
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let mut tabs = h_flex().gap_0p5().min_w_0().overflow_x_hidden();
        for (ix, tab) in self.tabs.iter().enumerate() {
            let active = ix == self.active;
            tabs = tabs.child(
                h_flex()
                    .id(("find-tab", ix))
                    .h(px(24.))
                    .pl_2()
                    .pr_0p5()
                    .gap_1()
                    .rounded(px(4.))
                    .text_sm()
                    .cursor_pointer()
                    .when(active, |el| el.bg(palette.selection))
                    .when(!active, |el| el.hover(|el| el.bg(palette.hover)))
                    .child(div().whitespace_nowrap().child(tab.title.clone()))
                    .child(
                        Button::new(("find-tab-close", ix))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(icons::CLOSE))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_tab(ix, cx)
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active = ix;
                        cx.notify();
                    })),
            );
        }
        h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_2()
            .gap_2()
            .flex_shrink_0()
            .border_b_1()
            .border_color(palette.border)
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Find:"))
            .child(tabs)
            .child(div().flex_1())
            .child(tool_button("find-hide", icons::HIDE, "Hide").on_click(cx.listener(|_, _, _, cx| cx.emit(FindViewEvent::Hide))))
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let tab = self.tabs.get(self.active);
        let text = tab.is_some_and(|t| matches!(t.content, Content::Text { .. }));
        let replace = tab.is_some_and(|t| matches!(&t.content, Content::Text { request, .. } if request.replacement.is_some()));
        let refactoring = tab.is_some_and(|t| t.refactoring.is_some());
        let usages = tab.is_some_and(|t| matches!(t.content, Content::Usages(..)));
        h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_1()
            .gap_0p5()
            .flex_shrink_0()
            .child(
                tool_button("find-rerun", icons::REFRESH, "Rerun")
                    .disabled(!text)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let ix = this.active;
                        this.run_text(ix, Default::default(), cx)
                    })),
            )
            .child(div().w(px(1.)).h(px(16.)).mx_1().bg(palette.border))
            .child(tool_button("find-prev", icons::UP, "Previous Occurrence (Ctrl+Alt+Up)").on_click(cx.listener(|this, _, _, cx| this.step(-1, cx))))
            .child(tool_button("find-next", icons::DOWN, "Next Occurrence (Ctrl+Alt+Down)").on_click(cx.listener(|this, _, _, cx| this.step(1, cx))))
            .child(tool_button("find-expand", icons::EXPAND_ALL, "Expand All").on_click(cx.listener(|this, _, _, cx| this.set_all_collapsed(false, cx))))
            .child(tool_button("find-collapse", icons::COLLAPSE_ALL, "Collapse All").on_click(cx.listener(|this, _, _, cx| this.set_all_collapsed(true, cx))))
            .child(
                tool_button("find-group-dir", icons::SHOW_AS_TREE, "Group by Directory")
                    .selected(self.group_by_directory)
                    .disabled(!text)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.group_by_directory = !this.group_by_directory;
                        cx.notify();
                    })),
            )
            .child(
                tool_button("find-preview", icons::SHOW, "Preview Source")
                    .selected(self.show_preview)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_preview = !this.show_preview;
                        cx.notify();
                    })),
            )
            .child(tool_button("find-exclude", icons::FILE_IGNORED, "Exclude (Delete)").disabled(!text && !usages).on_click(cx.listener(|this, _, _, cx| this.exclude_selected(true, cx))))
            .child(div().flex_1())
            .when(replace, |el| {
                let picked = self.picked(true).len();
                let label = if picked < 2 { "Replace".to_owned() } else { format!("Replace {picked} Occurrences") };
                el.child(
                    Button::new("find-replace-selected")
                        .small()
                        .outline()
                        .label(label)
                        .tooltip("Alt+Enter")
                        .disabled(picked == 0)
                        .on_click(cx.listener(|this, _, window, cx| this.replace(true, window, cx))),
                )
                .child(Button::new("find-replace-all").small().primary().label("Replace All").tooltip("Alt+Shift+Enter").on_click(cx.listener(|this, _, window, cx| this.replace_all(window, cx))))
            })
            .when(refactoring, |el| {
                el.child(Button::new("find-refactor-cancel").small().outline().label("Cancel").on_click(cx.listener(|this, _, _, cx| {
                    let ix = this.active;
                    this.close_tab(ix, cx)
                })))
                .child(Button::new("find-do-refactor").small().primary().label("Do Refactor").on_click(cx.listener(|this, _, window, cx| this.do_refactor(window, cx))))
            })
    }
}

impl Render for FindView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        if self.show_preview {
            self.update_preview(window, cx);
        }
        if self.tabs.is_empty() {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(palette.text_secondary)
                .child("Use Find in Files (Ctrl+Shift+F) or Find Usages (Alt+F7) to search")
                .into_any_element();
        }
        let rows = Rc::new(self.rows());
        let tab = &self.tabs[self.active];
        let selected = tab.selected;
        let collapsed = tab.collapsed.clone();
        let marks = tab.marks.clone();
        let (word, usages): (String, Rc<Vec<Usage>>) = match &tab.content {
            Content::Usages(w, u) => (w.clone(), u.clone()),
            _ => (String::new(), Rc::default()),
        };
        let focused = self.focus.is_focused(window);
        // Same-named files show their folder.
        let mut names: std::collections::HashMap<&str, HashSet<&str>> = std::collections::HashMap::new();
        for row in rows.iter() {
            if let Row::File { path, .. } = row {
                names.entry(path.rsplit(['/', '\\']).next().unwrap_or(path)).or_default().insert(path);
            }
        }
        let ambiguous: Rc<HashSet<String>> = Rc::new(names.into_iter().filter(|(_, p)| p.len() > 1).map(|(n, _)| n.to_owned()).collect());
        let found: Rc<SearchResult> = match &tab.content {
            Content::Text { result, .. } => result.clone(),
            _ => Rc::default(),
        };
        let items: Rc<Vec<FoundItem>> = match &tab.content {
            Content::Items(i) => i.clone(),
            _ => Rc::default(),
        };
        let total = found.matches.len();
        let list_rows = rows.clone();
        let entity = cx.entity();
        let list = uniform_list(
            "find-view",
            rows.len(),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                let palette = cx.palette().clone();
                let chevron = |open: bool| common::icon(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }).text_color(palette.text_secondary);
                // A folder's or file's arrow folds it on one click.
                let fold = |ix: usize, open: bool, cx: &mut Context<Self>| {
                    div()
                        .id(("find-fold", ix))
                        .child(chevron(open))
                        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.fold(ix, cx);
                        }))
                };
                range
                    .map(|ix| {
                        let base = h_flex()
                            .id(ix)
                            .h(px(row_height()))
                            .gap_1()
                            .text_sm()
                            .cursor_pointer()
                            .when(selected == Some(ix), |el| el.bg(if focused { palette.selection } else { palette.selection_inactive }))
                            .when(selected != Some(ix), |el| el.hover(|el| el.bg(palette.hover)))
                            .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, _, cx| this.click(ix, event.click_count() > 1, cx)));
                        let pad = |n: usize| px(8. + 16. * n as f32);
                        let struck = this.tabs.get(this.active).is_some_and(|tab| tab.is_excluded(&list_rows[ix], this.group_by_directory));
                        let base = base.when(struck, |el| el.line_through()).on_mouse_down(gpui_kit::MouseButton::Right, cx.listener(move |this, _, _, cx| this.click(ix, false, cx)));
                        match &list_rows[ix] {
                            Row::Root(label) => base
                                .pl(pad(0))
                                .child(fold(ix, !collapsed.contains("root"), cx))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(label.clone()))
                                .child(div().text_color(palette.text_secondary).child(plural(total, "result"))),
                            Row::Group(name, count) => base
                                .pl(pad(0))
                                .child(fold(ix, !collapsed.contains(&format!("g:{name}")), cx))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(name.clone()))
                                .child(div().text_color(palette.text_secondary).child(plural(*count, "usage"))),
                            Row::Dir(dir, count) => base
                                .pl(pad(1))
                                .child(fold(ix, !collapsed.contains(&format!("d:{dir}")), cx))
                                .child(common::icon(icons::FOLDER).text_color(palette.text_secondary))
                                .child(if dir.is_empty() { "<root>".to_owned() } else { dir.clone() })
                                .child(div().text_color(palette.text_secondary).child(plural(*count, "result"))),
                            Row::File { path, count, indent, key } => {
                                let (dir, name) = path.rsplit_once(['/', '\\']).unwrap_or(("", path));
                                base.pl(pad(*indent))
                                    .child(fold(ix, !collapsed.contains(key), cx))
                                    .child(common::icon(common::file_icon(path)).text_color(palette.text_secondary))
                                    .child(name.to_owned())
                                    .when(ambiguous.contains(name) && !dir.is_empty(), |el| el.child(div().text_color(palette.text_secondary).child(dir.to_owned())))
                                    .child(div().text_color(palette.text_secondary).child(plural(*count, if usages.is_empty() { "result" } else { "usage" })))
                            }
                            Row::Usage(i, indent) => {
                                let u = &usages[*i];
                                base.pl(pad(*indent))
                                    .gap_2()
                                    .child(div().w(px(36.)).text_right().text_color(palette.text_secondary).child((u.line + 1).to_string()))
                                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(highlighted(&u.text, &usage_ranges(&usages, &marks, *i, &word), &palette)))
                            }
                            Row::Text(i, indent) => {
                                let m = &found.matches[*i];
                                base.pl(pad(*indent))
                                    .gap_2()
                                    .child(div().w(px(36.)).text_right().text_color(palette.text_secondary).child((m.line + 1).to_string()))
                                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(highlighted(&m.text, &m.ranges, &palette)))
                            }
                            Row::Item(i) => {
                                let it = &items[*i];
                                base.pl(pad(0))
                                    .gap_2()
                                    .child(common::icon(it.icon.clone()).text_color(palette.text_secondary))
                                    .child(it.title.clone())
                                    .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().text_xs().text_color(palette.text_secondary).child(it.detail.clone()))
                            }
                        }
                        .context_menu({
                            let entity = entity.clone();
                            move |menu, _, _| Self::menu(&entity, menu)
                        })
                        .into_any_element()
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        v_flex()
            .size_full()
            .key_context("FindView")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(self.render_tabs(cx))
            .child(self.render_toolbar(cx))
            .child(
                h_flex()
                    .h(px(24.))
                    .px_2()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(palette.text_secondary)
                    .child(tab.header.clone()),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().flex_1().min_w_0().h_full().child(list))
                    .when_some(self.preview.as_ref().filter(|_| self.show_preview), |el, (_, state)| {
                        el.child(div().w(relative(0.45)).h_full().flex_shrink_0().border_l_1().border_color(palette.border).child(Editor::new(state).bordered(false).h_full().text_size(gpui_kit::px(crate::ui::diff_panes::font_size()))))
                    }),
            )
            .into_any_element()
    }
}

impl Row {
    fn depth(&self) -> usize {
        match self {
            Row::Root(_) | Row::Group(..) | Row::Item(_) => 0,
            Row::Dir(..) => 1,
            Row::File { indent, .. } | Row::Usage(_, indent) | Row::Text(_, indent) => *indent,
        }
    }

    fn is_result(&self) -> bool {
        matches!(self, Row::Usage(..) | Row::Text(..) | Row::Item(_))
    }

    /// What it is folded by, if it has rows below it.
    fn key(&self) -> Option<String> {
        match self {
            Row::Root(_) => Some("root".to_owned()),
            Row::Group(name, _) => Some(format!("g:{name}")),
            Row::Dir(dir, _) => Some(format!("d:{dir}")),
            Row::File { key, .. } => Some(key.clone()),
            Row::Usage(..) | Row::Text(..) | Row::Item(_) => None,
        }
    }
}

impl FindTab {
    /// Excluded or removed: not replaced, not refactored.
    fn left_out(&self, i: usize) -> bool {
        self.excluded.contains(&i) || self.removed.contains(&i)
    }

    /// The results `row` stands for or has below it.
    fn results_under(&self, row: &Row, group_by_directory: bool) -> Vec<usize> {
        let all: Vec<usize> = match (&self.content, row) {
            (_, Row::Item(i) | Row::Text(i, _)) => vec![*i],
            // The usages of one line share a row.
            (Content::Usages(_, usages), Row::Usage(at, _)) => {
                let u = &usages[*at];
                (*at..usages.len()).take_while(|&i| usages[i].line == u.line && usages[i].path == u.path && usages[i].group == u.group).collect()
            }
            (Content::Usages(_, usages), Row::Group(name, _)) => (0..usages.len()).filter(|&i| &usages[i].group == name).collect(),
            (Content::Usages(_, usages), Row::File { path, key, .. }) => {
                let group = key.strip_suffix(path.as_str()).and_then(|k| k.strip_suffix(':'));
                (0..usages.len()).filter(|&i| &usages[i].path == path && group == Some(usages[i].group.as_str())).collect()
            }
            (Content::Text { result, .. }, Row::Root(_)) => (0..result.matches.len()).collect(),
            (Content::Text { result, .. }, Row::File { path, .. }) => (0..result.matches.len()).filter(|&i| &result.matches[i].path == path).collect(),
            (Content::Text { result, .. }, Row::Dir(dir, _)) => {
                (0..result.matches.len()).filter(|&i| directory(&result.matches[i].path, group_by_directory) == dir).collect()
            }
            _ => Vec::new(),
        };
        all.into_iter().filter(|i| !self.removed.contains(i)).collect()
    }

    /// Struck through: everything it stands for is excluded.
    fn is_excluded(&self, row: &Row, group_by_directory: bool) -> bool {
        if self.excluded.is_empty() {
            return false;
        }
        let under = self.results_under(row, group_by_directory);
        !under.is_empty() && under.iter().all(|i| self.excluded.contains(i))
    }
}

/// The folder a result is grouped under.
fn directory(path: &str, group_by_directory: bool) -> &str {
    if group_by_directory { path.rsplit_once(['/', '\\']).map_or("", |(dir, _)| dir) } else { "" }
}

/// "1 usage", "3 usages".
fn plural(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}

/// What a usage row highlights: the usages on its line, from the one at
/// `i`; every whole-word `word` when where one of them is isn't known.
fn usage_ranges(usages: &[Usage], marks: &[Option<Range<usize>>], i: usize, word: &str) -> Vec<Range<usize>> {
    let u = &usages[i];
    let same = (i..usages.len()).take_while(|&j| usages[j].path == u.path && usages[j].line == u.line && usages[j].group == u.group);
    let mut ranges: Option<Vec<Range<usize>>> = same.map(|j| marks.get(j).cloned().flatten()).collect();
    match ranges.as_mut() {
        Some(ranges) if !ranges.is_empty() => {
            ranges.sort_by_key(|r| r.start);
            ranges.dedup();
            std::mem::take(ranges)
        }
        _ => word_ranges(&u.text, word),
    }
}

/// Whole-word occurrences of `word` in a result line.
fn word_ranges(text: &str, word: &str) -> Vec<Range<usize>> {
    if word.is_empty() {
        return Vec::new();
    }
    let is_word = crate::index::nav::is_word_char;
    text.match_indices(word)
        .filter(|(i, _)| !text[..*i].chars().next_back().is_some_and(is_word) && !text[i + word.len()..].chars().next().is_some_and(is_word))
        .map(|(i, _)| i..i + word.len())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_stands_for_the_results_of_its_own_group() {
        let usage = |group: &str, path: &str, line| Usage { path: path.into(), line, col: 0, text: String::new(), group: group.into() };
        let usages = vec![usage("Call", "a/A.kt", 1), usage("Call", "a/A.kt", 1), usage("Call", "a/A.kt", 2), usage("Import", "a/A.kt", 1), usage("Import", "a/B.kt", 5)];
        let mut tab = FindView::empty_tab(String::new(), Content::Usages("x".into(), Rc::new(usages)));
        let file = |group: &str| Row::File { path: "a/A.kt".into(), count: 0, indent: 1, key: format!("{group}:a/A.kt") };
        assert_eq!(tab.results_under(&Row::Usage(0, 2), true), [0, 1], "one line's usages share a row");
        assert_eq!(tab.results_under(&file("Call"), true), [0, 1, 2]);
        assert_eq!(tab.results_under(&file("Import"), true), [3]);
        assert_eq!(tab.results_under(&Row::Group("Import".into(), 2), true), [3, 4]);

        tab.excluded.extend([0, 1]);
        assert!(tab.is_excluded(&Row::Usage(0, 2), true) && !tab.is_excluded(&file("Call"), true) && !tab.is_excluded(&file("Import"), true));
        // Once all of them are, so is what groups them; removed ones don't count.
        tab.removed.insert(2);
        assert!(tab.is_excluded(&file("Call"), true));
        assert!((0..5).map(|i| tab.left_out(i)).eq([true, true, true, false, false]));
    }
}
