//! Settings › Keymap, as IntelliJ's `KeymapPanel`: the keymap combo box with
//! its gear menu (Duplicate, Rename, Restore Defaults, Delete), the action
//! tree (Editor Actions, Main Menu, Tool Windows…), search by name or by
//! shortcut, and editing shortcuts and abbreviations on an action.
//! Changing a bundled keymap makes a copy first ("Windows copy"), as
//! `KeymapSchemeManager.getMutableKeymap` does. Nothing takes effect before
//! Apply / OK.

use std::collections::{BTreeMap, HashSet};

use gpui_kit::component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::domain::keymap::KeymapSettings;
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common::tool_button;
use crate::ui::keymap::{self, ENTRIES, Entry, Keymap, ROOTS};

/// What the name field is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Naming {
    Duplicate,
    Rename,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Recording {
    /// The "Find Actions by Shortcut" filter.
    Filter,
    First,
    Second,
}

/// IntelliJ's `KeyboardShortcutDialog`: the strokes, and the actions that
/// already use them.
struct ShortcutDialog {
    entry: usize,
    first: Option<String>,
    second: Option<String>,
    use_second: bool,
    /// OK pressed with conflicts: Remove / Leave / Cancel.
    confirming: bool,
}

pub struct KeymapPage {
    /// The keymaps as edited (applied on Apply / OK).
    draft: KeymapSettings,
    /// The keymap shown, which becomes the active one.
    selected: String,
    expanded: HashSet<String>,
    search: Entity<InputState>,
    by_shortcut: Option<String>,
    row: Option<usize>,
    naming: Option<(Naming, Entity<InputState>)>,
    dialog: Option<ShortcutDialog>,
    recording: Option<Recording>,
    intercept: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl KeymapPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search actions"));
        let subscription = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let keymap = cx.global::<Keymap>();
        Self {
            draft: keymap.settings().clone(),
            selected: keymap.active().to_owned(),
            expanded: HashSet::new(),
            search,
            by_shortcut: None,
            row: None,
            naming: None,
            dialog: None,
            recording: None,
            intercept: None,
            _subscriptions: vec![subscription],
        }
    }

    /// Whether Apply would change the keymaps or the active one.
    pub fn modified(&self, cx: &App) -> bool {
        let keymap = cx.global::<Keymap>();
        let mut settings = self.draft.clone();
        settings.active = keymap.settings().active.clone();
        self.selected != keymap.active() || settings != *keymap.settings()
    }

    /// Applies the keymaps and makes the shown one active.
    pub fn apply(&mut self, cx: &mut Context<Self>) {
        let mut settings = self.draft.clone();
        let default = cx.global::<Keymap>().default_keymap();
        settings.active = if self.selected == default { String::new() } else { self.selected.clone() };
        keymap::apply(settings.clone(), true, cx);
        self.draft = settings;
        cx.notify();
    }

    fn shortcuts(&self, entry: &Entry, cx: &App) -> Vec<String> {
        cx.global::<Keymap>().resolve(&self.draft, &self.selected, entry)
    }

    /// Shortcuts differ from the parent keymap's (IntelliJ shows these in blue).
    fn changed(&self, entry: &Entry, cx: &App) -> bool {
        self.draft.user(&self.selected).is_some_and(|u| u.overrides.contains_key(entry.key())) && {
            let keymap = cx.global::<Keymap>();
            keymap.resolve(&self.draft, &self.selected, entry) != keymap.inherited(&self.draft, &self.selected, entry)
        }
    }

    /// The keymap to change: the shown one, or first a copy of it when it
    /// is bundled ("Windows copy").
    fn editable(&mut self, cx: &App) -> String {
        if self.draft.user(&self.selected).is_none() {
            let name = self.draft.copy_name(&cx.global::<Keymap>().display_name(&self.selected));
            self.draft.duplicate(&self.selected, name.clone());
            self.selected = name;
        }
        self.selected.clone()
    }

    fn set_shortcuts(&mut self, ix: usize, keys: Vec<String>, cx: &App) {
        let entry = &ENTRIES[ix];
        let name = self.editable(cx);
        if let Some(user) = self.draft.user_mut(&name) {
            user.overrides.insert(entry.key().to_owned(), keys);
        }
    }

    fn remove_shortcut(&mut self, ix: usize, keys: &str, cx: &mut Context<Self>) {
        let left: Vec<String> = self.shortcuts(&ENTRIES[ix], cx).into_iter().filter(|k| k != keys).collect();
        self.set_shortcuts(ix, left, cx);
        cx.notify();
    }

    fn reset_shortcuts(&mut self, ix: usize, cx: &mut Context<Self>) {
        let key = ENTRIES[ix].key();
        if let Some(user) = self.draft.user_mut(&self.selected.clone()) {
            user.overrides.remove(key);
        }
        cx.notify();
    }

    fn can_reset(&self, ix: usize) -> bool {
        self.draft.user(&self.selected).is_some_and(|u| u.overrides.contains_key(ENTRIES[ix].key()))
    }

    // The gear menu.

    fn start_naming(&mut self, naming: Naming, window: &mut Window, cx: &mut Context<Self>) {
        let keymap = cx.global::<Keymap>();
        let value = match naming {
            Naming::Duplicate => self.draft.copy_name(&keymap.display_name(&self.selected)),
            Naming::Rename => self.selected.clone(),
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.finish_naming(window, cx),
            InputEvent::Blur => this.finish_naming(window, cx),
            _ => {}
        });
        input.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self._subscriptions.push(subscription);
        self.naming = Some((naming, input));
        cx.notify();
    }

    fn finish_naming(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some((naming, input)) = self.naming.take() else { return };
        let name = input.read(cx).value().trim().to_owned();
        let keymap = cx.global::<Keymap>();
        let taken = keymap.bundled().contains(&name) || self.draft.user(&name).is_some() || keymap.names(&self.draft).iter().any(|n| keymap.display_name(n) == name);
        if !name.is_empty() && !taken {
            match naming {
                Naming::Duplicate => {
                    self.draft.duplicate(&self.selected.clone(), name.clone());
                    self.selected = name;
                }
                Naming::Rename => {
                    self.draft.rename(&self.selected.clone(), &name);
                    self.selected = name;
                }
            }
        }
        cx.notify();
    }

    /// Enter in the name field: names the keymap (and Settings stays open).
    pub fn take_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let focused = self.naming.as_ref().is_some_and(|(_, input)| gpui_kit::Focusable::focus_handle(input, cx).is_focused(window));
        if focused {
            self.finish_naming(window, cx);
        }
        focused
    }

    fn restore_defaults(&mut self, cx: &mut Context<Self>) {
        if let Some(user) = self.draft.user_mut(&self.selected.clone()) {
            user.overrides.clear();
        }
        cx.notify();
    }

    fn delete_keymap(&mut self, cx: &mut Context<Self>) {
        let Some(parent) = self.draft.user(&self.selected).map(|u| u.parent.clone()) else { return };
        self.draft.delete(&self.selected.clone());
        self.selected = parent;
        cx.notify();
    }

    // Recording keystrokes.

    fn record(&mut self, what: Recording, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = Some(what);
        let entity = cx.entity().downgrade();
        self.intercept = Some(cx.intercept_keystrokes(move |event, _, cx| {
            let keystroke = event.keystroke.clone();
            // Modifiers alone wait for the key.
            if matches!(keystroke.key.as_str(), "shift" | "control" | "alt" | "platform" | "function") {
                return;
            }
            cx.stop_propagation();
            entity.update(cx, |this, cx| this.recorded(keystroke, cx)).ok();
        }));
        let _ = window;
        cx.notify();
    }

    fn recorded(&mut self, keystroke: Keystroke, cx: &mut Context<Self>) {
        let Some(what) = self.recording else { return };
        let plain = !keystroke.modifiers.control && !keystroke.modifiers.alt && !keystroke.modifiers.shift && !keystroke.modifiers.platform;
        let cancel = plain && keystroke.key == "escape";
        let keys = keystroke.unparse();
        match what {
            Recording::Filter => {
                if !cancel {
                    self.by_shortcut = Some(keys);
                }
                self.stop_recording(cx);
            }
            Recording::First | Recording::Second => {
                if cancel {
                    self.stop_recording(cx);
                    self.dialog = None;
                } else if let Some(dialog) = &mut self.dialog {
                    dialog.confirming = false;
                    if what == Recording::First {
                        dialog.first = Some(keys);
                        // Strokes go on into the second field when it is on.
                        if dialog.use_second {
                            self.recording = Some(Recording::Second);
                        }
                    } else {
                        dialog.second = Some(keys);
                    }
                }
            }
        }
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        if let Some(intercept) = self.intercept.take() {
            cx.defer(move |_| drop(intercept));
        }
    }

    fn add_abbreviation(&self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx));
        let focus = input.clone();
        let page = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let (page, value) = (page.clone(), input.clone());
            dialog
                .title("Abbreviation")
                .w(px(380.))
                .child(div().text_sm().child("Enter new abbreviation:"))
                .child(Input::new(&input))
                .on_ok(move |_, _, cx| {
                    let text = value.read(cx).value().to_string();
                    page.update(cx, |this, cx| {
                        let accepted = this.draft.add_abbreviation(ENTRIES[ix].key(), &text);
                        cx.notify();
                        accepted
                    })
                })
                .footer(crate::ui::dialogs::footer("OK"))
        });
        crate::ui::dialogs::focus_input(&focus, window, cx);
    }

    fn open_dialog(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.row = Some(ix);
        self.dialog = Some(ShortcutDialog { entry: ix, first: None, second: None, use_second: false, confirming: false });
        self.record(Recording::First, window, cx);
    }

    fn dialog_keys(&self) -> Option<String> {
        let dialog = self.dialog.as_ref()?;
        let first = dialog.first.clone()?;
        Some(match (&dialog.second, dialog.use_second) {
            (Some(second), true) => format!("{first} {second}"),
            _ => first,
        })
    }

    /// The other actions the dialog's shortcut is on (IntelliJ also counts a
    /// two-stroke shortcut that starts with it).
    fn conflicts(&self, cx: &App) -> Vec<(usize, String)> {
        let Some(keys) = self.dialog_keys() else { return Vec::new() };
        let ix = self.dialog.as_ref().map(|d| d.entry);
        ENTRIES
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != ix)
            .flat_map(|(i, e)| self.shortcuts(e, cx).into_iter().map(move |k| (i, k)))
            .filter(|(_, k)| *k == keys || k.starts_with(&format!("{keys} ")) || keys.starts_with(&format!("{k} ")))
            .collect()
    }

    fn dialog_ok(&mut self, remove_others: Option<bool>, cx: &mut Context<Self>) {
        let Some(keys) = self.dialog_keys() else { return };
        let conflicts = self.conflicts(cx);
        if !conflicts.is_empty() && remove_others.is_none() {
            if let Some(dialog) = &mut self.dialog {
                dialog.confirming = true;
            }
            cx.notify();
            return;
        }
        let Some(ix) = self.dialog.as_ref().map(|d| d.entry) else { return };
        if remove_others == Some(true) {
            for (other, k) in conflicts {
                self.remove_shortcut(other, &k, cx);
            }
        }
        let mut list = self.shortcuts(&ENTRIES[ix], cx);
        if !list.contains(&keys) {
            list.push(keys);
        }
        self.set_shortcuts(ix, list, cx);
        self.close_dialog(cx);
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.stop_recording(cx);
        cx.notify();
    }

    fn filter(&self, cx: &App) -> (String, Option<String>) {
        (self.search.read(cx).value().trim().to_lowercase(), self.by_shortcut.clone())
    }

    fn matches(&self, entry: &Entry, filter: &(String, Option<String>), cx: &App) -> bool {
        let (text, keys) = filter;
        if !text.is_empty() && !entry.name.to_lowercase().contains(text.as_str())
            && !self.draft.abbreviations(entry.key()).iter().any(|a| a.to_lowercase().contains(text.as_str())) {
            return false;
        }
        match keys {
            Some(keys) => self.shortcuts(entry, cx).iter().any(|k| k == keys || k.starts_with(&format!("{keys} "))),
            None => true,
        }
    }
}

/// The tree's folders and actions, in order.
enum Node {
    Folder { path: String, name: String, depth: usize, empty: bool },
    Action { ix: usize, depth: usize },
}

/// Every folder an entry sits in, in tree order (a folder's own actions
/// before its subfolders, as the entries list them).
fn tree(shown: &[usize], expanded: &HashSet<String>, filtering: bool) -> Vec<Node> {
    let mut nodes = Vec::new();
    for root in ROOTS {
        let under: Vec<usize> = shown.iter().copied().filter(|&i| ENTRIES[i].group == *root || ENTRIES[i].group.starts_with(&format!("{root}/"))).collect();
        // IntelliJ keeps its empty folders; a search hides them.
        if under.is_empty() && filtering {
            continue;
        }
        walk(root, root, 0, &under, expanded, filtering, &mut nodes);
    }
    nodes
}

fn walk(path: &str, name: &str, depth: usize, under: &[usize], expanded: &HashSet<String>, filtering: bool, nodes: &mut Vec<Node>) {
    nodes.push(Node::Folder { path: path.to_owned(), name: name.to_owned(), depth, empty: under.is_empty() });
    if !(filtering || expanded.contains(path)) {
        return;
    }
    // Subfolders in the order their first entry comes.
    let mut subfolders: Vec<&str> = Vec::new();
    for &i in under {
        let group = ENTRIES[i].group;
        if group == path {
            nodes.push(Node::Action { ix: i, depth: depth + 1 });
        } else if let Some(rest) = group.strip_prefix(&format!("{path}/")) {
            let child = rest.split('/').next().unwrap_or(rest);
            if !subfolders.contains(&child) {
                subfolders.push(child);
            }
        }
    }
    for child in subfolders {
        let child_path = format!("{path}/{child}");
        let inner: Vec<usize> = under.iter().copied().filter(|&i| ENTRIES[i].group == child_path || ENTRIES[i].group.starts_with(&format!("{child_path}/"))).collect();
        walk(&child_path, child, depth + 1, &inner, expanded, filtering, nodes);
    }
}

impl KeymapPage {
    fn render_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity();
        let keymap = cx.global::<Keymap>();
        let names = keymap.names(&self.draft);
        let labels: Vec<(String, String)> = names.iter().map(|n| (n.clone(), keymap.display_name(n))).collect();
        let chosen = self.selected.clone();
        let current = keymap.display_name(&self.selected);
        let user = self.draft.user(&self.selected).is_some();
        let modified = self.draft.user(&self.selected).is_some_and(|u| !u.overrides.is_empty());
        let combo: AnyElement = match &self.naming {
            Some((_, input)) => div().w(px(260.)).child(Input::new(input).small()).into_any_element(),
            None => {
                let pick = entity.clone();
                Button::new("keymap-scheme")
                    .outline()
                    .small()
                    .w(px(260.))
                    .label(current)
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        // A combo box's popup is at least as wide as it.
                        menu = menu.min_w(px(260.));
                        for (name, label) in labels.iter() {
                            let (pick, name) = (pick.clone(), name.clone());
                            menu = menu.item(PopupMenuItem::new(label.clone()).checked(*name == chosen).on_click(move |_, _, cx| {
                                pick.update(cx, |this, cx| {
                                    this.selected = name.clone();
                                    cx.notify();
                                })
                            }));
                        }
                        menu
                    })
                    .into_any_element()
            }
        };
        let gear = {
            let (dup, ren, res, del) = (entity.clone(), entity.clone(), entity.clone(), entity.clone());
            Button::new("keymap-gear").ghost().small().icon(icons::SETTINGS).tooltip("Show Scheme Actions").dropdown_menu(move |menu, _, _| {
                let (dup, ren, res, del) = (dup.clone(), ren.clone(), res.clone(), del.clone());
                menu.item(PopupMenuItem::new("Duplicate…").on_click(move |_, window, cx| dup.update(cx, |this, cx| this.start_naming(Naming::Duplicate, window, cx))))
                    .item(PopupMenuItem::new("Rename…").disabled(!user).on_click(move |_, window, cx| ren.update(cx, |this, cx| this.start_naming(Naming::Rename, window, cx))))
                    .item(PopupMenuItem::new("Restore Defaults").disabled(!modified).on_click(move |_, _, cx| res.update(cx, |this, cx| this.restore_defaults(cx))))
                    .item(PopupMenuItem::new("Delete…").disabled(!user).on_click(move |_, _, cx| del.update(cx, |this, cx| this.delete_keymap(cx))))
            })
        };
        v_flex()
            .gap_1()
            .child(h_flex().gap_2().items_center().child(combo).child(gear))
            .into_any_element()
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = cx.palette().clone();
        let filter_label = self.by_shortcut.as_deref().map(keymap::display);
        let recording_filter = self.recording == Some(Recording::Filter);
        h_flex()
            .gap_1()
            .items_center()
            .pb_1()
            .border_b_1()
            .border_color(palette.border)
            .child(tool_button("keymap-expand", icons::EXPAND_ALL, "Expand All").on_click(cx.listener(|this, _, _, cx| {
                for e in ENTRIES {
                    let mut path = String::new();
                    for part in e.group.split('/') {
                        if !path.is_empty() {
                            path.push('/');
                        }
                        path.push_str(part);
                        this.expanded.insert(path.clone());
                    }
                }
                cx.notify();
            })))
            .child(tool_button("keymap-collapse", icons::COLLAPSE_ALL, "Collapse All").on_click(cx.listener(|this, _, _, cx| {
                this.expanded.clear();
                cx.notify();
            })))
            .child(tool_button("keymap-edit", icons::EDIT, "Edit Shortcuts").disabled(self.row.is_none()).on_click(cx.listener(|this, _, window, cx| {
                if let Some(ix) = this.row {
                    this.open_dialog(ix, window, cx);
                }
            })))
            .child(div().flex_1())
            .child(div().w(px(260.)).child(Input::new(&self.search).small().prefix(Icon::new(icons::SEARCH).small()).cleanable(true)))
            .when(recording_filter || filter_label.is_some(), |el| {
                el.child(
                    h_flex()
                        .gap_1()
                        .px_2()
                        .h(px(22.))
                        .items_center()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(palette.border)
                        .text_xs()
                        .child(if recording_filter { "Press a shortcut…".to_owned() } else { filter_label.clone().unwrap_or_default() })
                        .child(Button::new("keymap-filter-clear").ghost().xsmall().icon(icons::CLOSE_SMALL).on_click(cx.listener(|this, _, _, cx| {
                            this.by_shortcut = None;
                            this.stop_recording(cx);
                            cx.notify();
                        }))),
                )
            })
            .child(tool_button("keymap-find-shortcut", icons::FILTER, "Find Actions by Shortcut").on_click(cx.listener(|this, _, window, cx| {
                this.by_shortcut = None;
                this.record(Recording::Filter, window, cx);
            })))
            .into_any_element()
    }

    fn render_tree(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = cx.palette().clone();
        let filter = self.filter(cx);
        let filtering = !filter.0.is_empty() || filter.1.is_some();
        let shown: Vec<usize> = (0..ENTRIES.len()).filter(|&i| self.matches(&ENTRIES[i], &filter, cx)).collect();
        let mut list = v_flex().id("keymap-tree").flex_1().min_h(px(200.)).overflow_y_scroll().py_1();
        for (n, node) in tree(&shown, &self.expanded, filtering).into_iter().enumerate() {
            match node {
                Node::Folder { path, name, depth, empty } => {
                    let open = filtering || self.expanded.contains(&path);
                    let toggle = path.clone();
                    list = list.child(
                        h_flex()
                            .id(("keymap-folder", n))
                            .h(px(24.))
                            .pl(px(4. + depth as f32 * 18.))
                            .gap_1()
                            .items_center()
                            .text_sm()
                            .rounded(px(3.))
                            .hover(|s| s.bg(palette.hover))
                            .child(div().w(px(16.)).when(!empty, |el| el.child(Icon::new(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }).small().text_color(palette.text_secondary))))
                            .child(Icon::new(icons::FOLDER).small().text_color(palette.text_secondary))
                            .child(name)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !empty && !this.expanded.remove(&toggle) {
                                    this.expanded.insert(toggle.clone());
                                }
                                cx.notify();
                            })),
                    );
                }
                Node::Action { ix, depth } => list = list.child(self.render_action(ix, depth, cx)),
            }
        }
        div().flex_1().min_h(px(200.)).border_1().border_color(palette.border).rounded(px(4.)).flex().flex_col().child(list).into_any_element()
    }

    fn render_action(&self, ix: usize, depth: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = cx.palette().clone();
        let entry = &ENTRIES[ix];
        let keys = self.shortcuts(entry, cx);
        let changed = self.changed(entry, cx);
        let selected = self.row == Some(ix);
        let entity = cx.entity();
        let can_reset = self.can_reset(ix);
        let menu_keys = keys.clone();
        let abbreviations = self.draft.abbreviations(entry.key()).to_vec();
        h_flex()
            .id(("keymap-action", ix))
            .h(px(24.))
            .pl(px(4. + depth as f32 * 18. + 20.))
            .pr_2()
            .gap_2()
            .items_center()
            .text_sm()
            .rounded(px(3.))
            .when(selected, |el| el.bg(palette.selection))
            .when(!selected, |el| el.hover(|s| s.bg(palette.hover)))
            .child(div().text_color(if changed { palette.link } else { palette.text }).child(entry.name))
            .children(keys.iter().map(|k| {
                div().px_1().rounded(px(3.)).border_1().border_color(palette.border).text_xs().text_color(palette.text_secondary).child(keymap::display(k))
            }))
            .children(abbreviations.iter().map(|name| div().text_xs().text_color(palette.text_secondary).child(name.clone())))
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener(move |this, _, _, cx| {
                    this.row = Some(ix);
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.row = Some(ix);
                if e.click_count() == 2 {
                    this.open_dialog(ix, window, cx);
                }
                cx.notify();
            }))
            .context_menu(move |mut menu, _, _| {
                let add = entity.clone();
                menu = menu.item(PopupMenuItem::new("Add Keyboard Shortcut").on_click(move |_, window, cx| add.update(cx, |this, cx| this.open_dialog(ix, window, cx))));
                let add = entity.clone();
                menu = menu.item(PopupMenuItem::new("Add Abbreviation").on_click(move |_, window, cx| add.update(cx, |this, cx| this.add_abbreviation(ix, window, cx))));
                if !menu_keys.is_empty() || !abbreviations.is_empty() {
                    menu = menu.separator();
                }
                for k in menu_keys.iter() {
                    let (remove, k) = (entity.clone(), k.clone());
                    menu = menu.item(PopupMenuItem::new(format!("Remove {}", keymap::display(&k))).on_click(move |_, _, cx| remove.update(cx, |this, cx| this.remove_shortcut(ix, &k, cx))));
                }
                for name in &abbreviations {
                    let (remove, name) = (entity.clone(), name.clone());
                    menu = menu.item(PopupMenuItem::new(format!("Remove Abbreviation {name}")).on_click(move |_, _, cx| {
                        remove.update(cx, |this, cx| {
                            this.draft.remove_abbreviation(ENTRIES[ix].key(), &name);
                            cx.notify();
                        })
                    }));
                }
                let reset = entity.clone();
                menu.separator().item(PopupMenuItem::new("Reset Shortcuts").disabled(!can_reset).on_click(move |_, _, cx| reset.update(cx, |this, cx| this.reset_shortcuts(ix, cx))))
            })
            .into_any_element()
    }

    fn render_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        let palette = cx.palette().clone();
        let entry = &ENTRIES[dialog.entry];
        let conflicts = self.conflicts(cx);
        let field = |id: &'static str, value: &Option<String>, active: bool, disabled: bool| {
            div()
                .id(id)
                .h(px(26.))
                .px_2()
                .flex()
                .items_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if active { palette.link } else { palette.border })
                .text_sm()
                .when(disabled, |el| el.opacity(0.5))
                .child(value.as_deref().map(keymap::display).unwrap_or_else(|| if active { "Press keys…".to_owned() } else { String::new() }))
        };
        let recording = self.recording;
        let mut groups: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
        for (i, k) in &conflicts {
            groups.entry(keymap::display(k)).or_default().push(ENTRIES[*i].name);
        }
        let conflict_text: Vec<String> = groups.into_iter().map(|(k, names)| format!("{k}: {}", names.join(", "))).collect();
        let use_second = dialog.use_second;
        let ok_enabled = dialog.first.is_some() && (!use_second || dialog.second.is_some());
        let body = v_flex()
            .w(px(420.))
            .p_3()
            .gap_2()
            .rounded(px(6.))
            .border_1()
            .border_color(palette.border)
            .bg(gpui_kit::Hsla { a: 1.0, ..palette.window })
            .shadow_lg()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(format!("Keyboard Shortcut — {}", entry.name)))
            .child(div().text_xs().child("First stroke:"))
            .child(field("keymap-first", &dialog.first, recording == Some(Recording::First), false).on_click(cx.listener(|this, _, window, cx| this.record(Recording::First, window, cx))))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .text_xs()
                    .child(
                        gpui_kit::component::checkbox::Checkbox::new("keymap-second-on").label("Second stroke:").checked(use_second).on_click(cx.listener(|this, v: &bool, window, cx| {
                            if let Some(d) = &mut this.dialog {
                                d.use_second = *v;
                                d.confirming = false;
                            }
                            if *v {
                                this.record(Recording::Second, window, cx);
                            }
                            cx.notify();
                        })),
                    ),
            )
            .child(field("keymap-second", &dialog.second, recording == Some(Recording::Second), !use_second).on_click(cx.listener(|this, _, window, cx| {
                if this.dialog.as_ref().is_some_and(|d| d.use_second) {
                    this.record(Recording::Second, window, cx);
                }
            })))
            .child(
                v_flex()
                    .gap_px()
                    .text_xs()
                    .child(div().text_color(palette.text_secondary).child("Conflicts:"))
                    .when(conflict_text.is_empty(), |el| el.child(div().text_color(palette.text_secondary).child("No conflicts")))
                    .children(conflict_text.into_iter().map(|t| div().text_color(palette.status_conflict).child(t))),
            )
            .child(if dialog.confirming {
                v_flex()
                    .gap_2()
                    .child(div().text_xs().child("The shortcut is already assigned to other actions. Do you want to remove other assignments?"))
                    .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(Button::new("keymap-conflict-remove").small().primary().label("Remove").on_click(cx.listener(|this, _, _, cx| this.dialog_ok(Some(true), cx))))
                    .child(Button::new("keymap-conflict-leave").small().outline().label("Leave").on_click(cx.listener(|this, _, _, cx| this.dialog_ok(Some(false), cx))))
                    .child(Button::new("keymap-conflict-cancel").small().outline().label("Cancel").on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx)))),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(Button::new("keymap-dialog-ok").small().primary().label("OK").disabled(!ok_enabled).on_click(cx.listener(|this, _, _, cx| this.dialog_ok(None, cx))))
                    .child(Button::new("keymap-dialog-cancel").small().outline().label("Cancel").on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))))
                    .into_any_element()
            });
        // Modal over the page: clicks outside the card do nothing.
        Some(
            div()
                .id("keymap-dialog-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(80.))
                .bg(gpui_kit::black().opacity(0.25))
                .occlude()
                .child(body)
                .into_any_element(),
        )
    }
}

impl Render for KeymapPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dialog = self.render_dialog(cx);
        v_flex()
            .relative()
            .size_full()
            .gap_2()
            .child(self.render_header(cx))
            .child(self.render_toolbar(cx))
            .child(self.render_tree(cx))
            .children(dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_tree_as_intellij() {
        let all: Vec<usize> = (0..ENTRIES.len()).collect();
        let closed = tree(&all, &HashSet::new(), false);
        // Collapsed: just the top-level folders, Android Studio's order.
        let names: Vec<&str> = closed.iter().filter_map(|n| if let Node::Folder { name, depth: 0, .. } = n { Some(name.as_str()) } else { None }).collect();
        assert_eq!(names, ROOTS);
        let open: HashSet<String> = ["Main Menu", "Main Menu/Navigate"].iter().map(|s| s.to_string()).collect();
        let nodes = tree(&all, &open, false);
        let navigate = nodes.iter().position(|n| matches!(n, Node::Folder { path, .. } if path == "Main Menu/Navigate")).unwrap();
        assert!(matches!(nodes[navigate + 1], Node::Action { depth: 2, .. }));
        // A search shows only folders with matches, opened.
        let goto: Vec<usize> = (0..ENTRIES.len()).filter(|&i| ENTRIES[i].name == "Class…").collect();
        let found = tree(&goto, &HashSet::new(), true);
        assert_eq!(found.len(), 3, "Main Menu › Navigate › Class…");
    }
}
