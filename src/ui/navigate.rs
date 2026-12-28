//! Code navigation UI: the "Choose Declaration" and Show Usages lists,
//! Recent Files and File Structure pickers.

use std::rc::Rc;
use crate::ui::as_icons as icons;

use gpui_kit::component::{
    WindowExt as _, h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::domain::structure_order;
use crate::index::nav::Target;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use crate::theme::ActivePalette as _;
use gpui_kit::component::Icon;
use crate::ui::common::{self};
use crate::ui::find_view::FoundItem;

/// Something to open: a path and position.
#[derive(Clone)]
pub struct OpenTarget(pub Target);

pub fn symbol_icon(kind: crate::index::symbols::SymbolKind) -> Icon {
    use crate::index::symbols::SymbolKind as K;
    // Android Studio's structure icons.
    match kind {
        K::Class | K::Struct | K::Extension => icons::CLASS,
        K::Interface | K::Protocol | K::Trait => icons::INTERFACE,
        K::Enum => icons::ENUM,
        K::Function | K::Macro => icons::FUNCTION,
        K::Method | K::Constructor => icons::METHOD,
        K::Field | K::EnumMember => icons::FIELD,
        K::Property => icons::PROPERTY,
        K::Constant => icons::CONSTANT,
        K::Variable => icons::VARIABLE,
        K::Module | K::Namespace => icons::PACKAGE,
        K::TypeAlias => icons::TYPE_ALIAS,
    }
    .into()
}

/// A Go to Symbol / Structure entry's icon, as the element's own icon in
/// IntelliJ: a type's as the Project view draws it (Kotlin's with its
/// mark, `object`, abstract, annotation); a Kotlin member's as
/// `KotlinIconProvider` draws its declaration (FIELD_VAL / FIELD_VAR for
/// `val` / `var`; extension, abstract, `suspend` functions); else the
/// kind's.
pub fn match_icon(m: &crate::index::nav::SymbolMatch) -> Icon {
    let kotlin = m.target.path.ends_with(".kt") || m.target.path.ends_with(".kts");
    if m.kind.is_type() && m.kind != crate::index::symbols::SymbolKind::TypeAlias {
        let flavor = crate::ui::project_view::class_kind_of(m.kind, m.detail.as_deref());
        return crate::ui::project_view::class_icon(flavor, kotlin).into();
    }
    if kotlin {
        if let Some(icon) = kotlin_member_icon(m.kind, m.detail.as_deref().unwrap_or_default()) {
            return icon.into();
        }
    }
    symbol_icon(m.kind)
}

/// `KotlinIconProvider`'s icon for a declaration (its PSI order: an
/// extension first, then a member's abstract before `suspend`).
fn kotlin_member_icon(kind: crate::index::symbols::SymbolKind, detail: &str) -> Option<crate::ui::as_icons::AsIcon> {
    use crate::index::symbols::SymbolKind as K;
    let has = |word: &str| detail.split(' ').any(|w| w == word);
    Some(match kind {
        K::Property if has("val") => icons::FIELD_VALUE,
        K::Property if has("var") => icons::FIELD_VARIABLE,
        K::Function | K::Method if has("extension") => if has("abstract") { icons::ABSTRACT_EXTENSION_FUNCTION } else { icons::FUNCTION },
        // In an `object` or a companion: drawn as a top-level function.
        K::Method if has("in-object") => if has("suspend") { icons::SUSPEND_FUNCTION } else { icons::FUNCTION },
        K::Method if has("abstract") => icons::METHOD_ABSTRACT,
        K::Method if has("suspend") => icons::SUSPEND_METHOD,
        K::Function if has("suspend") => icons::SUSPEND_FUNCTION,
        _ => return None,
    })
}

/// "Choose Declaration": several targets for one name. `locations` is what
/// each row shows on the right (file and line, or library and path).
pub fn choose_target(
    title: impl Into<gpui_kit::SharedString>,
    targets: Vec<Target>,
    locations: Vec<String>,
    at: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    on_pick: Rc<dyn Fn(Target, &mut Window, &mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    let items: Vec<FoundItem> = targets
        .into_iter()
        .map(|t| {
            let name = if t.name.is_empty() { t.path.rsplit(['/', '\\']).next().unwrap_or(&t.path).to_owned() } else { t.name.clone() };
            FoundItem {
                title: match &t.container {
                    Some(c) => format!("{c}.{name}"),
                    None => name,
                },
                deprecated: false,
                detail: t.label.clone(),
                icon: common::file_icon(&t.path),
                target: t,
            }
        })
        .collect();
    let n = items.len();
    let title = title.into();
    // A popup at an anchor is as wide as its rows, as IntelliJ's; centered
    // choosers keep their width.
    let width = match at {
        Some(_) => {
            let rows = items.iter().enumerate().map(|(i, it)| {
                let loc = locations.get(i).map_or("", String::as_str);
                // Title at the body size, detail and location smaller.
                it.title.chars().count() as f32 * 7.5 + (it.detail.chars().count() + loc.chars().count().min(60)) as f32 * 6.5 + 100.
            });
            let head = title.chars().count() as f32 * 8. + 80.;
            rows.fold(head, f32::max).clamp(320., 760.)
        }
        None => 640.,
    };
    let picker = Picker { title, items, indents: vec![0; n], locations, rich: Vec::new(), on_find: None, filterable: false, width, at, selected: 0, empty: Vec::new(), structure: None };
    open_picker(picker, on_pick, window, cx);
}

/// A row of IntelliJ's implementation choosers: "LeanbackActivity
/// (top.demo.activities)" with the class and visibility icons, and the
/// module or library on the right.
#[derive(Clone)]
pub struct SymbolRow {
    pub name: String,
    pub package: Option<String>,
    pub icon: Icon,
    pub visibility: Option<Icon>,
    /// "My_TV.app.main", "Gradle: androidx.activity:activity:1.9.0@aar (classes.jar)".
    pub location: String,
    pub library: bool,
    /// An action after the targets (Go to Test's "Create New Test…"): its
    /// icon and name in the UI font, no location.
    pub action: bool,
}

/// "Choose Implementation of …": the gutter markers' popup, as IntelliJ's,
/// with a button that moves the list to the Find tool window.
#[allow(clippy::too_many_arguments)]
pub fn choose_symbol(
    title: String,
    targets: Vec<Target>,
    rows: Vec<SymbolRow>,
    at: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    on_pick: Rc<dyn Fn(Target, &mut Window, &mut App)>,
    on_find: Rc<dyn Fn(&mut Window, &mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    let items: Vec<FoundItem> = targets
        .into_iter()
        .zip(&rows)
        .map(|(t, r)| FoundItem { title: r.name.clone(), deprecated: false, detail: r.package.clone().unwrap_or_default(), icon: r.icon.clone(), target: t })
        .collect();
    let n = items.len();
    // As wide as the rows: the name and package in the editor font, the
    // location in the UI's.
    let width = rows
        .iter()
        .map(|r| (r.name.chars().count() + r.package.as_ref().map_or(0, |p| p.chars().count() + 3)) as f32 * 8.2 + r.location.chars().count().min(80) as f32 * 7. + 110.)
        .fold(title.chars().count() as f32 * 7.8 + 90., f32::max)
        .clamp(360., 980.);
    let picker = Picker { title: title.into(), items, indents: vec![0; n], locations: Vec::new(), rich: rows, on_find: Some(on_find), filterable: false, width, at, selected: 0, empty: Vec::new(), structure: None };
    open_picker(picker, on_pick, window, cx);
}

/// A list popup: Choose Declaration, Show Usages, Recent Files (Ctrl+E),
/// File Structure (Ctrl+F12). ↑↓ select, Enter opens.
pub struct ListPicker {
    items: Vec<FoundItem>,
    shown: Vec<usize>,
    /// The filter field; none for Choose Declaration, which takes the keys itself.
    input: Option<Entity<InputState>>,
    focus: FocusHandle,
    selected: usize,
    on_pick: Rc<dyn Fn(Target, &mut Window, &mut App)>,
    /// Indent per item (File Structure nesting).
    indents: Vec<usize>,
    /// Right-aligned text per item (a location).
    locations: Vec<String>,
    /// IntelliJ's symbol rows, when set (implementation choosers).
    rich: Vec<SymbolRow>,
    /// Lines shown when there are no items at all ("No bookmarks added.").
    empty: Vec<gpui_kit::SharedString>,
    /// The items' order unfiltered: as given, or File Structure's sorted.
    order: Vec<usize>,
    /// File Structure's declarations, which its gear sorts.
    structure: Option<Vec<structure_order::Node>>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl ListPicker {
    fn query(&self, cx: &App) -> String {
        self.input.as_ref().map(|i| i.read(cx).value().trim().to_owned()).unwrap_or_default()
    }

    /// Typing leaves only the matching rows; File Structure's gear can turn
    /// that off ("Narrow down on typing"), and then it only selects the
    /// best match.
    fn narrows(&self, cx: &App) -> bool {
        self.structure.is_none() || crate::settings::Settings::get(cx).diff.structure_narrow_down
    }

    fn filter(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let mut position = vec![0; self.items.len()];
        for (at, &i) in self.order.iter().enumerate() {
            position[i] = at;
        }
        let mut scored: Vec<(usize, i32)> = self
            .order
            .iter()
            .filter_map(|&i| crate::index::nav::fuzzy_score(&query, &self.items[i].title).map(|s| (i, s)))
            .collect();
        if query.is_empty() {
            self.shown = self.order.clone();
            self.selected = 0;
        } else if self.narrows(cx) {
            scored.sort_by(|a, b| b.1.cmp(&a.1).then(position[a.0].cmp(&position[b.0])));
            self.shown = scored.into_iter().map(|(i, _)| i).collect();
            self.selected = 0;
        } else {
            self.shown = self.order.clone();
            let best = scored.iter().max_by(|a, b| a.1.cmp(&b.1).then(position[b.0].cmp(&position[a.0])));
            self.selected = best.map_or(0, |(i, _)| position[*i]);
        }
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    /// File Structure's Inherited members checkbox, or Ctrl+F12 again.
    fn toggle_inherited(&mut self, cx: &mut Context<Self>) {
        let on = crate::settings::Settings::get(cx).diff.structure_inherited;
        crate::settings::Settings::update(cx, |s| s.diff.structure_inherited = !on);
        self.reorder(cx);
    }

    /// IntelliJ's toolbar under File Structure's title: the Inherited
    /// members checkbox on the left, the gear on the right.
    fn render_structure_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let on = crate::settings::Settings::get(cx).diff.structure_inherited;
        let view = cx.entity();
        let shortcut = if cfg!(target_os = "macos") { "⌘F12" } else { "Ctrl+F12" };
        h_flex()
            .items_center()
            .child(
                gpui_kit::component::checkbox::Checkbox::new("structure-inherited")
                    .label(format!("Inherited members ({shortcut})"))
                    .checked(on)
                    .text_sm()
                    .on_change(cx.listener(|this, _: &bool, window, cx| {
                        this.toggle_inherited(cx);
                        if let Some(input) = this.input.clone() {
                            crate::ui::dialogs::focus_input(&input, window, cx);
                        }
                    })),
            )
            .child(div().flex_1())
            .child(structure_gear(view))
    }

    /// File Structure's sorters changed: the rows' new order, keeping the
    /// selected row.
    fn reorder(&mut self, cx: &mut Context<Self>) {
        let Some(nodes) = &self.structure else { return };
        let d = &crate::settings::Settings::get(cx).diff;
        self.order = structure_order::order(nodes, d.structure_by_visibility, d.structure_alphabetically);
        if !d.structure_inherited {
            self.order.retain(|&i| !nodes[i].inherited);
        }
        let selected = self.shown.get(self.selected).copied();
        self.filter(cx);
        if let Some(at) = selected.and_then(|i| self.shown.iter().position(|&s| s == i)) {
            self.selected = at;
            self.scroll.scroll_to_item(at);
        }
    }

    fn select(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.shown.len().max(1) as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(n) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn pick(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.shown.get(ix).and_then(|i| self.items.get(*i)) else { return };
        let target = item.target.clone();
        window.close_dialog(cx);
        (self.on_pick)(target, window, cx);
    }
}

impl Render for ListPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let filtered = !self.query(cx).is_empty() && self.narrows(cx);
        let nodes = self.structure.clone().unwrap_or_default();
        let inherited = |i: usize| nodes.get(i).is_some_and(|n| n.inherited);
        // Kotlin and Java declarations have a visibility icon after theirs.
        let visibility = |i: usize| nodes.get(i).and_then(|n| n.visibility).map(visibility_icon);
        let visibility_column = nodes.iter().any(|n| n.visibility.is_some());
        let mut rows = Vec::new();
        for (row, &i) in self.shown.iter().enumerate() {
            let item = &self.items[i];
            let indent = if filtered { 0 } else { self.indents.get(i).copied().unwrap_or(0) };
            let location = self.locations.get(i).cloned().unwrap_or_default();
            if let Some(rich) = self.rich.get(i).filter(|r| r.action) {
                rows.push(
                    h_flex()
                        .id(("pick", row))
                        .flex_none()
                        .h(px(24.))
                        .px(px(6.))
                        .gap(px(6.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .when(row == self.selected, |el| el.bg(palette.selection))
                        .when(row != self.selected, |el| el.hover(|el| el.bg(palette.hover)))
                        .child(common::icon(rich.icon.clone()))
                        .child(div().text_sm().whitespace_nowrap().child(rich.name.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| this.pick(row, window, cx))),
                );
                continue;
            }
            if let Some(rich) = self.rich.get(i) {
                let mono = gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone();
                rows.push(
                    h_flex()
                        .id(("pick", row))
                        .flex_none()
                        .h(px(24.))
                        .px(px(6.))
                        .gap(px(4.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .when(row == self.selected, |el| el.bg(palette.selection))
                        .when(row != self.selected, |el| el.hover(|el| el.bg(palette.hover)))
                        .child(common::icon(rich.icon.clone()))
                        .child(div().w(px(16.)).flex_none().when_some(rich.visibility.clone(), |el, v| el.child(common::icon(v))))
                        .child(
                            h_flex()
                                .ml(px(2.))
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .font_family(mono)
                                .text_sm()
                                .child(rich.name.clone())
                                .when_some(rich.package.clone(), |el, p| el.child(div().ml(px(8.)).text_color(palette.text_secondary).child(format!("({p})")))),
                        )
                        .child(div().flex_1().min_w(px(16.)))
                        .child(div().flex_shrink(1.).min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_sm().text_color(palette.text_secondary).child(rich.location.clone()))
                        .child(common::icon(if rich.library { Icon::from(icons::LIBRARY_FOLDER) } else { Icon::from(icons::MODULE) }).flex_none())
                        .on_click(cx.listener(move |this, _, window, cx| this.pick(row, window, cx))),
                );
                continue;
            }
            rows.push(
                h_flex()
                    .id(("pick", row))
                    .flex_none()
                    .h(px(26.))
                    .pl(px(8. + 16. * indent as f32))
                    .pr_2()
                    .gap_2()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .when(row == self.selected, |el| el.bg(palette.selection))
                    .when(row != self.selected, |el| el.hover(|el| el.bg(palette.hover)))
                    .child(common::icon(item.icon.clone()).text_color(palette.text_secondary))
                    .when(visibility_column, |el| el.child(div().w(px(16.)).flex_none().ml(px(-6.)).when_some(visibility(i), |el, v| el.child(common::icon(v)))))
                    // IntelliJ greys inherited members (NOT_USED_ELEMENT_ATTRIBUTES).
                    .child(div().text_sm().whitespace_nowrap().when(inherited(i), |el| el.text_color(palette.text_secondary)).when(item.deprecated, |el| el.line_through()).child(item.title.clone()))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_xs().text_color(palette.text_secondary).child(item.detail.clone()))
                    .when(!location.is_empty(), |el| {
                        el.child(div().flex_shrink(1.).min_w_0().max_w(px(360.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_xs().text_color(palette.text_secondary).child(location))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| this.pick(row, window, cx))),
            );
        }
        v_flex()
            .track_focus(&self.focus)
            .gap_2()
            .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, _, cx| match event.keystroke.key.as_str() {
                "down" => this.select(1, cx),
                "up" => this.select(-1, cx),
                "pagedown" => this.select(10.min(this.shown.len().saturating_sub(1 + this.selected)) as isize, cx),
                "pageup" => this.select(-(10.min(this.selected) as isize), cx),
                // File Structure: the shortcut again toggles Inherited members.
                "f12" if this.structure.is_some() && (if cfg!(target_os = "macos") { event.keystroke.modifiers.platform } else { event.keystroke.modifiers.control }) => {
                    cx.stop_propagation();
                    this.toggle_inherited(cx);
                }
                _ => {}
            }))
            .when(self.structure.is_some(), |el| el.child(self.render_structure_toolbar(cx)))
            .when_some(self.input.as_ref(), |el, input| el.child(Input::new(input)))
            .child(
                div()
                    .relative()
                    .when(self.shown.is_empty() && (!self.items.is_empty() || self.empty.is_empty()), |el| {
                        el.child(div().p_2().text_sm().text_color(palette.text_secondary).child("Nothing found"))
                    })
                    // IntelliJ's empty status text: centered lines.
                    .when(self.items.is_empty() && !self.empty.is_empty(), |el| {
                        el.child(v_flex().py_6().items_center().text_sm().text_color(palette.text_secondary).children(self.empty.iter().cloned()))
                    })
                    .child(v_flex().id("pick-list").max_h(px(420.)).overflow_y_scroll().track_scroll(&self.scroll).children(rows))
                    .vertical_scrollbar(&self.scroll),
            )
    }
}

/// File Structure (Ctrl+F12): the declarations, indented, with IntelliJ's
/// gear (By Visibility, Alphabetically, Narrow down on typing).
pub fn pick_structure(
    title: impl Into<gpui_kit::SharedString>,
    items: Vec<FoundItem>,
    indents: Vec<usize>,
    nodes: Vec<structure_order::Node>,
    on_pick: Rc<dyn Fn(Target, &mut Window, &mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    let picker = Picker { title: title.into(), items, indents, locations: Vec::new(), rich: Vec::new(), on_find: None, filterable: true, width: 560., at: None, selected: 0, empty: Vec::new(), structure: Some(nodes) };
    open_picker(picker, on_pick, window, cx);
}

/// A structure view's visibility icon (IntelliJ's `PlatformIcons.Public`,
/// `Protected`, `Local`, `Private`).
pub fn visibility_icon(v: structure_order::Visibility) -> Icon {
    use structure_order::Visibility;
    match v {
        Visibility::Public => icons::VISIBILITY_PUBLIC,
        Visibility::Protected => icons::VISIBILITY_PROTECTED,
        Visibility::Package => icons::VISIBILITY_PACKAGE,
        Visibility::Private => icons::VISIBILITY_PRIVATE,
    }
    .into()
}

/// File Structure's gear (`FileStructurePopup.createSettingsButton`): the
/// sorters, then Narrow down on typing; the choices stick.
fn structure_gear(view: Entity<ListPicker>) -> impl IntoElement {
    common::tool_button("structure-settings", icons::SETTINGS, "Settings").dropdown_menu(move |menu, _, cx| {
        let d = crate::settings::Settings::get(cx).diff.clone();
        let toggle = |label: &'static str, on: bool, set: fn(&mut crate::settings::Settings, bool), view: Entity<ListPicker>| {
            PopupMenuItem::new(label).checked(on).on_click(move |_, window, cx| {
                crate::settings::Settings::update(cx, |s| set(s, !on));
                view.update(cx, |this, cx| this.reorder(cx));
                if let Some(input) = view.read(cx).input.clone() {
                    crate::ui::dialogs::focus_input(&input, window, cx);
                }
            })
        };
        menu.item(toggle("By Visibility", d.structure_by_visibility, |s, v| s.diff.structure_by_visibility = v, view.clone()))
            .item(toggle("Alphabetically", d.structure_alphabetically, |s, v| s.diff.structure_alphabetically = v, view.clone()))
            .separator()
            .item(toggle("Narrow down on typing", d.structure_narrow_down, |s, v| s.diff.structure_narrow_down = v, view.clone()))
    })
}

/// A filterable list dialog, showing `empty` (one entry per line) when there
/// are no items, as IntelliJ's Bookmarks popup does.
pub fn pick_from_list_or_empty(
    title: &'static str,
    items: Vec<FoundItem>,
    empty: Vec<gpui_kit::SharedString>,
    on_pick: Rc<dyn Fn(Target, &mut Window, &mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    let n = items.len();
    let picker = Picker { title: title.into(), items, indents: vec![0; n], locations: Vec::new(), rich: Vec::new(), on_find: None, filterable: true, width: 560., at: None, selected: 0, empty, structure: None };
    open_picker(picker, on_pick, window, cx);
}

/// What a list popup shows.
struct Picker {
    title: gpui_kit::SharedString,
    items: Vec<FoundItem>,
    indents: Vec<usize>,
    locations: Vec<String>,
    rich: Vec<SymbolRow>,
    /// The title bar's "Open in Find Tool Window", which replaces the close button.
    on_find: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    filterable: bool,
    width: f32,
    at: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// The row selected when the popup opens.
    selected: usize,
    empty: Vec<gpui_kit::SharedString>,
    structure: Option<Vec<structure_order::Node>>,
}

fn open_picker(picker: Picker, on_pick: Rc<dyn Fn(Target, &mut Window, &mut App)>, window: &mut Window, cx: &mut App) {
    let Picker { title, items, indents, locations, rich, on_find, filterable, width, at, selected, empty, structure } = picker;
    let view = cx.new(|cx| {
        let mut subscriptions = Vec::new();
        let input = filterable.then(|| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type to filter"));
            subscriptions.push(cx.subscribe_in(&input, window, |this: &mut ListPicker, _, event: &InputEvent, _, cx| {
                if let InputEvent::Change = event {
                    this.filter(cx)
                }
            }));
            input
        });
        let order: Vec<usize> = (0..items.len()).collect();
        let mut picker = ListPicker {
            items,
            shown: order.clone(),
            input,
            focus: cx.focus_handle(),
            selected,
            on_pick,
            indents,
            locations,
            rich,
            empty,
            order,
            structure,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        picker.reorder(cx);
        picker.selected = selected.min(picker.shown.len().saturating_sub(1));
        picker
    });
    // Enter reaches the dialog as its Confirm: open the selected row (the
    // pick closes the dialog itself, before the target opens and takes focus).
    let (confirm, shown) = (view.clone(), view.clone());
    window.open_dialog(cx, move |dialog, _, _| {
        let confirm = confirm.clone();
        let dialog = match on_find.clone() {
            // IntelliJ's implementation chooser: a centered bold title, and
            // "Open in Find Tool Window" where the close button would be.
            Some(on_find) => dialog.close_button(false).title(
                h_flex()
                    .w_full()
                    .relative()
                    .justify_center()
                    .child(div().text_sm().font_weight(gpui_kit::FontWeight::BOLD).child(title.clone()))
                    .child(
                        div().absolute().right_0().child(common::tool_button("open-in-find", icons::OPEN_IN_TOOL_WINDOW, "Open in Find Tool Window").on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            on_find(window, cx);
                        })),
                    ),
            ),
            None => dialog.title(title.clone()),
        };
        let dialog = dialog.w(px(width)).child(shown.clone()).on_ok(move |_, window, cx| {
            confirm.update(cx, |this, cx| this.pick(this.selected, window, cx));
            false
        });
        // At the mouse (Ctrl+click) or the caret, as IntelliJ's popups.
        match at {
            Some(at) => dialog.position(at).dim(false),
            None => dialog,
        }
    });
    let (input, focus) = { let v = view.read(cx); (v.input.clone(), v.focus.clone()) };
    match input {
        Some(input) => crate::ui::dialogs::focus_input(&input, window, cx),
        None => window.defer(cx, move |window, cx| window.focus(&focus, cx)),
    }
}
