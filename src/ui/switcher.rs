//! Recent Files (Ctrl+E) as IntelliJ's Switcher: the tool windows on the
//! left, the files used lately on the right (the current one first, the
//! one before it selected), "Show edited only" in the header, the selected
//! file's folder below. Typing filters both lists without a field, as
//! IntelliJ's speed search.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::{Icon, Sizable as _, WindowExt as _, checkbox::Checkbox, h_flex, scroll::ScrollableElement as _, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common;
use crate::ui::tool_windows::ToolWindow;

/// A file row.
#[derive(Clone)]
pub struct SwitcherFile {
    pub path: String,
    pub name: String,
    /// Shown dimmed after the name when another row has the same name.
    pub path_text: String,
    /// The folder it is in, for the line under the lists.
    pub location: String,
    /// Its VCS status color.
    pub color: Option<Hsla>,
}

/// A tool window row.
pub struct SwitcherTool {
    pub tool: ToolWindow,
    pub title: SharedString,
    pub icon: Icon,
    /// Its Alt+digit, if it has one (orders the list).
    pub digit: Option<char>,
    /// Its activation shortcut, shown at the row's end ("" for none).
    pub shortcut: String,
}

/// Shortcut texts the popup shows.
pub struct Shortcuts {
    /// Recent Locations, at the end of its row.
    pub recent_locations: String,
    /// Recent Files, beside "Show edited only" (pressing it again toggles).
    pub recent_files: String,
}

/// What the popup does with a pick or a Delete.
pub struct Actions {
    pub open_file: Rc<dyn Fn(String, &mut Window, &mut App)>,
    pub close_file: Rc<dyn Fn(String, &mut Window, &mut App)>,
    pub activate_tool: Rc<dyn Fn(ToolWindow, &mut Window, &mut App)>,
    pub hide_tool: Rc<dyn Fn(ToolWindow, &mut Window, &mut App)>,
    /// Opens Recent Locations, edited ones only when the flag is set.
    pub recent_locations: Rc<dyn Fn(bool, &mut Window, &mut App)>,
}

pub struct Switcher {
    recent: Vec<SwitcherFile>,
    edited: Vec<SwitcherFile>,
    tools: Vec<SwitcherTool>,
    current: Option<String>,
    edited_only: bool,
    /// The speed search text; empty when it is off.
    query: String,
    shown_files: Vec<usize>,
    shown_tools: Vec<usize>,
    /// Whether the Recent Locations row ends the tool window list.
    shown_locations: bool,
    shortcuts: Shortcuts,
    /// Whether the selection is in the tool window list.
    in_tools: bool,
    selected: usize,
    files_scroll: ScrollHandle,
    tools_scroll: ScrollHandle,
    focus: FocusHandle,
    actions: Actions,
}

impl Switcher {
    pub fn open(recent: Vec<SwitcherFile>, edited: Vec<SwitcherFile>, tools: Vec<SwitcherTool>, current: Option<String>, shortcuts: Shortcuts, actions: Actions, window: &mut Window, cx: &mut App) {
        let tools = sort_tools(tools);
        let view = cx.new(|cx| {
            let mut this = Self {
                recent,
                edited,
                tools,
                current,
                edited_only: false,
                query: String::new(),
                shown_files: Vec::new(),
                shown_tools: Vec::new(),
                shown_locations: false,
                shortcuts,
                in_tools: false,
                selected: 0,
                files_scroll: ScrollHandle::new(),
                tools_scroll: ScrollHandle::new(),
                focus: cx.focus_handle(),
                actions,
            };
            this.refilter();
            this.select_initial();
            this
        });
        let (confirm, shown) = (view.clone(), view.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let confirm = confirm.clone();
            dialog.close_button(false).p_0().w(px(680.)).child(shown.clone()).on_ok(move |_, window, cx| {
                confirm.update(cx, |this, cx| this.pick(window, cx));
                false
            })
        });
        let focus = view.read(cx).focus.clone();
        window.defer(cx, move |window, cx| window.focus(&focus, cx));
    }

    fn files(&self) -> &[SwitcherFile] {
        if self.edited_only { &self.edited } else { &self.recent }
    }

    fn refilter(&mut self) {
        let query = self.query.clone();
        self.shown_files = (0..self.files().len()).filter(|&i| query.is_empty() || speed_match(&query, &self.files()[i].name).is_some()).collect();
        self.shown_tools = (0..self.tools.len()).filter(|&i| query.is_empty() || speed_match(&query, &self.tools[i].title).is_some()).collect();
        // IntelliJ adds the row after the tool windows (when there are any),
        // and the speed search filters it with them.
        self.shown_locations = !self.tools.is_empty() && (query.is_empty() || speed_match(&query, self.locations_title()).is_some());
    }

    /// The Recent Locations row's text, IntelliJ's `SwitcherRecentLocations`.
    fn locations_title(&self) -> &'static str {
        if self.edited_only { "Recently Edited Locations" } else { "Recent Locations" }
    }

    fn tool_rows(&self) -> usize {
        self.shown_tools.len() + usize::from(self.shown_locations)
    }

    /// The file before the current one, as IntelliJ: Ctrl+E Enter switches back.
    fn select_initial(&mut self) {
        self.in_tools = self.shown_files.is_empty() && self.tool_rows() > 0;
        let first_is_current = self.shown_files.first().is_some_and(|&i| Some(&self.files()[i].path) == self.current.as_ref());
        self.selected = usize::from(!self.in_tools && first_is_current && self.shown_files.len() > 1);
    }

    fn rows(&self) -> usize {
        if self.in_tools { self.tool_rows() } else { self.shown_files.len() }
    }

    fn scroll_to_selected(&self) {
        let scroll = if self.in_tools { &self.tools_scroll } else { &self.files_scroll };
        scroll.scroll_to_item(self.selected);
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.rows() as isize;
        if n == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(n) as usize;
        self.scroll_to_selected();
        cx.notify();
    }

    /// Left / Right: to the other list, at the same row where it can.
    fn switch_list(&mut self, to_tools: bool, cx: &mut Context<Self>) {
        let n = if to_tools { self.tool_rows() } else { self.shown_files.len() };
        if self.in_tools == to_tools || n == 0 {
            return;
        }
        self.in_tools = to_tools;
        self.selected = self.selected.min(n - 1);
        self.scroll_to_selected();
        cx.notify();
    }

    /// Ctrl+E again, or the checkbox.
    fn toggle_edited(&mut self, cx: &mut Context<Self>) {
        self.edited_only = !self.edited_only;
        self.refilter();
        self.select_initial();
        cx.notify();
    }

    /// Speed search: the selection goes to the first match, files first.
    fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.query = query;
        self.refilter();
        if self.query.is_empty() {
            self.select_initial();
        } else {
            self.in_tools = self.shown_files.is_empty() && self.tool_rows() > 0;
            self.selected = 0;
        }
        self.scroll_to_selected();
        cx.notify();
    }

    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_tools {
            if self.shown_locations && self.selected == self.shown_tools.len() {
                window.close_dialog(cx);
                (self.actions.recent_locations)(self.edited_only, window, cx);
                return;
            }
            let Some(tool) = self.shown_tools.get(self.selected).map(|&i| self.tools[i].tool) else { return };
            window.close_dialog(cx);
            (self.actions.activate_tool)(tool, window, cx);
        } else {
            let Some(path) = self.shown_files.get(self.selected).map(|&i| self.files()[i].path.clone()) else { return };
            window.close_dialog(cx);
            (self.actions.open_file)(path, window, cx);
        }
    }

    /// Delete / Backspace: shortens the speed search, else closes the
    /// selected file's tab (and drops it from the list) or hides the
    /// selected tool window.
    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() {
            let mut query = self.query.clone();
            query.pop();
            self.set_query(query, cx);
            return;
        }
        if self.in_tools {
            if let Some(tool) = self.shown_tools.get(self.selected).map(|&i| self.tools[i].tool) {
                (self.actions.hide_tool)(tool, window, cx);
            }
            return;
        }
        let Some(&i) = self.shown_files.get(self.selected) else { return };
        let path = self.files()[i].path.clone();
        self.recent.retain(|f| f.path != path);
        self.edited.retain(|f| f.path != path);
        (self.actions.close_file)(path, window, cx);
        self.refilter();
        if self.shown_files.is_empty() {
            self.in_tools = self.tool_rows() > 0;
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.shown_files.len() - 1);
        }
        cx.notify();
    }

    fn status_text(&self) -> String {
        if self.in_tools {
            if self.shown_locations && self.selected == self.shown_tools.len() {
                return if self.edited_only { "Open recently edited locations" } else { "Open recent locations" }.to_owned();
            }
            return self.shown_tools.get(self.selected).map(|&i| format!("Activate tool window: {}", self.tools[i].title)).unwrap_or_default();
        }
        self.shown_files.get(self.selected).map(|&i| self.files()[i].location.clone()).unwrap_or_default()
    }

    fn row(&self, id: (&'static str, usize), selected: bool, cx: &Context<Self>) -> gpui_kit::Stateful<gpui_kit::Div> {
        let palette = cx.palette();
        h_flex()
            .id(id)
            .flex_none()
            .h(px(24.))
            .mx(px(6.))
            .px(px(6.))
            .gap(px(6.))
            .rounded(px(4.))
            .cursor_pointer()
            .text_sm()
            .whitespace_nowrap()
            .when(selected, |el| el.bg(palette.selection))
            .when(!selected, |el| el.hover(|el| el.bg(palette.hover)))
    }

    /// A shortcut at a row's end: dimmed, plain on the selected row
    /// (IntelliJ's SHORTCUT_ATTRIBUTES).
    fn shortcut(&self, text: &str, selected: bool, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette();
        div().flex_none().pl_2().text_color(if selected { palette.text } else { palette.text_secondary }).child(text.to_owned()).into_any_element()
    }

    fn label(&self, text: &str, color: Option<Hsla>, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette();
        let ranges = if self.query.is_empty() { Vec::new() } else { speed_match(&self.query, text).unwrap_or_default() };
        div()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .when_some(color, |el, c| el.text_color(c))
            .child(crate::ui::find_popup::highlighted(text, &ranges, palette))
            .into_any_element()
    }
}

impl Render for Switcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        // IntelliJ shows every row of both lists (`visibleRowCount =
        // itemsCount`); they scroll only when the window is too short.
        let list_max = (window.viewport_size().height - px(160.)).max(px(200.));
        let files: Vec<_> = self
            .shown_files
            .iter()
            .enumerate()
            .map(|(row, &i)| {
                let f = &self.files()[i];
                self.row(("switcher-file", row), !self.in_tools && row == self.selected, cx)
                    .child(common::icon(common::file_icon(&f.path)).flex_none())
                    .child(self.label(&f.name, f.color, cx))
                    .when(!f.path_text.is_empty(), |el| el.child(div().min_w_0().overflow_hidden().text_ellipsis().text_color(palette.text_secondary).child(f.path_text.clone())))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.in_tools = false;
                        this.selected = row;
                        this.pick(window, cx);
                    }))
            })
            .collect();
        let tools: Vec<_> = self
            .shown_tools
            .iter()
            .enumerate()
            .map(|(row, &i)| {
                let t = &self.tools[i];
                let selected = self.in_tools && row == self.selected;
                self.row(("switcher-tool", row), selected, cx)
                    .child(common::icon(t.icon.clone()).flex_none())
                    .child(self.label(&t.title, None, cx))
                    .child(div().flex_1())
                    .when(!t.shortcut.is_empty(), |el| el.child(self.shortcut(&t.shortcut, selected, cx)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.in_tools = true;
                        this.selected = row;
                        this.pick(window, cx);
                    }))
            })
            .collect();
        let locations = self.shown_locations.then(|| {
            let row = self.shown_tools.len();
            let selected = self.in_tools && row == self.selected;
            // IntelliJ draws a line above it, except while it is selected.
            div().when(!self.shown_tools.is_empty(), |el| el.mt_1().pt_1().when(!selected, |el| el.border_t_1().border_color(palette.border))).child(
                self.row(("switcher-locations", 0), selected, cx)
                    .child(self.label(self.locations_title(), None, cx))
                    .child(div().flex_1())
                    .when(!self.edited_only && !self.shortcuts.recent_locations.is_empty(), |el| el.child(self.shortcut(&self.shortcuts.recent_locations, selected, cx)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.in_tools = true;
                        this.selected = row;
                        this.pick(window, cx);
                    })),
            )
        });
        let empty = |text: &'static str| div().px(px(12.)).py_1().text_sm().text_color(palette.text_secondary).child(text);
        let no_files = if !self.query.is_empty() { "Nothing found" } else if self.edited_only { "No recently edited files" } else { "No recent files" };
        v_flex()
            .key_context("Switcher")
            .track_focus(&self.focus)
            // Escape ends the speed search before it closes the popup.
            .capture_action(cx.listener(|this, _: &gpui_kit::component::dialog::Cancel, _, cx| {
                if !this.query.is_empty() {
                    this.set_query(String::new(), cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                let k = &event.keystroke;
                let m = &k.modifiers;
                match k.key.as_str() {
                    "down" => this.step(1, cx),
                    "up" => this.step(-1, cx),
                    "pagedown" => this.step(10.min(this.rows().saturating_sub(1 + this.selected)) as isize, cx),
                    "pageup" => this.step(-(10.min(this.selected) as isize), cx),
                    "home" => this.step(-(this.selected as isize), cx),
                    "end" => this.step(this.rows().saturating_sub(1 + this.selected) as isize, cx),
                    "left" => this.switch_list(true, cx),
                    "right" => this.switch_list(false, cx),
                    "delete" | "backspace" => this.delete(window, cx),
                    "e" if m.secondary() && !m.shift && !m.alt => this.toggle_edited(cx),
                    _ => {
                        let typed = k.key_char.as_deref().filter(|c| !m.control && !m.alt && !m.platform && c.chars().all(|c| !c.is_control()));
                        match typed {
                            Some(c) if !(this.query.is_empty() && c == " ") => {
                                let query = format!("{}{c}", this.query);
                                this.set_query(query, cx);
                            }
                            _ => return,
                        }
                    }
                }
                cx.stop_propagation();
            }))
            .child(
                h_flex()
                    .h(px(36.))
                    .px(px(12.))
                    .gap_3()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(div().text_sm().font_weight(gpui_kit::FontWeight::BOLD).child("Recent Files"))
                    .when(!self.query.is_empty(), |el| {
                        el.child(
                            h_flex()
                                .h(px(22.))
                                .px(px(6.))
                                .gap_1()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(palette.accent)
                                .text_sm()
                                .child(common::icon(icons::SEARCH).text_color(palette.text_secondary))
                                .child(self.query.clone()),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        Checkbox::new("switcher-edited-only")
                            .small()
                            .label("Show edited only")
                            .checked(self.edited_only)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_edited(cx))),
                    )
                    .when(!self.shortcuts.recent_files.is_empty(), |el| el.child(div().text_sm().text_color(palette.text_secondary).child(self.shortcuts.recent_files.clone()))),
            )
            .child(
                h_flex()
                    .items_start()
                    .max_h(list_max)
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .min_w(px(210.))
                            .h_full()
                            .border_r_1()
                            .border_color(palette.border)
                            .child(v_flex().id("switcher-tools").py_1().max_h(list_max).overflow_y_scroll().track_scroll(&self.tools_scroll).when(tools.is_empty() && locations.is_none(), |el| el.child(empty("No tool windows"))).children(tools).children(locations))
                            .vertical_scrollbar(&self.tools_scroll),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(v_flex().id("switcher-files").py_1().max_h(list_max).overflow_y_scroll().track_scroll(&self.files_scroll).when(files.is_empty(), |el| el.child(empty(no_files))).children(files))
                            .vertical_scrollbar(&self.files_scroll),
                    ),
            )
            .child(
                // IntelliJ trims the path's start ("…/main/java"), only when
                // it does not fit (SwingTextTrimmer.THREE_DOTS_AT_LEFT).
                div()
                    .h(px(26.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(palette.border)
                    .text_xs()
                    .text_color(palette.text_secondary)
                    .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis_start().child(self.status_text())),
            )
    }
}

/// IntelliJ's speed search: the query's characters in order, each one right
/// after the previous match or at a word start; a plain substring too.
/// Returns the matched byte ranges, for highlighting.
pub fn speed_match(query: &str, text: &str) -> Option<Vec<Range<usize>>> {
    let query: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    if query.is_empty() {
        return Some(Vec::new());
    }
    let lower = text.to_lowercase();
    let q: String = query.iter().collect();
    if lower.len() == text.len()
        && let Some(at) = lower.find(&q)
    {
        return Some(vec![at..at + q.len()]);
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let word_start = |k: usize| {
        let c = chars[k].1;
        k == 0 || {
            let p = chars[k - 1].1;
            (c.is_uppercase() && !p.is_uppercase()) || (c.is_alphanumeric() && !p.is_alphanumeric()) || (c.is_ascii_digit() && !p.is_ascii_digit())
        }
    };
    // Each query character at a word start or right after the previous
    // one; backtracks, as "mact" takes MainActivity's "M" and "Act".
    fn find(chars: &[(usize, char)], query: &[char], qi: usize, from: usize, prev: Option<usize>, word_start: &dyn Fn(usize) -> bool, out: &mut Vec<usize>) -> bool {
        if qi == query.len() {
            return true;
        }
        for k in from..chars.len() {
            if chars[k].1.to_lowercase().eq(std::iter::once(query[qi])) && (prev.is_some_and(|p| p + 1 == k) || word_start(k)) {
                out.push(k);
                if find(chars, query, qi + 1, k + 1, Some(k), word_start, out) {
                    return true;
                }
                out.pop();
            }
        }
        false
    }
    let mut hits = Vec::new();
    if !find(&chars, &query, 0, 0, None, &word_start, &mut hits) {
        return None;
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for k in hits {
        let (at, c) = chars[k];
        let end = at + c.len_utf8();
        match ranges.last_mut() {
            Some(r) if r.end == at => r.end = end,
            _ => ranges.push(at..end),
        }
    }
    Some(ranges)
}

/// The tool windows in IntelliJ's order: by their mnemonic (the Alt+digit,
/// else the first free capital of the title, else the first free digit or
/// letter), then by title.
pub fn sort_tools(tools: Vec<SwitcherTool>) -> Vec<SwitcherTool> {
    let mnemonics = mnemonics(&tools.iter().map(|t| (t.title.as_ref(), t.digit)).collect::<Vec<_>>());
    let mut keyed: Vec<(Option<String>, SwitcherTool)> = mnemonics.into_iter().zip(tools).collect();
    keyed.sort_by(|(a, x), (b, y)| match (a, b) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
    .then_with(|| x.title.to_lowercase().cmp(&y.title.to_lowercase())));
    keyed.into_iter().map(|(_, t)| t).collect()
}

/// Each window's mnemonic, as IntelliJ's `updateMnemonics`; "E" is taken
/// by Ctrl+E itself.
fn mnemonics(windows: &[(&str, Option<char>)]) -> Vec<Option<String>> {
    let mut taken: HashMap<String, usize> = HashMap::new();
    taken.insert("E".into(), usize::MAX);
    let mut out: Vec<Option<String>> = vec![None; windows.len()];
    let add = |taken: &mut HashMap<String, usize>, out: &mut Vec<Option<String>>, ix: usize, key: String| -> bool {
        match taken.get(&key) {
            Some(&owner) if owner == ix => true,
            Some(_) => false,
            None => {
                taken.insert(key.clone(), ix);
                out[ix] = Some(key);
                true
            }
        }
    };
    let mut rest = Vec::new();
    for (ix, (_, digit)) in windows.iter().enumerate() {
        if !digit.is_some_and(|d| add(&mut taken, &mut out, ix, d.to_string())) {
            rest.push(ix);
        }
    }
    let mut next = 0;
    for ix in rest {
        if windows[ix].0.chars().filter(|c| c.is_uppercase()).any(|c| add(&mut taken, &mut out, ix, c.to_string())) {
            continue;
        }
        while next < 36 {
            let key = char::from_digit(next, 36).map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default();
            next += 1;
            if add(&mut taken, &mut out, ix, key) {
                break;
            }
        }
    }
    out
}

/// For files sharing a name, the end of their folder that tells them apart
/// ("main", "debug"); empty for a name of its own.
pub fn unique_dirs(paths: &[String]) -> Vec<String> {
    let split = |p: &str| -> (String, Vec<String>) {
        let mut parts: Vec<String> = p.split(['/', '\\']).filter(|s| !s.is_empty()).map(str::to_owned).collect();
        let name = parts.pop().unwrap_or_default();
        (name, parts)
    };
    let all: Vec<(String, Vec<String>)> = paths.iter().map(|p| split(p)).collect();
    all.iter()
        .enumerate()
        .map(|(i, (name, dirs))| {
            let others: Vec<&Vec<String>> = all.iter().enumerate().filter(|(j, (n, _))| *j != i && n == name).map(|(_, (_, d))| d).collect();
            if others.is_empty() {
                return String::new();
            }
            for take in 1..=dirs.len() {
                let tail = &dirs[dirs.len() - take..];
                if others.iter().all(|o| o.len() < take || o[o.len() - take..] != *tail) {
                    return tail.join("/");
                }
            }
            dirs.join("/")
        })
        .collect()
}

/// A folder for the status line, the home folder as "~" (IntelliJ's
/// `getLocationRelativeToUserHome`).
pub fn home_relative(dir: &str) -> String {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    let home = home.trim_end_matches(['/', '\\']);
    match dir.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with(['/', '\\'])) => format!("~{rest}"),
        _ => dir.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_search_matches_substrings_and_word_starts() {
        assert_eq!(speed_match("act", "MainActivity.kt"), Some(vec![4..7]));
        assert_eq!(speed_match("ma", "MainActivity.kt"), Some(vec![0..2]));
        assert_eq!(speed_match("mav", "MainActivity.kt"), None);
        assert_eq!(speed_match("mact", "MainActivity.kt"), Some(vec![0..1, 4..7]));
        assert_eq!(speed_match("bg", "build.gradle.kts"), Some(vec![0..1, 6..7]));
        assert_eq!(speed_match("xyz", "build.gradle.kts"), None);
        assert_eq!(speed_match("", "x"), Some(vec![]));
    }

    #[test]
    fn tool_windows_sort_by_mnemonic_then_title() {
        let tools: Vec<(&str, Option<char>)> = vec![("Project", Some('1')), ("Terminal", None), ("Commit", Some('0')), ("Build", None), ("Logcat", Some('6')), ("Git", Some('9')), ("Event Log", None)];
        let m = mnemonics(&tools);
        assert_eq!(m, [Some("1"), Some("T"), Some("0"), Some("B"), Some("6"), Some("9"), Some("L")].map(|s| s.map(str::to_owned)));
        let other = mnemonics(&[("Logcat", None), ("Layout", None)]);
        assert_eq!(other, [Some("L".to_owned()), Some("0".to_owned())]);
    }

    #[test]
    fn duplicate_names_get_the_folder_that_tells_them_apart() {
        let paths = ["app/src/main/AndroidManifest.xml", "app/src/debug/AndroidManifest.xml", "app/build.gradle.kts", "lib/build.gradle.kts", "app/src/main/Main.kt"].map(String::from);
        assert_eq!(unique_dirs(&paths), ["main", "debug", "app", "lib", ""]);
    }
}
