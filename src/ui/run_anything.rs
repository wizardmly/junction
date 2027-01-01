//! The Run Anything popup (double Ctrl), as IntelliJ's
//! `RunAnythingPopupUI`: nothing is selected while typing, Enter runs the
//! text in the field, and the arrows put an item's command there.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::{
    Icon, Sizable as _, h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::{
    AppContext as _, ClickEvent, Context, Entity, EventEmitter, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::domain::run_anything::{self, Item, Kind, Sources};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;
use crate::ui::common;

const ROW: f32 = 24.;

pub enum RunAnythingEvent {
    Close,
    FocusLost,
    /// Runs `command`; with Shift held, under the debugger.
    Run { command: String, debug: bool },
    /// Shift+Backspace on a recent command.
    Forget(String),
}

#[derive(Clone)]
enum Row {
    Title(&'static str),
    Item(Item),
    More(&'static str),
}

pub struct RunAnything {
    input: Entity<InputState>,
    sources: Sources,
    /// Groups "load more…" opened.
    expanded: HashSet<&'static str>,
    rows: Vec<Row>,
    selected: Option<usize>,
    /// What was typed, while a selected item's command fills the field.
    typed: String,
    /// Shift is held: the title says Debug.
    shift: bool,
    scroll: gpui_kit::UniformListScrollHandle,
    focus: gpui_kit::FocusHandle,
    drag: gpui_kit::component::dialog::DialogDrag,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<RunAnythingEvent> for RunAnything {}

impl RunAnything {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Run command or configuration"));
        let mut subscriptions = vec![cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.typed = input.read(cx).value().to_string();
                this.expanded.clear();
                this.rebuild(cx);
            }
        })];
        let weak = cx.entity().downgrade();
        subscriptions.push(cx.intercept_keystrokes(move |event, window, cx| {
            let Some(this) = weak.upgrade() else { return };
            let input = this.read(cx).input.clone();
            if !gpui_kit::Focusable::focus_handle(input.read(cx), cx).contains_focused(window, cx) {
                return;
            }
            if this.update(cx, |this, cx| this.on_key(&event.keystroke, window, cx)) {
                cx.stop_propagation();
            }
        }));
        let focus = cx.focus_handle();
        subscriptions.push(cx.on_focus_out(&focus, window, |_, _, _, cx| cx.emit(RunAnythingEvent::FocusLost)));
        Self {
            input,
            sources: Sources::default(),
            expanded: HashSet::new(),
            rows: Vec::new(),
            selected: None,
            typed: String::new(),
            shift: false,
            scroll: Default::default(),
            focus,
            drag: Default::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Opens empty, on what can be run now.
    pub fn show(&mut self, sources: Sources, window: &mut Window, cx: &mut Context<Self>) {
        self.sources = sources;
        self.typed.clear();
        self.expanded.clear();
        self.shift = false;
        self.input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.rebuild(cx);
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.rows.clear();
        self.selected = None;
        for group in run_anything::groups(&self.typed, &self.sources) {
            self.rows.push(Row::Title(group.title));
            let shown = if self.expanded.contains(group.title) { group.items.len() } else { group.shown };
            let more = group.items.len() > shown;
            self.rows.extend(group.items.into_iter().take(shown).map(Row::Item));
            if more {
                self.rows.push(Row::More(group.title));
            }
        }
        cx.notify();
    }

    fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        // A programmatic change sends no `InputEvent::Change`.
        self.input.update(cx, |s, cx| s.set_value(text, window, cx));
    }

    /// Selects a row, its command in the field; none brings back what was
    /// typed.
    fn select(&mut self, row: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = row;
        let text = match row.and_then(|i| self.rows.get(i)) {
            Some(Row::Item(item)) if item.kind != Kind::Help => item.command.clone(),
            _ => self.typed.clone(),
        };
        self.set_text(text, window, cx);
        if let Some(row) = row {
            // The first item of a group brings its title into view.
            let top = if row > 0 && matches!(self.rows.get(row - 1), Some(Row::Title(_))) { row - 1 } else { row };
            self.scroll.scroll_to_item(top, gpui_kit::ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn selectable(&self) -> Vec<usize> {
        (0..self.rows.len()).filter(|i| !matches!(self.rows[*i], Row::Title(_))).collect()
    }

    fn step(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.selectable();
        if rows.is_empty() {
            return;
        }
        let next = match self.selected.and_then(|s| rows.iter().position(|r| *r == s)) {
            Some(i) => (i as isize + delta).rem_euclid(rows.len() as isize) as usize,
            None if delta > 0 => 0,
            None => rows.len() - 1,
        };
        self.select(Some(rows[next]), window, cx);
    }

    /// Tab / Shift+Tab: the next or previous group's first item.
    fn jump(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let firsts: Vec<usize> = (1..self.rows.len()).filter(|i| matches!(self.rows[i - 1], Row::Title(_))).collect();
        let next = match self.selected {
            Some(s) if forward => firsts.iter().find(|f| **f > s).or(firsts.first()),
            Some(s) => firsts.iter().rev().find(|f| **f < s).or(firsts.last()),
            None if forward => firsts.first(),
            None => firsts.last(),
        };
        if let Some(next) = next.copied() {
            self.select(Some(next), window, cx);
        }
    }

    fn execute(&mut self, debug: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.selected.and_then(|i| self.rows.get(i)).cloned() {
            Some(Row::More(title)) => {
                let row = self.selected;
                self.expanded.insert(title);
                self.rebuild(cx);
                // The first of the items it added.
                self.select(row, window, cx);
            }
            Some(Row::Item(item)) if item.kind == Kind::Help => {
                self.typed = run_anything::help_prefix(&item.command).to_owned();
                self.set_text(self.typed.clone(), window, cx);
                self.rebuild(cx);
            }
            _ => {
                let command = self.input.read(cx).value().trim().to_owned();
                if !command.is_empty() && !command.starts_with('?') {
                    cx.emit(RunAnythingEvent::Close);
                    cx.emit(RunAnythingEvent::Run { command, debug });
                }
            }
        }
    }

    /// Shift+Backspace: drops the selected recent command.
    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(row) = self.selected else { return false };
        let recent = self.rows[..row].iter().rev().find_map(|r| match r {
            Row::Title(title) => Some(*title == "Recent"),
            _ => None,
        });
        let Some(Row::Item(item)) = self.rows.get(row) else { return false };
        if recent != Some(true) {
            return false;
        }
        let command = item.command.clone();
        self.sources.history.retain(|c| *c != command);
        cx.emit(RunAnythingEvent::Forget(command));
        self.rebuild(cx);
        let rows = self.selectable();
        let next = rows.iter().find(|r| **r >= row).or(rows.last()).copied();
        self.select(next, window, cx);
        true
    }

    fn on_key(&mut self, k: &gpui_kit::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let m = &k.modifiers;
        let ctrl = m.control || m.platform;
        match (k.key.as_str(), m.alt, ctrl, m.shift) {
            ("escape", false, false, false) => cx.emit(RunAnythingEvent::Close),
            ("down", false, false, false) => self.step(1, window, cx),
            ("up", false, false, false) => self.step(-1, window, cx),
            ("enter", _, _, shift) => self.execute(shift, window, cx),
            ("tab", false, false, shift) => self.jump(!shift, window, cx),
            ("backspace", false, false, true) => return self.forget(window, cx),
            _ => return false,
        }
        true
    }

    fn click(&mut self, row: usize, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let once = matches!(self.rows.get(row), Some(Row::More(_))) || matches!(self.rows.get(row), Some(Row::Item(i)) if i.kind == Kind::Help);
        self.select(Some(row), window, cx);
        if once || event.click_count() == 2 {
            self.execute(event.modifiers().shift, window, cx);
        }
    }
}

fn icon_of(kind: Kind) -> icons::AsIcon {
    match kind {
        Kind::Configuration => icons::MODULE_ANDROID,
        Kind::Project => icons::FOLDER,
        Kind::Gradle => icons::GRADLE,
        Kind::Program | Kind::Help => icons::TW_TERMINAL,
    }
}

impl Render for RunAnything {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let rows = Rc::new(self.rows.clone());
        let selected = self.selected;
        let empty = self.input.read(cx).value().is_empty();
        let list = uniform_list(
            "run-anything-results",
            rows.len(),
            cx.processor(move |_, range: Range<usize>, _, cx| {
                let palette = cx.palette().clone();
                range
                    .map(|ix| {
                        let base = h_flex().id(ix).w_full().h(px(ROW)).px_3().gap_2().text_sm();
                        let item = |base: gpui_kit::Stateful<gpui_kit::Div>| {
                            base.cursor_pointer()
                                .when(Some(ix) == selected, |el| el.bg(palette.selection))
                                .when(Some(ix) != selected, |el| el.hover(|el| el.bg(palette.hover)))
                                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.click(ix, event, window, cx)))
                        };
                        match &rows[ix] {
                            Row::Title(title) => base
                                .text_xs()
                                .text_color(palette.text_secondary)
                                .child(*title)
                                .child(div().flex_1().h(px(1.)).bg(palette.border)),
                            Row::Item(entry) => item(base)
                                .child(common::icon(icon_of(entry.kind)).text_color(palette.text_secondary))
                                .child(div().whitespace_nowrap().child(entry.command.clone()))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_right()
                                        .text_xs()
                                        .text_color(palette.text_secondary)
                                        .child(entry.description.clone()),
                                ),
                            Row::More(_) => item(base).child(div().pl(px(24.)).text_xs().text_color(palette.link).child("load more…")),
                        }
                        .into_any_element()
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let height = (self.rows.len() as f32 * ROW).min(ROW * 16.);
        let drag = self.drag.clone();
        v_flex()
            .id("run-anything")
            .key_context("RunAnything")
            .track_focus(&self.focus)
            .on_modifiers_changed(cx.listener(|this, event: &gpui_kit::ModifiersChangedEvent, _, cx| {
                if this.shift != event.modifiers.shift {
                    this.shift = event.modifiers.shift;
                    cx.notify();
                }
            }))
            .relative()
            .left(drag.offset().x)
            .top(drag.offset().y)
            .child(drag.tracker())
            .w(px(640.))
            .bg(gpui_kit::Hsla { a: 1.0, ..palette.panel })
            .border_1()
            .border_color(palette.border)
            .rounded(px(8.))
            .shadow_lg()
            .overflow_hidden()
            .occlude()
            .child(
                h_flex()
                    .h(px(32.))
                    .px_3()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(if self.shift { "Debug:" } else { "Run Anything" })
                    // The empty space moves the popup.
                    .child(div().h_full().flex_1().on_mouse_down(gpui_kit::MouseButton::Left, common::drag_start(&self.drag))),
            )
            .child(
                div().px_2().pb_2().child(
                    Input::new(&self.input)
                        .prefix(Icon::new(icons::RUN).small())
                        .when(empty, |input| input.suffix(div().text_xs().text_color(palette.text_secondary).child("Type \"?\" to see all commands"))),
                ),
            )
            .when(!self.rows.is_empty(), |el| el.child(div().h(px(height)).border_t_1().border_color(palette.border).child(list)))
            .child(
                h_flex()
                    .h(px(24.))
                    .px_3()
                    .border_t_1()
                    .border_color(palette.border)
                    .text_xs()
                    .text_color(palette.text_secondary)
                    .child("Press Up or Down to navigate through the suggestion list"),
            )
    }
}
