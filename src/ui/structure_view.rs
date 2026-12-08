//! The Structure tool window (Alt+7), as IntelliJ's: the open editor's file
//! as a tree of its declarations. A click goes to the declaration and keeps
//! the focus here ("Navigate with Single Click", on by default in
//! `StructureViewFactoryImpl`), Enter or a double-click moves the focus to
//! the editor too. Follows the open editor and re-reads the file's
//! declarations when the index changes, while it shows.

use std::collections::HashSet;
use std::ops::Range;

use gpui_kit::component::{Icon, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::index::nav::Target;
use crate::index::service::{CodeIndex, IndexEvent};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common::tool_button;

const ROW: f32 = 22.;
const INDENT: f32 = 16.;

pub enum StructureEvent {
    /// Go to a declaration; `focus` moves the focus to the editor.
    Navigate { target: Target, focus: bool },
    Hide,
}

/// One declaration and the declarations inside it.
struct Node {
    target: Target,
    /// The name with its parameter and return types.
    text: SharedString,
    icon: Icon,
    children: Vec<usize>,
}

/// A visible row: the file (`None`) or a declaration, and its depth.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Row {
    node: Option<usize>,
    depth: usize,
}

pub struct StructureView {
    index: Entity<CodeIndex>,
    /// The open editor's file, relative to the project.
    path: Option<String>,
    nodes: Vec<Node>,
    roots: Vec<usize>,
    /// Collapsed declarations, by their container-qualified name, so a
    /// refresh keeps them; the file's own row is `""`.
    collapsed: HashSet<String>,
    rows: Vec<Row>,
    selected: Option<Row>,
    sort_alphabetically: bool,
    shown: bool,
    stale: bool,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<StructureEvent> for StructureView {}

impl Focusable for StructureView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Which declarations each one holds, by the container IntelliJ's tree nests
/// them under: a declaration goes inside the nearest one before it that is a
/// level up. Returns the top-level ones; `depths[i]` is how deep `i` sits.
fn nest(depths: &[usize]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut roots = Vec::new();
    let mut children = vec![Vec::new(); depths.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, &depth) in depths.iter().enumerate() {
        while open.last().is_some_and(|&p| depths[p] >= depth) {
            open.pop();
        }
        match open.last() {
            Some(&parent) => children[parent].push(i),
            None => roots.push(i),
        }
        open.push(i);
    }
    (roots, children)
}

fn key(target: &Target) -> String {
    match &target.container {
        Some(container) => format!("{container}.{}", target.name),
        None => target.name.clone(),
    }
}

impl StructureView {
    pub fn new(index: Entity<CodeIndex>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.subscribe(&index, |this, _, event: &IndexEvent, cx| {
            if matches!(event, IndexEvent::Changed) {
                this.stale = true;
                if this.shown {
                    this.read(cx);
                }
            }
        })];
        Self {
            index,
            path: None,
            nodes: Vec::new(),
            roots: Vec::new(),
            collapsed: HashSet::new(),
            rows: Vec::new(),
            selected: None,
            sort_alphabetically: false,
            shown: false,
            stale: true,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Reads the file's declarations while shown.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.shown = shown;
        if shown && self.stale {
            self.read(cx);
        }
    }

    pub fn set_file(&mut self, path: Option<String>, cx: &mut Context<Self>) {
        if self.path != path {
            self.path = path;
            self.collapsed.clear();
            self.selected = None;
            self.stale = true;
            if self.shown {
                self.read(cx);
            } else {
                self.nodes.clear();
                self.roots.clear();
                self.rows.clear();
            }
        }
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.stale = false;
        let (symbols, mut texts) = match &self.path {
            Some(path) => {
                let index = self.index.read(cx);
                (index.file_symbols(path), index.member_texts(path))
            }
            None => Default::default(),
        };
        let depths: Vec<usize> = symbols.iter().map(|m| m.target.container.as_deref().map_or(0, |c| c.split('.').count())).collect();
        let (roots, children) = nest(&depths);
        let keep = self.selected.and_then(|row| row.node).map(|n| key(&self.nodes[n].target));
        self.nodes = symbols.into_iter().zip(children).map(|(m, children)| {
                let text = texts.remove(&(m.target.line, m.target.name.clone())).unwrap_or_else(|| m.target.name.clone());
                Node { icon: crate::ui::navigate::symbol_icon(m.kind), text: text.into(), target: m.target, children }
            }).collect();
        self.roots = roots;
        self.rebuild();
        self.selected = keep.and_then(|k| self.rows.iter().copied().find(|r| r.node.is_some_and(|n| key(&self.nodes[n].target) == k)));
        cx.notify();
    }

    fn sorted(&self, ids: &[usize]) -> Vec<usize> {
        let mut ids = ids.to_vec();
        if self.sort_alphabetically {
            ids.sort_by_cached_key(|&i| self.nodes[i].target.name.to_lowercase());
        }
        ids
    }

    fn rebuild(&mut self) {
        self.rows.clear();
        if self.path.is_none() || self.nodes.is_empty() {
            return;
        }
        self.rows.push(Row { node: None, depth: 0 });
        if self.collapsed.contains("") {
            return;
        }
        let mut stack: Vec<(usize, usize)> = self.sorted(&self.roots).into_iter().rev().map(|i| (i, 1)).collect();
        while let Some((i, depth)) = stack.pop() {
            self.rows.push(Row { node: Some(i), depth });
            if !self.collapsed.contains(&key(&self.nodes[i].target)) {
                stack.extend(self.sorted(&self.nodes[i].children).into_iter().rev().map(|c| (c, depth + 1)));
            }
        }
    }

    fn has_children(&self, row: Row) -> bool {
        match row.node {
            None => !self.roots.is_empty(),
            Some(n) => !self.nodes[n].children.is_empty(),
        }
    }

    fn row_key(&self, row: Row) -> String {
        row.node.map(|n| key(&self.nodes[n].target)).unwrap_or_default()
    }

    fn set_collapsed(&mut self, row: Row, collapsed: bool, cx: &mut Context<Self>) {
        let key = self.row_key(row);
        let changed = if collapsed { self.collapsed.insert(key) } else { self.collapsed.remove(&key) };
        if changed {
            self.rebuild();
            cx.notify();
        }
    }

    fn set_all_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.collapsed.clear();
        if collapsed {
            // The file's row stays open, as Collapse All leaves IntelliJ's root.
            self.collapsed.extend(self.nodes.iter().filter(|n| !n.children.is_empty()).map(|n| key(&n.target)));
        }
        self.rebuild();
        if self.selected.is_some_and(|s| !self.rows.contains(&s)) {
            self.selected = None;
        }
        cx.notify();
    }

    fn navigate(&mut self, row: Row, focus: bool, cx: &mut Context<Self>) {
        if let Some(n) = row.node {
            cx.emit(StructureEvent::Navigate { target: self.nodes[n].target.clone(), focus });
        }
    }

    /// Selects a row from the keyboard; with Navigate with Single Click
    /// IntelliJ shows its declaration in the editor too.
    fn select(&mut self, row: Row, cx: &mut Context<Self>) {
        let changed = self.selected != Some(row);
        self.selected = Some(row);
        if let Some(ix) = self.rows.iter().position(|r| *r == row) {
            self.scroll.scroll_to_item(ix, gpui_kit::ScrollStrategy::Nearest);
        }
        if changed {
            self.navigate(row, false, cx);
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
                    self.navigate(row, true, cx);
                }
            }
            // As in a tree: right opens a node, then goes to its first
            // child; left closes it, then goes to its parent.
            "right" => {
                let (Some(row), Some(at)) = (self.selected, at) else { return };
                if self.has_children(row) {
                    if self.collapsed.contains(&self.row_key(row)) {
                        self.set_collapsed(row, false, cx);
                    } else if let Some(next) = self.rows.get(at + 1).copied() {
                        self.select(next, cx);
                    }
                }
            }
            "left" => {
                let (Some(row), Some(at)) = (self.selected, at) else { return };
                if self.has_children(row) && !self.collapsed.contains(&self.row_key(row)) {
                    self.set_collapsed(row, true, cx);
                } else if let Some(parent) = self.rows[..at].iter().rev().find(|r| r.depth + 1 == row.depth).copied() {
                    self.select(parent, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = cx.palette().clone();
        let focused = self.focus.contains_focused(window, cx);
        range
            .filter_map(|ix| self.rows.get(ix).copied().map(|r| (ix, r)))
            .map(|(ix, row)| {
                let selected = self.selected == Some(row);
                let expandable = self.has_children(row);
                let collapsed = self.collapsed.contains(&self.row_key(row));
                let (icon, name): (Icon, SharedString) = match row.node {
                    Some(n) => (self.nodes[n].icon.clone(), self.nodes[n].text.clone()),
                    None => {
                        let path = self.path.clone().unwrap_or_default();
                        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
                        (crate::ui::common::file_icon(&name), name.into())
                    }
                };
                h_flex()
                    .id(("structure-row", ix))
                    .h(px(ROW))
                    .w_full()
                    .pl(px(4. + INDENT * row.depth as f32))
                    .gap_1()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .when(selected, |el| el.bg(if focused { palette.selection } else { palette.selection_inactive }))
                    .when(!selected, |el| el.hover(|el| el.bg(palette.hover)))
                    .child(
                        div()
                            .id(("structure-chevron", ix))
                            .w(px(16.))
                            .flex_none()
                            .when(expandable, |el| {
                                el.child(Icon::new(if collapsed { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }).xsmall()).on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let collapsed = this.collapsed.contains(&this.row_key(row));
                                    this.set_collapsed(row, !collapsed, cx);
                                }))
                            }),
                    )
                    .child(icon.xsmall())
                    .child(name)
                    .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.selected = Some(row);
                        this.navigate(row, event.click_count() >= 2, cx);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }
}

impl Render for StructureView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let sort = self.sort_alphabetically;
        let header = h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_2()
            .gap_1()
            .flex_shrink_0()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Structure"))
            .child(div().flex_1())
            .child(tool_button("structure-sort", icons::SORT_ALPHABETICALLY, "Sort Alphabetically").selected(sort).on_click(cx.listener(|this, _, _, cx| {
                this.sort_alphabetically = !this.sort_alphabetically;
                this.rebuild();
                cx.notify();
            })))
            .child(tool_button("structure-expand", icons::EXPAND_ALL, "Expand All").on_click(cx.listener(|this, _, _, cx| this.set_all_collapsed(false, cx))))
            .child(tool_button("structure-collapse", icons::COLLAPSE_ALL, "Collapse All").on_click(cx.listener(|this, _, _, cx| this.set_all_collapsed(true, cx))))
            .child(tool_button("structure-hide", icons::HIDE, "Hide").on_click(cx.listener(|_, _, _, cx| cx.emit(StructureEvent::Hide))));
        let body = if self.rows.is_empty() {
            div().size_full().flex().items_center().justify_center().text_sm().text_color(palette.text_secondary).child("No structure").into_any_element()
        } else {
            uniform_list("structure-rows", self.rows.len(), cx.processor(Self::render_rows)).track_scroll(&self.scroll).size_full().into_any_element()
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
    use super::nest;

    #[test]
    fn nests_declarations_under_the_one_a_level_up() {
        // class A { fun a1; class B { fun b1 } fun a2 } fun top
        let (roots, children) = nest(&[0, 1, 1, 2, 1, 0]);
        assert_eq!(roots, vec![0, 5]);
        assert_eq!(children[0], vec![1, 2, 4]);
        assert_eq!(children[2], vec![3]);
        assert!(children[1].is_empty() && children[5].is_empty());
    }

    #[test]
    fn a_member_without_its_container_stays_at_the_top() {
        let (roots, children) = nest(&[1, 1]);
        assert_eq!(roots, vec![0, 1]);
        assert!(children.iter().all(Vec::is_empty));
    }
}
