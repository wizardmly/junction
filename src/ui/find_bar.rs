//! IntelliJ's editor Find / Replace bar (Ctrl+F / Ctrl+R): Match Case,
//! Words and Regex toggles, "3/12" results, ↑ ↓ (also Enter / Shift+Enter,
//! F3 / Shift+F3), and in replace mode Replace, Replace All, Exclude and
//! Preserve Case. The query and its options are shared by all editors, with
//! a history of what was searched for (Alt+↓); Ctrl+Shift+Enter starts
//! another line; In Selection keeps the matches inside a selection.
//! Matches are highlighted in the editor, the current one selected.

use std::ops::Range;
use crate::ui::as_icons as icons;

use gpui_kit::component::{
    Disableable as _, Icon, Selectable as _, Sizable as _, h_flex,
    button::{Button, ButtonVariants as _},
    input::{
        EditorState, IndentInline, InputEvent, MoveDown, MoveUp, OutdentInline, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, Textarea,
        TextareaState,
    },
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, Focusable as _, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, actions, deferred, div, prelude::FluentBuilder as _, px,
};

use crate::domain::preserve_case::replace_with_case_respect;
use crate::index::text_search::{SearchContext, TextQuery, compile};
use crate::theme::ActivePalette as _;
use crate::ui::common::tool_button;

actions!(find_bar, [CloseFind, NextOccurrence, PreviousOccurrence, ReplaceOne, ToggleMatchCase, ToggleWords, ToggleRegex, NewLine, ShowSearchHistory, ToggleInSelection]);

const CONTEXT: &str = "FindBar";

pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseFind, Some(CONTEXT)),
        KeyBinding::new("enter", NextOccurrence, Some("FindBar > Input")),
        KeyBinding::new("shift-enter", PreviousOccurrence, Some("FindBar > Input")),
        KeyBinding::new("f3", NextOccurrence, Some(CONTEXT)),
        KeyBinding::new("shift-f3", PreviousOccurrence, Some(CONTEXT)),
        // IntelliJ's mnemonics: Alt+C Match Case, Alt+W Words, Alt+X Regex.
        KeyBinding::new("alt-c", ToggleMatchCase, Some(CONTEXT)),
        KeyBinding::new("alt-w", ToggleWords, Some(CONTEXT)),
        KeyBinding::new("alt-x", ToggleRegex, Some(CONTEXT)),
        KeyBinding::new("secondary-shift-enter", NewLine, Some("FindBar > Input")),
        KeyBinding::new("alt-down", ShowSearchHistory, Some("FindBar > Input")),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-e" } else { "ctrl-alt-e" }, ToggleInSelection, Some("FindBar > Input")),
    ]);
}

/// What every editor's bar shares, as IntelliJ's project-wide FindModel
/// and recent strings.
#[derive(Default)]
struct FindState {
    query: String,
    replacement: String,
    case_sensitive: bool,
    whole_words: bool,
    regex: bool,
    preserve_case: bool,
    finds: Vec<String>,
    replaces: Vec<String>,
}

impl gpui_kit::Global for FindState {}

/// `FindInProjectSettingsBase.MAX_RECENT_SIZE`.
const HISTORY_LIMIT: usize = 300;

/// Puts `text` in front of a history, once.
fn add_recent(list: &mut Vec<String>, text: String) {
    if !text.is_empty() {
        list.retain(|t| *t != text);
        list.insert(0, text);
        list.truncate(HISTORY_LIMIT);
    }
}

/// The history list shown under a search or replace field, here and in
/// Find in Files: they share the histories, as IntelliJ's
/// `FindInProjectSettings`.
pub(crate) struct History {
    pub(crate) replace: bool,
    items: Vec<String>,
    selected: usize,
}

impl History {
    /// The recent searches (or replacements), newest first; `None` when
    /// there are none yet.
    pub(crate) fn recent(replace: bool, cx: &mut gpui_kit::App) -> Option<Self> {
        let state = cx.default_global::<FindState>();
        let items = if replace { state.replaces.clone() } else { state.finds.clone() };
        (!items.is_empty()).then_some(History { replace, items, selected: 0 })
    }

    /// Adds what was searched for, and replaced with.
    pub(crate) fn add(query: String, replacement: Option<String>, cx: &mut gpui_kit::App) {
        let state = cx.default_global::<FindState>();
        add_recent(&mut state.finds, query);
        if let Some(replacement) = replacement {
            add_recent(&mut state.replaces, replacement);
        }
    }

    /// ↑ / ↓ in the list, round the ends.
    pub(crate) fn step(&mut self, delta: isize) {
        self.selected = (self.selected as isize + delta).rem_euclid(self.items.len() as isize) as usize;
    }

    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn item(&self, ix: usize) -> Option<String> {
        self.items.get(ix).cloned()
    }

    /// The list, painted over what is below its field (a `relative` parent);
    /// `pick` gets the clicked row.
    pub(crate) fn list(&self, palette: &crate::theme::Palette, pick: impl Fn(usize, &mut Window, &mut gpui_kit::App) + 'static) -> gpui_kit::Deferred {
        let pick = std::rc::Rc::new(pick);
        let rows: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .map(|(ix, item)| {
                let pick = pick.clone();
                div()
                    .id(("find-history-row", ix))
                    .px_2()
                    .py_0p5()
                    .text_sm()
                    .when(ix == self.selected, |d| d.bg(palette.selection))
                    .child(item.replace('\n', "↵ "))
                    .on_click(move |_, window, cx| pick(ix, window, cx))
            })
            .collect();
        deferred(
            div().absolute().top_full().left_0().child(
                v_flex()
                    .id("find-history")
                    .occlude()
                    .w(px(340.))
                    .max_h(px(220.))
                    .overflow_y_scroll()
                    .py_1()
                    .bg(palette.toolbar)
                    .border_1()
                    .border_color(palette.border)
                    .rounded_md()
                    .shadow_lg()
                    .children(rows),
            ),
        )
        .with_priority(crate::ui::common::POPUP_LAYER + 1)
    }
}

pub enum FindBarEvent {
    Closed,
}

impl EventEmitter<FindBarEvent> for FindBar {}

pub struct FindBar {
    editor: Entity<EditorState>,
    query: Entity<TextareaState>,
    replacement: Entity<TextareaState>,
    pub open: bool,
    read_only: bool,
    replace_mode: bool,
    case_sensitive: bool,
    whole_words: bool,
    regex: bool,
    preserve_case: bool,
    /// In Selection: only matches inside this range count.
    in_selection: Option<Range<usize>>,
    /// The selection the bar was opened over, for turning In Selection on.
    opened_over: Option<Range<usize>>,
    /// The text's length at the last search, to move the range's end.
    text_len: usize,
    history: Option<History>,
    matches: Vec<Range<usize>>,
    current: Option<usize>,
    error: Option<String>,
    highlights: Option<RangeDecorationCollection>,
    _subscriptions: Vec<Subscription>,
}

impl FindBar {
    pub fn new(editor: Entity<EditorState>, read_only: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 5).submit_on_enter(true).placeholder("Search"));
        let replacement = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 5).submit_on_enter(true).placeholder("Replace"));
        let subscriptions = vec![
            cx.subscribe(&query, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.history = None;
                    this.store(cx);
                    this.search(true, cx);
                }
            }),
            cx.subscribe(&replacement, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.history = None;
                    this.store(cx);
                }
            }),
            // Typing in the editor moves the matches with it.
            cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
                if this.open && matches!(event, InputEvent::Change) {
                    this.search(false, cx);
                }
            }),
        ];
        Self {
            editor,
            query,
            replacement,
            open: false,
            read_only,
            replace_mode: false,
            case_sensitive: false,
            whole_words: false,
            regex: false,
            preserve_case: false,
            in_selection: None,
            opened_over: None,
            text_len: 0,
            history: None,
            matches: Vec::new(),
            current: None,
            error: None,
            highlights: None,
            _subscriptions: subscriptions,
        }
    }

    /// Ctrl+F / Ctrl+R: opens with the selection, else the last query of
    /// any editor, and focuses the search field. Ctrl+R over a selection of
    /// several lines replaces inside it instead.
    pub fn show(&mut self, replace: bool, initial: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.editor.read(cx).selected_range();
        // A selection that is the current match is the bar's own.
        let own = self.open && self.current.and_then(|ix| self.matches.get(ix)).is_some_and(|m| *m == selected);
        let selected = (!selected.is_empty() && !own).then_some(selected);
        let initial = initial.filter(|t| !t.is_empty());
        let lines = initial.as_ref().is_some_and(|t| t.contains('\n'));
        self.open = true;
        self.replace_mode = replace && !self.read_only;
        self.history = None;
        self.opened_over = selected.clone().or(self.opened_over.take().filter(|_| own));
        self.in_selection = selected.filter(|_| lines && self.replace_mode);
        self.text_len = self.editor.read(cx).value().len();
        self.load(window, cx);
        if let Some(text) = initial.filter(|_| self.in_selection.is_none()) {
            self.query.update(cx, |q, cx| q.set_value(text, window, cx));
            self.store(cx);
        }
        self.query.update(cx, |q, cx| {
            q.focus(window, cx);
            q.select_all(window, cx);
        });
        self.search(true, cx);
    }

    /// F3 / Shift+F3 with the bar closed: the next match of the last query,
    /// else of `word` (the one at the caret).
    pub fn step_from_closed(&mut self, forward: bool, word: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.replace_mode = false;
        self.history = None;
        self.in_selection = None;
        self.opened_over = None;
        self.text_len = self.editor.read(cx).value().len();
        self.load(window, cx);
        let from_word = self.query.read(cx).value().is_empty();
        if let Some(word) = word.filter(|_| from_word) {
            self.query.update(cx, |q, cx| q.set_value(word, window, cx));
            self.store(cx);
        }
        let selected = self.editor.read(cx).selected_range();
        self.search(false, cx);
        let n = self.matches.len();
        self.current = (n > 0).then(|| {
            if forward {
                self.matches.iter().position(|m| m.start >= selected.end).unwrap_or(0)
            } else {
                // The word under the caret isn't the previous one.
                self.matches.iter().rposition(|m| m.end <= selected.start).unwrap_or(n - 1)
            }
        });
        self.remember(cx);
        self.paint(cx);
        self.select_current(cx);
        cx.notify();
    }

    /// Takes the shared query and options.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.default_global::<FindState>();
        let (query, replacement) = (state.query.clone(), state.replacement.clone());
        (self.case_sensitive, self.whole_words, self.regex, self.preserve_case) = (state.case_sensitive, state.whole_words, state.regex, state.preserve_case);
        if self.query.read(cx).value() != query {
            self.query.update(cx, |q, cx| q.set_value(query, window, cx));
        }
        if self.replacement.read(cx).value() != replacement {
            self.replacement.update(cx, |q, cx| q.set_value(replacement, window, cx));
        }
    }

    /// Shares the query and options.
    fn store(&self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().to_string();
        let replacement = self.replacement.read(cx).value().to_string();
        let state = cx.default_global::<FindState>();
        state.query = query;
        state.replacement = replacement;
        (state.case_sensitive, state.whole_words, state.regex, state.preserve_case) = (self.case_sensitive, self.whole_words, self.regex, self.preserve_case);
    }

    /// Adds what is searched for, and replaced with, to the histories.
    fn remember(&self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().to_string();
        let replacement = self.replace_mode.then(|| self.replacement.read(cx).value().to_string());
        History::add(query, replacement, cx);
    }

    /// An option was switched.
    fn options_changed(&mut self, cx: &mut Context<Self>) {
        self.store(cx);
        self.search(false, cx);
    }

    fn toggle_in_selection(&mut self, cx: &mut Context<Self>) {
        if self.in_selection.take().is_none() {
            let selected = self.editor.read(cx).selected_range();
            let own = self.current.and_then(|ix| self.matches.get(ix)).is_some_and(|m| *m == selected);
            self.in_selection = Some(selected).filter(|r| !r.is_empty() && !own).or_else(|| self.opened_over.clone());
            self.text_len = self.editor.read(cx).value().len();
        }
        self.search(false, cx);
    }

    fn show_history(&mut self, replace: bool, cx: &mut Context<Self>) {
        self.history = History::recent(replace, cx);
        cx.notify();
    }

    fn pick_history(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(history) = self.history.take() else { return };
        let Some(text) = history.item(ix) else { return };
        let field = if history.replace { &self.replacement } else { &self.query };
        field.update(cx, |q, cx| {
            q.set_value(text, window, cx);
            q.focus(window, cx);
        });
        self.store(cx);
        self.search(true, cx);
    }

    fn move_history(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let Some(history) = &mut self.history else { return false };
        history.step(delta);
        cx.notify();
        true
    }

    /// Enter: the history's pick while it is open, else the next match.
    fn enter(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        match &self.history {
            Some(history) => self.pick_history(history.selected(), window, cx),
            None => {
                self.remember(cx);
                self.step(forward, cx);
            }
        }
    }

    /// Tab and Shift+Tab move between the two fields.
    fn switch_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.replace_mode {
            return;
        }
        let in_query = self.query.read(cx).focus_handle(cx).is_focused(window);
        let other = if in_query { &self.replacement } else { &self.query };
        other.update(cx, |q, cx| {
            q.focus(window, cx);
            q.select_all(window, cx);
        });
    }

    pub fn query_text(&self, cx: &gpui_kit::App) -> String {
        self.query.read(cx).value().to_string()
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Escape closes the history list first.
        if self.history.take().is_some() {
            return cx.notify();
        }
        self.remember(cx);
        self.open = false;
        if let Some(highlights) = &self.highlights {
            highlights.clear(cx);
        }
        self.editor.update(cx, |e, cx| e.focus(window, cx));
        cx.emit(FindBarEvent::Closed);
        cx.notify();
    }

    /// The matches of the query in the editor's text, in order.
    pub fn matches(&self) -> &[Range<usize>] {
        &self.matches
    }

    /// Recomputes the matches; `jump` selects the first one at or after the caret.
    fn search(&mut self, jump: bool, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        let query = TextQuery {
            text: self.query.read(cx).value().to_string(),
            case_sensitive: self.case_sensitive,
            whole_words: self.whole_words,
            regex: self.regex,
            mask: None,
            context: SearchContext::Anywhere,
        };
        self.matches.clear();
        self.error = None;
        match compile(&query) {
            Ok(re) => {
                if let Some(range) = &mut self.in_selection {
                    // Typing and replacing inside the range move its end.
                    range.end = (range.end + text.len()).saturating_sub(self.text_len).clamp(range.start.min(text.len()), text.len());
                }
                let within = self.in_selection.clone().unwrap_or(0..text.len());
                self.matches = re.find_iter(&text).filter(|m| !m.is_empty() && m.start() >= within.start && m.end() <= within.end).map(|m| m.range()).collect();
            }
            Err(error) if !error.is_empty() => self.error = Some(error),
            Err(_) => {}
        }
        self.text_len = text.len();
        if jump {
            let caret = match &self.in_selection {
                Some(range) => range.start,
                None => self.editor.read(cx).selected_range().start,
            };
            self.current = self.matches.iter().position(|m| m.start >= caret).or((!self.matches.is_empty()).then_some(0));
        } else {
            self.current = self.current.filter(|&ix| ix < self.matches.len()).or((!self.matches.is_empty()).then_some(0));
        }
        self.paint(cx);
        if jump {
            self.select_current(cx);
        }
        cx.notify();
    }

    fn paint(&mut self, cx: &mut Context<Self>) {
        let palette = cx.palette().clone();
        let decorations: Vec<RangeDecoration> = self
            .matches
            .iter()
            .enumerate()
            .map(|(ix, range)| {
                let style = if Some(ix) == self.current { RangeDecorationStyle::Frame } else { RangeDecorationStyle::Fill };
                RangeDecoration::new(range.clone()).with_style(style).with_color(palette.search_match)
            })
            .collect();
        // The range In Selection searches stays visible under the matches.
        let decorations: Vec<RangeDecoration> = self
            .in_selection
            .iter()
            .map(|range| RangeDecoration::new(range.clone()).with_style(RangeDecorationStyle::Fill).with_color(palette.selection_inactive))
            .chain(decorations)
            .collect();
        match &self.highlights {
            Some(highlights) => highlights.set(decorations, cx),
            None => {
                let collection = self.editor.update(cx, |e, cx| e.create_range_decorations_collection(decorations, cx));
                self.highlights = Some(collection);
            }
        }
    }

    fn select_current(&mut self, cx: &mut Context<Self>) {
        if let Some(range) = self.current.and_then(|ix| self.matches.get(ix).cloned()) {
            self.editor.update(cx, |e, cx| e.set_selected_range(range, cx));
        }
    }

    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.matches.is_empty() {
            return;
        }
        let n = self.matches.len();
        self.current = Some(match self.current {
            Some(ix) if forward => (ix + 1) % n,
            Some(ix) => (ix + n - 1) % n,
            None => 0,
        });
        self.paint(cx);
        self.select_current(cx);
        cx.notify();
    }

    /// The replacement for one match: `$1` groups expand in regex mode.
    fn replacement_for(&self, text: &str, range: &Range<usize>, cx: &gpui_kit::App) -> String {
        let replacement = self.replacement.read(cx).value().to_string();
        if !self.regex {
            return match text.get(range.clone()) {
                Some(found) if self.preserve_case && !self.case_sensitive => replace_with_case_respect(&replacement, found),
                _ => replacement,
            };
        }
        let query = TextQuery {
            text: self.query.read(cx).value().to_string(),
            case_sensitive: self.case_sensitive,
            whole_words: self.whole_words,
            regex: true,
            mask: None,
            context: SearchContext::Anywhere,
        };
        let Ok(re) = compile(&query) else { return replacement };
        match re.captures_at(text, range.start) {
            Some(caps) if caps.get(0).is_some_and(|m| m.start() == range.start) => {
                let mut out = String::new();
                caps.expand(&replacement, &mut out);
                out
            }
            _ => replacement,
        }
    }

    fn replace_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember(cx);
        let Some(range) = self.current.and_then(|ix| self.matches.get(ix).cloned()) else { return };
        let text = self.editor.read(cx).value().to_string();
        let with = self.replacement_for(&text, &range, cx);
        self.editor.update(cx, |e, cx| {
            e.set_selected_range(range.clone(), cx);
            e.replace(with.clone(), window, cx);
        });
        // The edit re-ran the search; carry on from the replaced spot.
        let next = self.matches.iter().position(|m| m.start >= range.start + with.len());
        self.current = next.or((!self.matches.is_empty()).then_some(0));
        self.paint(cx);
        self.select_current(cx);
        cx.notify();
    }

    fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.matches.is_empty() {
            return;
        }
        self.remember(cx);
        let text = self.editor.read(cx).value().to_string();
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for range in &self.matches {
            out.push_str(&text[last..range.start]);
            out.push_str(&self.replacement_for(&text, range, cx));
            last = range.end;
        }
        out.push_str(&text[last..]);
        // One undoable edit over the whole text.
        self.editor.update(cx, |e, cx| {
            e.set_selected_range(0..text.len(), cx);
            e.replace(out, window, cx);
        });
    }

    /// Exclude: skips the current match (it stays unreplaced) and moves on.
    fn exclude_current(&mut self, cx: &mut Context<Self>) {
        if let Some(ix) = self.current {
            self.matches.remove(ix);
            self.current = (!self.matches.is_empty()).then(|| ix % self.matches.len());
            self.paint(cx);
            self.select_current(cx);
            cx.notify();
        }
    }
}

impl Render for FindBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        if !self.open {
            return v_flex();
        }
        let toggle = |id: &'static str, icon: Icon, tip: &'static str, on: bool| tool_button(id, icon, tip).when(on, |b| b.selected(true));
        let status = match (&self.error, self.current) {
            (Some(error), _) => error.clone(),
            (None, _) if self.query.read(cx).value().is_empty() => String::new(),
            (None, Some(ix)) => format!("{}/{}", ix + 1, self.matches.len()),
            (None, None) => "0 results".to_owned(),
        };
        let no_match = self.error.is_some() || (!self.query.read(cx).value().is_empty() && self.matches.is_empty());
        let field = |state: &Entity<TextareaState>| {
            h_flex()
                .w(px(340.))
                .items_start()
                .gap_0p5()
                .px_1()
                .border_1()
                .border_color(palette.border)
                .rounded_sm()
                .child(div().flex_1().min_w_0().child(Textarea::new(state).appearance(false).small()))
        };
        let history_button = |id: &'static str, tip: &'static str, replace: bool| {
            tool_button(id, icons::SEARCH, tip).on_click(cx.listener(move |this, _, _, cx| match this.history.take() {
                Some(open) if open.replace == replace => cx.notify(),
                _ => this.show_history(replace, cx),
            }))
        };
        let history_list = |replace: bool| {
            let this = cx.entity().downgrade();
            self.history.as_ref().filter(|h| h.replace == replace).map(|history| {
                history.list(&palette, move |ix, window, cx| {
                    this.update(cx, |this, cx| this.pick_history(ix, window, cx)).ok();
                })
            })
        };
        let search_row = h_flex()
            .items_start()
            .gap_1()
            .child(
                div()
                    .relative()
                    .child(
                        field(&self.query)
                            .child(toggle("find-case", Icon::from(icons::MATCH_CASE), "Match Case  Alt+C", self.case_sensitive).on_click(cx.listener(|this, _, _, cx| {
                                this.case_sensitive = !this.case_sensitive;
                                this.options_changed(cx);
                            })))
                            .child(toggle("find-words", Icon::from(icons::EXACT_WORDS), "Words  Alt+W", self.whole_words).on_click(cx.listener(|this, _, _, cx| {
                                this.whole_words = !this.whole_words;
                                this.options_changed(cx);
                            })))
                            .child(toggle("find-regex", Icon::from(icons::REGEX), "Regex  Alt+X", self.regex).on_click(cx.listener(|this, _, _, cx| {
                                this.regex = !this.regex;
                                this.options_changed(cx);
                            }))),
                    )
                    .children(history_list(false)),
            )
            .child(history_button("find-history-button", "Search History  Alt+↓", false))
            .child(
                div()
                    .min_w(px(70.))
                    .text_xs()
                    .text_color(if no_match { palette.status_conflict } else { palette.text_secondary })
                    .child(status),
            )
            .child(tool_button("find-prev", icons::UP, "Previous Occurrence  Shift+Enter").on_click(cx.listener(|this, _, _, cx| this.step(false, cx))))
            .child(tool_button("find-next", icons::DOWN, "Next Occurrence  Enter").on_click(cx.listener(|this, _, _, cx| this.step(true, cx))))
            .when(self.in_selection.is_some() || self.opened_over.is_some(), |row| {
                row.child(
                    Button::new("find-in-selection")
                        .xsmall()
                        .ghost()
                        .label("In Selection")
                        .selected(self.in_selection.is_some())
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_in_selection(cx))),
                )
            })
            .child(div().flex_1())
            .child(tool_button("find-close", icons::CLOSE, "Close  Escape").on_click(cx.listener(|this, _, window, cx| this.close(window, cx))));
        let replace_row = self.replace_mode.then(|| {
            h_flex()
                .items_start()
                .gap_1()
                .child(div().relative().child(field(&self.replacement)).children(history_list(true)))
                .child(history_button("replace-history-button", "Replace History  Alt+↓", true))
                .child(Button::new("find-replace").xsmall().outline().label("Replace").disabled(self.current.is_none()).on_click(
                    cx.listener(|this, _, window, cx| this.replace_current(window, cx)),
                ))
                .child(Button::new("find-replace-all").xsmall().outline().label("Replace All").disabled(self.matches.is_empty()).on_click(
                    cx.listener(|this, _, window, cx| this.replace_all(window, cx)),
                ))
                .child(Button::new("find-exclude").xsmall().ghost().label("Exclude").disabled(self.current.is_none()).on_click(
                    cx.listener(|this, _, _, cx| this.exclude_current(cx)),
                ))
                .child(
                    Button::new("find-preserve-case")
                        .xsmall()
                        .ghost()
                        .label("Preserve Case")
                        .selected(self.preserve_case)
                        // As IntelliJ: not with Regex or Match Case.
                        .disabled(self.regex || self.case_sensitive)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.preserve_case = !this.preserve_case;
                            this.options_changed(cx);
                        })),
                )
        });
        v_flex()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &CloseFind, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &NextOccurrence, window, cx| this.enter(true, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousOccurrence, window, cx| this.enter(false, window, cx)))
            .on_action(cx.listener(|this, _: &ReplaceOne, window, cx| this.replace_current(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleMatchCase, _, cx| {
                this.case_sensitive = !this.case_sensitive;
                this.options_changed(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleWords, _, cx| {
                this.whole_words = !this.whole_words;
                this.options_changed(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleRegex, _, cx| {
                this.regex = !this.regex;
                this.options_changed(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleInSelection, _, cx| this.toggle_in_selection(cx)))
            .on_action(cx.listener(|this, _: &NewLine, window, cx| {
                let field = if this.replacement.read(cx).focus_handle(cx).is_focused(window) { &this.replacement } else { &this.query };
                field.update(cx, |q, cx| q.insert("\n", window, cx));
            }))
            .on_action(cx.listener(|this, _: &ShowSearchHistory, window, cx| {
                let replace = this.replacement.read(cx).focus_handle(cx).is_focused(window);
                this.show_history(replace, cx);
            }))
            // The history list takes ↑ ↓; Tab switches fields, not indents.
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.move_history(-1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.move_history(1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                this.switch_field(window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                this.switch_field(window, cx);
                cx.stop_propagation();
            }))
            .px_2()
            .py_1()
            .gap_1()
            .border_b_1()
            .border_color(palette.border)
            .bg(palette.toolbar)
            .child(search_row)
            .children(replace_row)
    }
}
