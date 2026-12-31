//! The Structure tool window (Alt+7), as IntelliJ's: the open editor's file
//! as a tree of its declarations. A click goes to the declaration and keeps
//! the focus here ("Navigate with Single Click", on by default in
//! `StructureViewFactoryImpl`), Enter or a double-click moves the focus to
//! the editor too. Follows the open editor and re-reads the file's
//! declarations when the index changes, while it shows. The title's View
//! Options (IntelliJ's new UI, `StructureViewComponent.getViewActions`)
//! sorts and filters the tree; its ⋮ (`getDotsActions`) holds Expand All,
//! Collapse All, Navigate with Single Click and Always Select Opened
//! Element, which follows the editor's caret. The choices are remembered.

use std::collections::HashSet;
use std::ops::Range;

use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::domain::structure_order;
use crate::index::nav::Target;
use crate::ui::file_editor::FileEditor;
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
    /// Its container-qualified name, which collapsing and the selection go by.
    key: String,
    /// Its visibility rank (see [`structure_order::access_level`]).
    access: u8,
    /// The visibility icon after its own (Kotlin and Java).
    visibility: Option<Icon>,
    /// A member property or field, which Show › Properties / Fields hides.
    property: bool,
    /// Its name is struck through.
    deprecated: bool,
    /// The supertype an inherited member comes from (Show › Inherited).
    from: Option<SharedString>,
    /// The lines it spans in the file, from its name's; none for an
    /// inherited member.
    span: Option<(u32, u32)>,
    parent: Option<usize>,
}

/// The View Options' choices, from the settings.
#[derive(Clone, Copy)]
struct Options {
    alphabetically: bool,
    by_visibility: bool,
    inherited: bool,
    non_public: bool,
    properties: bool,
    single_click: bool,
    follow_caret: bool,
}

impl Options {
    fn get(cx: &App) -> Self {
        let d = &crate::settings::Settings::get(cx).diff;
        Self { alphabetically: d.view_alphabetically, by_visibility: d.view_by_visibility, inherited: d.view_inherited, non_public: d.view_non_public, properties: d.view_properties, single_click: d.view_single_click, follow_caret: d.view_autoscroll_from_source }
    }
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
    options: Options,
    /// A Kotlin or Java file, which has IntelliJ's visibility sorter and filters.
    jvm: bool,
    kotlin: bool,
    shown: bool,
    stale: bool,
    /// The open editor, whose caret Always Select Opened Element follows,
    /// and the caret's line last followed.
    editor: Option<Entity<FileEditor>>,
    caret_line: Option<u32>,
    _editor_subscription: Option<Subscription>,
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
            let edited_here = matches!(event, IndexEvent::Edited(path) if this.path.as_deref() == Some(path.as_str()));
            if matches!(event, IndexEvent::Changed) || edited_here {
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
            options: Options::get(cx),
            jvm: false,
            kotlin: false,
            shown: false,
            stale: true,
            editor: None,
            caret_line: None,
            _editor_subscription: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Reads the file's declarations while shown.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        let opened = shown && !self.shown;
        self.shown = shown;
        if shown && self.stale {
            self.read(cx);
        } else if opened {
            self.follow_caret(true, cx);
        }
    }

    /// Follows the open editor's caret for Always Select Opened Element.
    pub fn set_editor(&mut self, editor: Option<Entity<FileEditor>>, cx: &mut Context<Self>) {
        if self.editor.as_ref().map(|e| e.entity_id()) == editor.as_ref().map(|e| e.entity_id()) {
            return;
        }
        self._editor_subscription = editor.as_ref().map(|editor| {
            let input = editor.read(cx).input().clone();
            cx.observe(&input, |this, _, cx| this.follow_caret(false, cx))
        });
        self.editor = editor;
        self.caret_line = None;
    }

    /// Always Select Opened Element: selects the declaration around the
    /// editor's caret when its line changes (or `force`d, on opening a file),
    /// without going to it.
    fn follow_caret(&mut self, force: bool, cx: &mut Context<Self>) {
        if !self.shown || !self.options.follow_caret || self.stale {
            return;
        }
        let Some(editor) = &self.editor else { return };
        let editor = editor.read(cx);
        if self.path.as_deref() != Some(editor.path()) {
            return;
        }
        let line = editor.cursor(cx).0;
        if !force && self.caret_line == Some(line) {
            return;
        }
        self.caret_line = Some(line);
        self.reveal(line, cx);
    }

    /// Selects the innermost shown declaration spanning `line`, opening its
    /// containers, or the file's row when none does.
    fn reveal(&mut self, line: u32, cx: &mut Context<Self>) {
        let mut found = innermost(self.nodes.iter().map(|n| n.span), line);
        while let Some(i) = found.filter(|&i| !self.shows(i)) {
            found = self.nodes[i].parent;
        }
        let mut opened = self.collapsed.remove("");
        let mut up = found.and_then(|i| self.nodes[i].parent);
        while let Some(p) = up {
            opened |= self.collapsed.remove(&self.nodes[p].key);
            up = self.nodes[p].parent;
        }
        if opened {
            self.rebuild();
        }
        let row = self.rows.iter().copied().find(|r| r.node == found);
        if row.is_some() && row != self.selected {
            self.selected = row;
            if let Some(ix) = self.rows.iter().position(|r| Some(*r) == row) {
                self.scroll.scroll_to_item(ix, gpui_kit::ScrollStrategy::Center);
            }
            cx.notify();
        } else if opened {
            cx.notify();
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
        let path = self.path.clone().unwrap_or_default();
        self.kotlin = path.ends_with(".kt") || path.ends_with(".kts");
        self.jvm = self.kotlin || path.ends_with(".java");
        let (members, mut texts, source, inherited) = match &self.path {
            Some(path) => {
                let index = self.index.read(cx);
                let inherited = if self.jvm { index.inherited_members(path) } else { Vec::new() };
                (index.structure_members(path), index.member_texts(path), index.file_text(path).unwrap_or_default(), inherited)
            }
            None => Default::default(),
        };
        let lines: Vec<&str> = source.lines().collect();
        let mut depths: Vec<usize> = Vec::with_capacity(members.len());
        for member in &members {
            depths.push(member.parent.map_or(0, |p| depths[p] + 1));
        }
        let (roots, children) = nest(&depths);
        let ends: Vec<u32> = members.iter().map(|m| m.end).collect();
        let locals: Vec<bool> = members.iter().map(|m| m.local).collect();
        let symbols: Vec<_> = members.into_iter().map(|m| m.m).collect();
        let keep = self.selected.and_then(|row| row.node).map(|n| self.nodes[n].key.clone());
        let types: Vec<bool> = symbols.iter().map(|m| m.kind.is_type()).collect();
        let interfaces: Vec<bool> = symbols.iter().map(|m| m.kind == crate::index::symbols::SymbolKind::Interface).collect();
        let mut parents: Vec<Option<usize>> = vec![None; symbols.len()];
        for (i, kids) in children.iter().enumerate() {
            for &c in kids {
                parents[c] = Some(i);
            }
        }
        let mut nodes: Vec<Node> = Vec::with_capacity(symbols.len());
        let visibility = |access: u8, kotlin: bool, jvm: bool| jvm.then(|| crate::ui::navigate::visibility_icon(structure_order::visibility(kotlin, access)));
        for (i, (m, children)) in symbols.into_iter().zip(children).enumerate() {
            let text = texts.remove(&(m.target.line, m.target.name.clone())).unwrap_or_else(|| m.target.name.clone());
            let line = lines.get(m.target.line as usize).copied().unwrap_or_default();
            let implicit = m.kind == crate::index::symbols::SymbolKind::EnumMember || parents[i].is_some_and(|p| interfaces[p]);
            let access = structure_order::member_access(self.kotlin, line, &m.target.name, implicit);
            let property = is_property(self.kotlin, m.kind) && m.target.container.is_some();
            let end = ends[i];
            let span = Some((m.target.line, end.max(m.target.line)));
            nodes.push(Node { icon: crate::ui::navigate::match_icon(&m), text: text.into(), key: key(&m.target), access, visibility: visibility(access, self.kotlin, self.jvm && !locals[i]), property, deprecated: m.deprecated, from: None, span, parent: None, target: m.target, children });
        }
        // Show › Inherited: under their type, after its own members.
        for member in inherited {
            let Some(parent) = nodes.iter().enumerate().position(|(i, n)| types[i] && n.target.line == member.class_line) else { continue };
            let property = is_property(self.kotlin, member.m.kind);
            let key = format!("{}.{}", nodes[parent].key, member.m.target.name);
            let id = nodes.len();
            nodes[parent].children.push(id);
            nodes.push(Node {
                icon: crate::ui::navigate::match_icon(&member.m),
                text: member.text.into(),
                deprecated: member.m.deprecated,
                key,
                access: member.access,
                visibility: visibility(member.access, member.m.target.path.ends_with(".kt"), true),
                property,
                from: Some(format!("→{}", member.from).into()),
                span: None,
                parent: None,
                target: member.m.target,
                children: Vec::new(),
            });
        }
        for i in 0..nodes.len() {
            for c in nodes[i].children.clone() {
                nodes[c].parent = Some(i);
            }
        }
        self.nodes = nodes;
        self.roots = roots;
        self.rebuild();
        self.selected = keep.and_then(|k| self.rows.iter().copied().find(|r| r.node.is_some_and(|n| self.nodes[n].key == k)));
        cx.notify();
        self.follow_caret(true, cx);
    }

    /// Whether the View Options' Show section keeps a declaration (and the
    /// ones inside it).
    fn shows(&self, i: usize) -> bool {
        let node = &self.nodes[i];
        let o = self.options;
        (o.inherited || node.from.is_none()) && (!self.jvm || o.non_public || node.access == 1) && (!self.jvm || o.properties || !node.property)
    }

    /// The shown ones of `ids`, in the View Options' Sort order: by
    /// visibility, then by name, among siblings only.
    fn sorted(&self, ids: &[usize]) -> Vec<usize> {
        let mut ids: Vec<usize> = ids.iter().copied().filter(|&i| self.shows(i)).collect();
        let (by_visibility, alphabetically) = (self.options.by_visibility && self.jvm, self.options.alphabetically);
        if by_visibility || alphabetically {
            ids.sort_by_cached_key(|&i| {
                let node = &self.nodes[i];
                (if by_visibility { node.access } else { 0 }, if alphabetically { node.target.name.to_lowercase() } else { String::new() })
            });
        }
        ids
    }

    fn set_option(&mut self, set: fn(&mut crate::settings::Settings, bool), on: bool, cx: &mut Context<Self>) {
        crate::settings::Settings::update(cx, |s| set(s, on));
        self.options = Options::get(cx);
        self.rebuild();
        if self.selected.is_some_and(|s| !self.rows.contains(&s)) {
            self.selected = None;
        }
        cx.notify();
        self.follow_caret(true, cx);
    }

    /// The title's ⋮: IntelliJ's `getDotsActions`.
    fn dots_menu(&self, menu: PopupMenu, cx: &mut Context<Self>) -> PopupMenu {
        type Set = fn(&mut crate::settings::Settings, bool);
        let this = cx.entity();
        let o = self.options;
        let item = |label: &'static str, on: bool, set: Set| {
            let this = this.clone();
            PopupMenuItem::new(label).checked(on).on_click(move |_, _, cx| this.update(cx, |this, cx| this.set_option(set, !on, cx)))
        };
        let (expand, collapse) = (this.clone(), this.clone());
        menu.item(PopupMenuItem::new("Expand All").icon(icons::EXPAND_ALL).on_click(move |_, _, cx| expand.update(cx, |this, cx| this.set_all_collapsed(false, cx))))
            .item(PopupMenuItem::new("Collapse All").icon(icons::COLLAPSE_ALL).on_click(move |_, _, cx| collapse.update(cx, |this, cx| this.set_all_collapsed(true, cx))))
            .separator()
            .item(item("Navigate with Single Click", o.single_click, |s, v| s.diff.view_single_click = v))
            .item(item("Always Select Opened Element", o.follow_caret, |s, v| s.diff.view_autoscroll_from_source = v))
    }

    /// The title's View Options: IntelliJ's Sort and Show sections (the
    /// latter is the code's "Filter"), each sorted by name. Kotlin's filters
    /// are Inherited, Non-public and Properties, Java's Fields, Inherited
    /// and Non-public; other languages only sort by name.
    fn view_options(&self, menu: PopupMenu, cx: &mut Context<Self>) -> PopupMenu {
        type Set = fn(&mut crate::settings::Settings, bool);
        let this = cx.entity();
        let o = self.options;
        let item = |label: &'static str, on: bool, set: Set| {
            let this = this.clone();
            PopupMenuItem::new(label).checked(on).on_click(move |_, _, cx| this.update(cx, |this, cx| this.set_option(set, !on, cx)))
        };
        let mut menu = menu.label("Sort").item(item("Alphabetically", o.alphabetically, |s, v| s.diff.view_alphabetically = v));
        if !self.jvm {
            return menu;
        }
        menu = menu.item(item("By Visibility", o.by_visibility, |s, v| s.diff.view_by_visibility = v)).label("Show");
        let properties = || item(if self.kotlin { "Properties" } else { "Fields" }, o.properties, |s, v| s.diff.view_properties = v);
        if !self.kotlin {
            menu = menu.item(properties());
        }
        menu = menu.item(item("Inherited", o.inherited, |s, v| s.diff.view_inherited = v)).item(item("Non-public", o.non_public, |s, v| s.diff.view_non_public = v));
        if self.kotlin { menu.item(properties()) } else { menu }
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
            if !self.collapsed.contains(&self.nodes[i].key) {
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
        row.node.map(|n| self.nodes[n].key.clone()).unwrap_or_default()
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
            self.collapsed.extend(self.nodes.iter().filter(|n| !n.children.is_empty()).map(|n| n.key.clone()));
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
        if changed && self.options.single_click {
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
                let deprecated = row.node.is_some_and(|n| self.nodes[n].deprecated);
                let (icon, visibility, name, from): (Icon, Option<Icon>, SharedString, Option<SharedString>) = match row.node {
                    Some(n) => (self.nodes[n].icon.clone(), self.nodes[n].visibility.clone(), self.nodes[n].text.clone(), self.nodes[n].from.clone()),
                    None => {
                        let path = self.path.clone().unwrap_or_default();
                        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
                        (crate::ui::common::file_icon(&name), None, name.into(), None)
                    }
                };
                // An inherited member is greyed, with its supertype after it.
                let inherited = from.is_some();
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
                    // IntelliJ's RowIcon: the visibility right after the element's icon.
                    .when_some(visibility, |el, v| el.child(div().ml(px(-4.)).child(v.xsmall())))
                    .child(div().when(inherited, |el| el.text_color(palette.text_secondary)).when(deprecated, |el| el.line_through()).child(name))
                    .children(from.map(|from| div().text_color(palette.text_secondary).child(from)))
                    .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.selected = Some(row);
                        let double = event.click_count() >= 2;
                        if double || this.options.single_click {
                            this.navigate(row, double, cx);
                        }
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
        let header = h_flex()
            .h(px(crate::ui::common::header_height()))
            .px_2()
            .gap_1()
            .flex_shrink_0()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Structure"))
            .child(div().flex_1())
            .child({
                let this = cx.entity().downgrade();
                tool_button("structure-view-options", icons::SHOW, "View Options").dropdown_menu(move |menu, _, cx| match this.upgrade() {
                    Some(this) => this.update(cx, |this, cx| this.view_options(menu, cx)),
                    None => menu,
                })
            })
            .child({
                let this = cx.entity().downgrade();
                tool_button("structure-options", icons::MORE_VERTICAL, "Options").dropdown_menu(move |menu, _, cx| match this.upgrade() {
                    Some(this) => this.update(cx, |this, cx| this.dots_menu(menu, cx)),
                    None => menu,
                })
            })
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

/// The innermost of the spans that holds `line`: the latest-starting one, as
/// declarations nest.
fn innermost(spans: impl Iterator<Item = Option<(u32, u32)>>, line: u32) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    for (i, span) in spans.enumerate() {
        if let Some((start, _)) = span.filter(|&(start, end)| start <= line && line <= end) {
            if best.is_none_or(|(_, s)| start >= s) {
                best = Some((i, start));
            }
        }
    }
    best.map(|(i, _)| i)
}

/// What Kotlin's Properties and Java's Fields filters hide (inside a type).
fn is_property(kotlin: bool, kind: crate::index::symbols::SymbolKind) -> bool {
    use crate::index::symbols::SymbolKind;
    matches!(kind, SymbolKind::Field | SymbolKind::Property | SymbolKind::Constant) || (!kotlin && kind == SymbolKind::EnumMember)
}

#[cfg(test)]
mod tests {
    use super::{innermost, nest};

    #[test]
    fn the_caret_selects_the_innermost_declaration_around_it() {
        // class A (0-9) { fun b (2-4); fun c (6-8) }, inherited d, fun e (11-12)
        let spans = [Some((0, 9)), Some((2, 4)), Some((6, 8)), None, Some((11, 12))];
        let at = |line| innermost(spans.iter().copied(), line);
        assert_eq!(at(3), Some(1));
        assert_eq!(at(5), Some(0));
        assert_eq!(at(8), Some(2));
        assert_eq!(at(10), None);
        assert_eq!(at(11), Some(4));
    }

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
