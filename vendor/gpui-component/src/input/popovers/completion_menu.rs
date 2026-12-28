use std::rc::Rc;

use gpui::{
    Action, AnyElement, App, AppContext, Context, DismissEvent, Empty, Entity, EventEmitter, Global,
    Half as _, HighlightStyle, InteractiveElement as _, IntoElement, ParentElement, Pixels, Point,
    Render, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled, StyledText, Subscription, Task,
    WeakEntity, Window,
    anchored, deferred, div, prelude::FluentBuilder, px, relative,
};
use lsp_types::CompletionItem;

const MAX_MENU_HEIGHT: Pixels = px(240.);

/// Junction: the same number of rows when the editor font grows.
fn menu_height(font_size: Option<Pixels>) -> Pixels {
    match font_size {
        Some(size) => MAX_MENU_HEIGHT * (size / px(12.)).max(1.),
        None => MAX_MENU_HEIGHT,
    }
}
const POPOVER_GAP: Pixels = px(4.);

use crate::{
    ActiveTheme, Icon, IndexPath, Selectable, Sizable as _, actions, h_flex,
    input::{
        self, EditorState,
        popovers::{editor_popover, render_markdown},
    },
    label::Label,
    list::{List, ListDelegate, ListEvent, ListState},
};

/// Junction: the icon drawn left of a completion item (for its kind, or
/// what the app put in its `data`), as IntelliJ's lookup list shows one.
/// The app sets it; unset, items show none.
pub struct CompletionKindIcons(pub Rc<dyn Fn(&CompletionItem) -> Option<Icon>>);

impl Global for CompletionKindIcons {}

struct ContextMenuDelegate {
    query: SharedString,
    menu: Entity<CompletionMenu>,
    items: Vec<Rc<CompletionItem>>,
    selected_ix: usize,
    /// Junction: the editor's font size; IntelliJ draws the lookup in the
    /// editor font (`LookupCellRenderer`), so it follows the font size.
    font_size: Option<Pixels>,
    /// Junction: the most characters a row has room for.
    max_chars: usize,
}

impl ContextMenuDelegate {
    fn set_items(&mut self, items: Vec<CompletionItem>) {
        self.items = items.into_iter().map(Rc::new).collect();
        self.selected_ix = 0;
    }

    fn selected_item(&self) -> Option<&Rc<CompletionItem>> {
        self.items.get(self.selected_ix)
    }
}

#[derive(IntoElement)]
struct CompletionMenuItem {
    ix: usize,
    item: Rc<CompletionItem>,
    children: Vec<AnyElement>,
    selected: bool,
    highlight_prefix: SharedString,
    font_size: Option<Pixels>,
    /// Junction: the most characters a row has room for.
    max_chars: usize,
}

impl CompletionMenuItem {
    fn new(ix: usize, item: Rc<CompletionItem>) -> Self {
        Self {
            ix,
            item,
            children: vec![],
            selected: false,
            highlight_prefix: "".into(),
            font_size: None,
            max_chars: usize::MAX,
        }
    }

    fn highlight_prefix(mut self, s: impl Into<SharedString>) -> Self {
        self.highlight_prefix = s.into();
        self
    }
}
impl Selectable for CompletionMenuItem {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl ParentElement for CompletionMenuItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}
impl RenderOnce for CompletionMenuItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let item = self.item;
        // Junction: the type (or detail) has the room the name leaves, and
        // the tail what is left then. They are cut by the count, as a row
        // that shrinks its texts to fit would measure too narrow.
        let room = self.max_chars.saturating_sub(item.label.chars().count() + 2);
        let ty = item.label_details.as_ref().and_then(|d| d.description.as_deref()).map(|ty| cut(ty, room));
        let detail = item.detail.as_deref().map(|detail| cut(detail, room));
        let taken = [&ty, &detail].into_iter().flatten().map(|t| t.chars().count() + 2).sum::<usize>();
        let tail = item.label_details.as_ref().and_then(|d| d.detail.as_deref()).map(|tail| cut(tail, (room + 2).saturating_sub(taken)));

        let deprecated = item.deprecated.unwrap_or(false);
        let muted = cx.theme().muted_foreground;
        let matched_len = item
            .filter_text
            .as_ref()
            .map(|s| s.len())
            .unwrap_or(self.highlight_prefix.len())
            .min(item.label.len());
        // Junction: the letters the typed text matched, as IntelliJ's
        // lookup marks them (`Mat` in `MarkupType`: `Ma` and `T`); the
        // typed length when they can't be told.
        let query = item.filter_text.as_deref().unwrap_or(&self.highlight_prefix);
        let fragments = matched_fragments(query, &item.label).unwrap_or_else(|| vec![0..matched_len]);
        let highlights = fragments
            .into_iter()
            .filter(|r| item.label.is_char_boundary(r.start) && item.label.is_char_boundary(r.end))
            .map(|range| {
                (
                    range,
                    HighlightStyle {
                        color: Some(cx.theme().blue),
                        ..Default::default()
                    },
                )
            })
            .collect::<Vec<_>>();

        h_flex()
            .id(self.ix)
            .gap_2()
            .p_1()
            .map(|this| match self.font_size {
                Some(size) => this.text_size(size),
                None => this.text_xs(),
            })
            .line_height(relative(1.))
            .rounded(cx.theme().radius.half())
            .when(item.deprecated.unwrap_or(false), |this| this.line_through())
            // Junction: IntelliJ's `CompletionPopup.selectionBackground`
            // (the new UI's list selection, #2E436E dark, #D4E2FF light),
            // with the text keeping its colors.
            .hover(|this| this.bg(cx.theme().list_hover))
            .when(self.selected, |this| this.bg(cx.theme().list_active))
            .when_some(cx.try_global::<CompletionKindIcons>().map(|icons| icons.0.clone()), |this, icon_of| {
                // A blank of the same width keeps the labels lined up.
                let icon = icon_of(&item);
                this.child(
                    div()
                        .flex_none()
                        .size_4()
                        .when_some(icon, |this, icon| this.child(icon.xsmall())),
                )
            })
            // Junction: IntelliJ's tail text right after the name (a
            // member's parameters) and its type text at the right.
            // Neither shrinks, or the longest row would measure too narrow.
            .child(
                h_flex()
                    .flex_none()
                    .child(div().flex_none().child(StyledText::new(item.label.clone()).with_highlights(highlights)))
                    .when_some(tail, |this, tail| {
                        this.child(div().flex_none().whitespace_nowrap().text_color(muted).child(tail))
                    }),
            )
            .when_some(ty, |this, ty| {
                this.child(div().flex_1().min_w(px(8.))).child(div().flex_none().text_color(muted).child(ty))
            })
            .when_some(detail, |this, detail| {
                this.child(
                    Label::new(detail)
                        .text_color(cx.theme().muted_foreground)
                        .when(deprecated, |this| this.line_through())
                        .italic(),
                )
            })
            .children(self.children)
    }
}

impl EventEmitter<DismissEvent> for ContextMenuDelegate {}

impl ListDelegate for ContextMenuDelegate {
    type Item = CompletionMenuItem;

    fn items_count(&self, _: usize, _: &gpui::App) -> usize {
        self.items.len()
    }

    fn render_item(
        &mut self,
        ix: crate::IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let item = self.items.get(ix.row)?;
        let mut item = CompletionMenuItem::new(ix.row, item.clone()).highlight_prefix(self.query.clone());
        item.font_size = self.font_size;
        item.max_chars = self.max_chars;
        Some(item)
    }

    fn set_selected_index(
        &mut self,
        ix: Option<crate::IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        self.selected_ix = ix.map(|i| i.row).unwrap_or(0);
        cx.notify();
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        let Some(item) = self.selected_item() else {
            return;
        };

        self.menu.update(cx, |this, cx| {
            this.select_item(&item, false, window, cx);
        });
    }
}

/// A context menu for code completions and code actions.
pub struct CompletionMenu {
    offset: usize,
    editor: WeakEntity<EditorState>,
    list: Entity<ListState<ContextMenuDelegate>>,
    open: bool,

    /// The offset of the first character that triggered the completion.
    pub(crate) trigger_start_offset: Option<usize>,
    query: SharedString,
    /// Junction: Quick Documentation beside the menu, for the selected item
    /// (IntelliJ's `LookupPopupContext`): the item list's generation and
    /// the item it was asked for, and what came back.
    docs: bool,
    generation: u64,
    doc_for: Option<(u64, usize)>,
    doc: Option<String>,
    _doc_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl CompletionMenu {
    /// Creates a new `CompletionMenu` with the given offset and completion items.
    ///
    /// NOTE: This element should not call from EditorState::new, unless that will stack overflow.
    pub(crate) fn new(
        editor: Entity<EditorState>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            let view = cx.entity();
            let menu = ContextMenuDelegate {
                query: SharedString::default(),
                menu: view,
                items: vec![],
                selected_ix: 0,
                font_size: None,
                max_chars: usize::MAX,
            };

            let list = cx.new(|cx| ListState::new(menu, window, cx));

            let _subscriptions =
                vec![
                    cx.subscribe(&list, |this: &mut Self, _, ev: &ListEvent, cx| {
                        match ev {
                            ListEvent::Confirm(_) => {
                                this.dismiss(cx);
                            }
                            _ => {}
                        }
                        cx.notify();
                    }),
                ];

            Self {
                offset: 0,
                editor: editor.downgrade(),
                list,
                open: false,
                trigger_start_offset: None,
                query: SharedString::default(),
                docs: false,
                generation: 0,
                doc_for: None,
                doc: None,
                _doc_task: None,
                _subscriptions,
            }
        })
    }

    /// `rest_of_word`: Junction, picked with Tab.
    fn select_item(&mut self, item: &CompletionItem, rest_of_word: bool, window: &mut Window, cx: &mut Context<Self>) {
        let item = item.clone();
        let range = self.trigger_start_offset.unwrap_or(self.offset)..self.offset;

        let editor = self.editor.clone();

        // Junction: before the next key, which may already be waiting: a
        // task lets it in first, at the caret from before the pick.
        window.defer(cx, move |window, cx| {
            editor.update(cx, |editor, cx| {
                editor.insert_completion_over(&item, range, rest_of_word, window, cx);
            })
            .ok();
        });

        self.dismiss(cx);
    }

    pub(crate) fn handle_action(
        &mut self,
        action: Box<dyn Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.open {
            return false;
        }

        // Junction: an action the menu takes stops here. Propagating it let
        // the Enter that picks an item also confirm the dialog the editor is in.
        if input::Enter::is_primary(&*action) {
            self.on_action_enter(false, window, cx);
        } else if action.partial_eq(&input::IndentInline) {
            self.on_action_enter(true, window, cx);
        } else if action.partial_eq(&input::Escape) {
            self.on_action_escape(window, cx);
        } else if action.partial_eq(&input::MoveUp) {
            self.on_action_up(window, cx);
        } else if action.partial_eq(&input::MoveDown) {
            self.on_action_down(window, cx);
        } else if action.partial_eq(&input::MovePageUp) {
            self.on_action_page(false, window, cx);
        } else if action.partial_eq(&input::MovePageDown) {
            self.on_action_page(true, window, cx);
        } else {
            return false;
        }

        true
    }

    fn on_action_enter(&mut self, rest_of_word: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.list.read(cx).delegate().selected_item().cloned() else {
            return;
        };
        self.select_item(&item, rest_of_word, window, cx);
    }

    fn on_action_escape(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(cx);
    }

    fn on_action_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list.update(cx, |this, cx| {
            this.on_action_select_prev(&actions::SelectUp, window, cx)
        });
    }

    fn on_action_down(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list.update(cx, |this, cx| {
            this.on_action_select_next(&actions::SelectDown, window, cx)
        });
    }

    /// Junction: IntelliJ's `ScrollingUtil.movePageDown` / `movePageUp`: by
    /// one row less than the list shows, stopping at its ends.
    fn on_action_page(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rem = window.rem_size();
        let (count, selected, font) = {
            let delegate = self.list.read(cx).delegate();
            (delegate.items.len(), delegate.selected_ix, delegate.font_size.unwrap_or(rem * 0.75))
        };
        if count == 0 {
            return;
        }
        let shown = (menu_height(self.list.read(cx).delegate().font_size) / (font + rem * 0.5)) as usize;
        let step = shown.max(2) - 1;
        let ix = if down { (selected + step).min(count - 1) } else { selected.saturating_sub(step) };
        self.list.update(cx, |list, cx| {
            list.set_selected_index(Some(IndexPath::new(ix)), window, cx);
            list.scroll_to_selected_item(window, cx);
        });
        cx.notify();
    }

    /// Synchronize a hidden editor menu without dismissing a newer response.
    pub(crate) fn hide(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.trigger_start_offset = None;
        self.docs = false;
        self.doc_for = None;
        self.doc = None;
        self._doc_task = None;
        cx.notify();
    }

    /// Dismiss the menu in response to a user action.
    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.hide(cx);
        let editor = self.editor.clone();
        cx.spawn(async move |_, cx| {
            let _ = editor.update(cx, |editor, cx| editor.dismiss_completion_overlay(cx));
        })
        .detach();
    }

    /// Sets the trigger start offset if it is not already set.
    pub(crate) fn update_query(&mut self, start_offset: usize, query: impl Into<SharedString>) {
        if self.trigger_start_offset.is_none() {
            self.trigger_start_offset = Some(start_offset);
        }
        self.query = query.into();
    }

    pub(crate) fn show(
        &mut self,
        offset: usize,
        items: impl Into<Vec<CompletionItem>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items: Vec<CompletionItem> = items.into();
        self.offset = offset;
        self.open = true;
        let editor = self.editor.upgrade();
        let font_size = editor.as_ref().and_then(|editor| editor.read(cx).font_size());
        // The icon and the paddings take some 60px.
        let max_chars = editor.as_ref().map_or(usize::MAX, |editor| {
            let width = editor.read(cx).lsp().completion_menu.max_width - px(60.);
            (width / (font_size.unwrap_or(px(12.)) * 0.6)).max(0.) as usize
        });
        self.docs = editor.is_some_and(|editor| editor.read(cx).completion_menu_state().docs);
        // Junction: the same items again (Quick Documentation was asked for)
        // keep the selection.
        let same = {
            let delegate = self.list.read(cx).delegate();
            delegate.query == self.query
                && delegate.items.len() == items.len()
                && delegate.items.iter().zip(&items).all(|(a, b)| **a == *b)
        };
        if same {
            cx.notify();
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        self.list.update(cx, |this, cx| {
            this.delegate_mut().font_size = font_size;
            this.delegate_mut().max_chars = max_chars;
            let longest_ix = items
                .iter()
                .enumerate()
                .max_by_key(|(_, item)| shown_len(item).min(max_chars))
                .map(|(ix, _)| ix)
                .unwrap_or(0);

            this.delegate_mut().query = self.query.clone();
            this.delegate_mut().set_items(items);
            this.set_selected_index(Some(IndexPath::new(0)), window, cx);
            this.set_item_to_measure_index(IndexPath::new(longest_ix), window, cx);
        });

        cx.notify();
    }

    /// Junction: looks up the documentation of the selected item, once per
    /// item: the editor's hover provider on the text as it would read with
    /// the item picked. The last one shown stays until the new one comes.
    fn request_doc(&mut self, ix: usize, item: &CompletionItem, window: &mut Window, cx: &mut Context<Self>) {
        let key = (self.generation, ix);
        if self.doc_for == Some(key) {
            return;
        }
        self.doc_for = Some(key);
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let range = self.trigger_start_offset.unwrap_or(self.offset)..self.offset;
        let (text, offset, provider) = {
            let editor = editor.read(cx);
            let (text, offset) = editor.completion_preview(item, range);
            (text, offset, editor.lsp().hover_provider.clone())
        };
        let Some(provider) = provider else {
            return;
        };
        let task = provider.completion_documentation(&text, offset, window, cx);
        self._doc_task = Some(cx.spawn(async move |this, cx| {
            let doc = task.await.ok().flatten().map(super::hover_popover::hover_markdown);
            _ = this.update(cx, |this, cx| {
                if this.doc_for == Some(key) {
                    this.doc = doc;
                    cx.notify();
                }
            });
        }));
    }

    /// Where the menu goes, relative to the editor's input bounds: its
    /// top-left corner below the caret's line, moved left so the items' text
    /// starts under the typed prefix (IntelliJ's `LookupUi.calculatePosition`
    /// shifts by the cell renderer's text indent); and the line's height.
    fn origin(&self, text_indent: Pixels, cx: &App) -> Option<(Point<Pixels>, Pixels)> {
        let editor = self.editor.upgrade()?;
        let editor = editor.read(cx);
        let Some((cursor_bounds, line_height)) = editor.cursor_layout() else {
            return None;
        };
        let cursor_origin = cursor_bounds.origin;

        let scroll_origin = editor.scroll_offset();
        // How far the caret is past the start of the prefix being completed.
        let cursor = editor.cursor();
        let start = self.trigger_start_offset.unwrap_or(self.offset).min(cursor);
        let typed = match (editor.range_to_bounds(&(start..start)), editor.range_to_bounds(&(cursor..cursor))) {
            (Some(from), Some(to)) if from.origin.y == to.origin.y => (to.origin.x - from.origin.x).max(px(0.)),
            _ => px(0.),
        };

        Some((
            scroll_origin + cursor_origin - editor.input_bounds().origin
                + Point::new(-typed - text_indent, line_height),
            line_height,
        ))
    }
}

/// Junction: how many characters a row shows: the name, its tail text
/// (parameters), its type text and its detail, with the gaps between. The
/// menu is measured on its longest row, so a tail isn't cut while there is
/// room (IntelliJ's lookup widens to its widest item).
fn shown_len(item: &CompletionItem) -> usize {
    item.label.chars().count()
        + item.label_details.as_ref().map_or(0, |d| {
            d.detail.as_ref().map_or(0, |s| s.chars().count()) + d.description.as_ref().map_or(0, |s| s.chars().count() + 2)
        })
        + item.detail.as_ref().map_or(0, |d| d.chars().count() + 2)
}

/// Junction: `text` with an ellipsis where it goes past `max` characters: a
/// type text too long for the widest menu is cut, not the name before it.
fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some(_) => text.chars().take(max.saturating_sub(1)).chain(['…']).collect(),
        None => text.to_owned(),
    }
}

/// Junction: the byte ranges of `label` that `query` matched, prefix or
/// camel humps (each typed letter continues the word or starts a later
/// one), case-insensitively; as Junction's completion ranks them.
fn matched_fragments(query: &str, label: &str) -> Option<Vec<std::ops::Range<usize>>> {
    if query.is_empty() {
        return Some(Vec::new());
    }
    let n: Vec<(usize, char)> = label.char_indices().collect();
    let starts: Vec<bool> = (0..n.len())
        .map(|i| {
            i == 0
                || n[i].1.is_uppercase() && !n[i - 1].1.is_uppercase()
                || n[i - 1].1 == '_'
                || n[i].1.is_ascii_digit() && !n[i - 1].1.is_ascii_digit()
        })
        .collect();
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut ni = 0;
    for (pi, c) in query.chars().enumerate() {
        let continues = ni < n.len() && n[ni].1.eq_ignore_ascii_case(&c) && (pi == 0 || !c.is_uppercase() || starts[ni]);
        let at = if continues { ni } else { (ni..n.len()).find(|&i| starts[i] && n[i].1.eq_ignore_ascii_case(&c))? };
        let (start, ch) = n[at];
        let end = start + ch.len_utf8();
        match out.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => out.push(start..end),
        }
        ni = at + 1;
    }
    Some(out)
}

/// IntelliJ's lookup documentation: `lookupDocPopupWidth` and
/// `lookupDocPopupMinHeight`.
const DOC_WIDTH: f32 = 450.;
const DOC_MIN_HEIGHT: f32 = 300.;

/// Junction: whether the documentation goes right of a list at `x` that is
/// `list` wide: when it fits there, else left when it fits there, else on
/// the roomier side (IntelliJ tries `Position.RIGHT`, then `LEFT`).
fn doc_side_right(x: Pixels, list: Pixels, doc: Pixels, window: Pixels) -> bool {
    let right = window - (x + list + POPOVER_GAP);
    let left = x - POPOVER_GAP;
    right >= doc || left < doc && right >= left
}

/// Junction: whether a lookup `height` tall goes above the caret's line,
/// with `below` and `above` the room on either side: only when it doesn't
/// fit below and there is more room above (IntelliJ's `LookupUi`).
fn goes_above(height: Pixels, below: Pixels, above: Pixels) -> bool {
    height > below && above > below
}

impl Render for CompletionMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return Empty.into_any_element();
        }

        if self.list.read(cx).delegate().items.is_empty() {
            self.open = false;
            return Empty.into_any_element();
        }

        // The item's padding, and its kind icon and the gap after it.
        let icons = cx.try_global::<CompletionKindIcons>().is_some();
        let rem = window.rem_size();
        let text_indent = rem * if icons { 2. } else { 0.5 };
        let Some((pos, line_height)) = self.origin(text_indent, cx) else {
            return Empty.into_any_element();
        };

        let selected = {
            let delegate = self.list.read(cx).delegate();
            delegate.selected_item().cloned().map(|item| (delegate.selected_ix, item))
        };
        let selected_documentation = match &selected {
            Some((_, item)) if item.documentation.is_some() => item.documentation.clone(),
            Some((ix, item)) if self.docs => {
                self.request_doc(*ix, item, window, cx);
                self.doc.clone().map(lsp_types::Documentation::String)
            }
            _ => None,
        };

        let Some(editor) = self.editor.upgrade() else {
            return Empty.into_any_element();
        };
        let configured_max = editor.read(cx).lsp().completion_menu.max_width;
        let max_height = menu_height(self.list.read(cx).delegate().font_size);
        let abs_pos = editor.read(cx).input_bounds().origin + pos;
        // IntelliJ's lookup goes above the caret's line when it doesn't fit
        // below and there is more room above; it never covers the line.
        let (rows, font) = {
            let delegate = self.list.read(cx).delegate();
            (delegate.items.len() as f32, delegate.font_size.unwrap_or(rem * 0.75))
        };
        let height = ((font + rem * 0.5) * rows).min(max_height) + rem * 0.5;
        let viewport = window.viewport_size().height;
        let line_top = abs_pos.y - line_height;
        let below = viewport - abs_pos.y - px(8.);
        let above = line_top - px(8.);
        let flip = goes_above(height, below, above);
        // Junction: as wide as the window allows; near its right edge the
        // menu moves left to stay inside (IntelliJ's lookup does).
        let max_width = configured_max.min(window.bounds().size.width - px(16.));
        // Junction: the documentation goes beside the list, 450px wide, to
        // its right when that fits and else to its left, lined up with the
        // list's top (its bottom when the list is above the caret), as
        // tall as the list but at least 300px (IntelliJ's
        // `LookupPopupBoundsHandler`).
        let doc_width = px(DOC_WIDTH);
        let list_width = {
            let delegate = self.list.read(cx).delegate();
            let chars = delegate.items.iter().map(|item| shown_len(item));
            (font * 0.6 * chars.max().unwrap_or(0) as f32 + text_indent + rem).clamp(px(120.), max_width)
        };
        let doc_on_right = doc_side_right(abs_pos.x, list_width, doc_width, window.bounds().size.width);
        let doc_height = px(DOC_MIN_HEIGHT).max(height);

        deferred(
            anchored()
                .when(flip, |this| this.anchor(gpui::Anchor::BottomLeft))
                .position(if flip { Point::new(abs_pos.x, line_top) } else { abs_pos })
                .snap_to_window_with_margin(px(8.))
                .child(
            div()
                .relative()
                .child(
                    editor_popover("completion-menu", cx)
                        .max_w(max_width)
                        .min_w(px(120.))
                        .child(List::new(&self.list).max_h(max_height)),
                )
                .when_some(selected_documentation, |this, documentation| {
                    let doc = match documentation {
                        lsp_types::Documentation::String(s) => s.clone(),
                        lsp_types::Documentation::MarkupContent(mc) => mc.value.clone(),
                    };
                    this.child(
                        div()
                            .absolute()
                            .when(doc_on_right, |this| this.left(relative(1.)).ml(POPOVER_GAP))
                            .when(!doc_on_right, |this| this.right(relative(1.)).mr(POPOVER_GAP))
                            .when(flip, |this| this.bottom_0())
                            .when(!flip, |this| this.top_0())
                            .child(
                                editor_popover("completion-doc", cx)
                                    .w(doc_width)
                                    .max_h(doc_height)
                                    .px_2()
                                    .child(
                                        div()
                                            .id("completion-doc-scroll")
                                            .max_h(doc_height)
                                            .overflow_y_scroll()
                                            .child(render_markdown("doc", doc, window, cx)),
                                    ),
                            ),
                    )
                })
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.dismiss(cx);
                })),
            ),
        )
        // Junction: above a dialog the editor is in (Evaluate Expression).
        .with_priority(gpui_base::POPUP_PRIORITY)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documentation_goes_right_of_the_lookup_unless_only_left_has_room() {
        let window = px(1600.);
        assert!(doc_side_right(px(300.), px(200.), px(450.), window));
        assert!(!doc_side_right(px(1000.), px(200.), px(450.), window));
        // Neither fits: the roomier side.
        assert!(doc_side_right(px(100.), px(200.), px(450.), px(600.)));
        assert!(!doc_side_right(px(300.), px(200.), px(450.), px(600.)));
    }

    #[test]
    fn a_long_type_text_is_cut() {
        assert_eq!(cut("for (item in expr) {}", 40), "for (item in expr) {}");
        assert_eq!(cut("String", 6), "String");
        assert_eq!(cut("val iterator = expr.iterator()", 12), "val iterato…");
    }

    #[test]
    fn the_longest_row_counts_its_parameters_and_type() {
        let item = |label: &str, tail: Option<&str>, ty: Option<&str>| CompletionItem {
            label: label.into(),
            label_details: Some(lsp_types::CompletionItemLabelDetails { detail: tail.map(Into::into), description: ty.map(Into::into) }),
            ..Default::default()
        };
        assert!(shown_len(&item("use", Some("(Stat s)"), Some("void"))) > shown_len(&item("size", None, Some("int"))));
    }

    #[test]
    fn typed_letters_are_marked_where_they_matched() {
        assert_eq!(matched_fragments("Mat", "MarkupType"), Some(vec![0..2, 6..7]));
        assert_eq!(matched_fragments("lo", "load()"), Some(vec![0..2]));
        assert_eq!(matched_fragments("gUD", "getUserData"), Some(vec![0..1, 3..4, 7..8]));
        assert_eq!(matched_fragments("xyz", "load"), None);
    }

    #[test]
    fn the_lookup_goes_above_only_without_room_below() {
        assert!(!goes_above(px(200.), px(300.), px(500.)));
        assert!(goes_above(px(200.), px(100.), px(500.)));
        // Little room either way: below, as IntelliJ keeps it there.
        assert!(!goes_above(px(200.), px(150.), px(120.)));
    }

    #[gpui::test]
    fn hiding_an_old_menu_does_not_dismiss_a_new_completion_response(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(crate::init);
        let window = cx.add_empty_window();
        let (editor, menu) = window.update(|window, cx| {
            let editor = cx.new(|cx| EditorState::new(window, cx).default_value("co"));
            let menu = CompletionMenu::new(editor.clone(), window, cx);
            let old_items = vec![CompletionItem {
                label: "const".into(),
                ..Default::default()
            }];
            editor.update(cx, |editor, cx| {
                editor.present_completion_items(0, "c", old_items.clone(), cx);
            });
            menu.update(cx, |menu, cx| {
                menu.update_query(0, "c");
                menu.show(1, old_items, window, cx);
                // The overlay observes the old request being hidden while a
                // replacement request is pending. Its deferred dismissal must
                // not act on the replacement response that arrives next.
                menu.hide(cx);
            });
            editor.update(cx, |editor, cx| {
                editor.present_completion_items(
                    0,
                    "co",
                    vec![CompletionItem {
                        label: "const".into(),
                        ..Default::default()
                    }],
                    cx,
                );
            });
            (editor, menu)
        });

        cx.run_until_parked();

        cx.read(|cx| {
            let completion = editor.read(cx).completion_menu_state();
            assert!(completion.open, "an old menu dismissed the new response");
            assert_eq!(completion.query, "co");
            assert_eq!(completion.items.len(), 1);
            assert_eq!(completion.items[0].label, "const");
        });
        drop(menu);
    }
}
