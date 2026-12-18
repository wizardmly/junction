//! Paste from History… (IntelliJ's `PasteFromHistoryAction` and its
//! `ContentChooser`, "Choose Content to Paste"): the clipboard history,
//! newest first, with the chosen text shown below; it goes on top of the
//! history and on the clipboard, then into the editor.

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogAction, DialogClose, DialogFooter},
    h_flex, v_flex,
};
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, FocusHandle, Global, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::domain::clipboard_history::{self, ClipboardHistory};
use crate::theme::ActivePalette as _;

/// Row text length (IntelliJ sizes it to the list's width).
const ROW_CHARS: usize = 160;
/// Lines of a long entry the preview shows.
const PREVIEW_LINES: usize = 500;

#[derive(Default)]
struct History(ClipboardHistory);

impl Global for History {}

/// Keeps the history: what Copy, Cut and the other copying commands put
/// on the clipboard (run from a shortcut; from a menu, the clipboard is
/// picked up when the history is next shown).
pub fn init(cx: &mut App) {
    cx.set_global(History::default());
    cx.observe_keystrokes(|event, _, cx| {
        let Some(action) = &event.action else { return };
        let name = action.name().rsplit("::").next().unwrap_or_default();
        if name.starts_with("Copy") || name.starts_with("Cut") {
            record_clipboard(cx);
        }
    })
    .detach();
}

/// Puts what is on the clipboard now on top of the history.
pub fn record_clipboard(cx: &mut App) {
    let text = cx.read_from_clipboard().and_then(|c| c.text());
    cx.default_global::<History>().0.sync(text.as_deref());
}

/// Pastes the clipboard into the editor; `true` as plain text.
pub type PasteFn = Rc<dyn Fn(bool, &mut Window, &mut App)>;

struct Chooser {
    items: Vec<String>,
    query: String,
    /// The rows shown: indices into `items`.
    shown: Vec<usize>,
    /// Selected rows, as indices into `shown`.
    selected: BTreeSet<usize>,
    lead: usize,
    anchor: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    paste: PasteFn,
}

impl Chooser {
    fn refilter(&mut self) {
        self.shown = clipboard_history::filter(&self.items, &self.query, ROW_CHARS);
        self.select(0, false);
    }

    fn select(&mut self, row: usize, extend: bool) {
        let row = row.min(self.shown.len().saturating_sub(1));
        self.lead = row;
        if !extend {
            self.anchor = row;
        }
        self.selected = if self.shown.is_empty() { BTreeSet::new() } else { (self.anchor.min(row)..=self.anchor.max(row)).collect() };
        self.scroll.scroll_to_item(row);
    }

    /// The selected entries, in list order, one per line (IntelliJ's
    /// `getSelectedText`).
    fn selected_text(&self) -> Option<String> {
        let texts: Vec<&str> = self.selected.iter().filter_map(|&row| self.shown.get(row)).map(|&ix| self.items[ix].as_str()).collect();
        (!texts.is_empty()).then(|| texts.join("\n"))
    }

    fn confirm(&mut self, plain: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.selected_text() else { return };
        cx.default_global::<History>().0.record(&text);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        window.close_dialog(cx);
        (self.paste)(plain, window, cx);
    }

    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut gone: Vec<usize> = self.selected.iter().filter_map(|&row| self.shown.get(row).copied()).collect();
        let Some(&first) = self.selected.first() else { return };
        gone.sort_unstable_by(|a, b| b.cmp(a));
        let top_gone = gone.last() == Some(&0);
        for &ix in &gone {
            let text = self.items.remove(ix);
            let history = &mut cx.default_global::<History>().0;
            if let Some(at) = history.items().iter().position(|item| *item == text) {
                history.remove(at);
            }
        }
        // As IntelliJ's `removeContent`: the clipboard follows the top.
        if top_gone {
            cx.write_to_clipboard(ClipboardItem::new_string(self.items.first().cloned().unwrap_or_default()));
        }
        if self.items.is_empty() {
            window.close_dialog(cx);
            return;
        }
        self.shown = clipboard_history::filter(&self.items, &self.query, ROW_CHARS);
        self.select(first, false);
        cx.notify();
    }

    fn on_key(&mut self, event: &gpui_kit::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let m = keystroke.modifiers;
        let extend = m.shift;
        let last = self.shown.len().saturating_sub(1);
        match keystroke.key.as_str() {
            "down" => self.select((self.lead + 1).min(last), extend),
            "up" => self.select(self.lead.saturating_sub(1), extend),
            "home" => self.select(0, extend),
            "end" => self.select(last, extend),
            "enter" => {
                cx.stop_propagation();
                return self.confirm(false, window, cx);
            }
            "delete" => return self.delete_selected(window, cx),
            "backspace" if !self.query.is_empty() => {
                self.query.pop();
                self.refilter();
            }
            "a" if m.secondary() && !m.alt && !m.shift => {
                self.anchor = 0;
                self.lead = last;
                self.selected = (0..self.shown.len()).collect();
            }
            _ => {
                if m.control || m.alt || m.platform || m.function {
                    return;
                }
                let Some(typed) = keystroke.key_char.as_deref().filter(|c| !c.is_empty() && c.chars().all(|c| !c.is_control())) else { return };
                // 1–9 and 0 pick the first ten rows, unless a filter is
                // being typed (IntelliJ's numbering).
                if self.query.is_empty()
                    && let Some(digit) = typed.chars().next().and_then(|c| c.to_digit(10)).filter(|_| typed.chars().count() == 1)
                {
                    let row = if digit == 0 { 9 } else { digit as usize - 1 };
                    if row < self.shown.len() {
                        cx.stop_propagation();
                        self.select(row, false);
                        return self.confirm(false, window, cx);
                    }
                    return;
                }
                if typed.trim().is_empty() && self.query.is_empty() {
                    return;
                }
                self.query.push_str(typed);
                self.refilter();
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn click(&mut self, row: usize, event: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = event.modifiers();
        if event.click_count() >= 2 {
            self.select(row, false);
            return self.confirm(false, window, cx);
        }
        if m.secondary() {
            if !self.selected.remove(&row) {
                self.selected.insert(row);
            }
            (self.lead, self.anchor) = (row, row);
        } else {
            self.select(row, m.shift);
        }
        cx.notify();
    }
}

impl Render for Chooser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let mono = gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone();
        let focused = self.focus.contains_focused(window, cx);
        let digits = self.shown.len().to_string().len();
        let rows = self.shown.iter().enumerate().map(|(row, &ix)| {
            let selected = self.selected.contains(&row);
            h_flex()
                .id(("clipboard-row", row))
                .h(px(22.))
                .px_2()
                .gap_2()
                .flex_none()
                .whitespace_nowrap()
                .overflow_hidden()
                .when(selected, |el| el.bg(if focused { palette.selection } else { palette.selection_inactive }))
                .when(!selected, |el| el.hover(|el| el.bg(palette.hover)))
                .child(div().flex_none().text_color(palette.text_secondary).child(format!("{:<digits$}", row + 1)))
                .child(div().min_w_0().overflow_hidden().text_ellipsis().child(clipboard_history::short_text(&self.items[ix], ROW_CHARS)))
                .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| this.click(row, event, window, cx)))
        });
        let preview = self.selected_text().map(|text| {
            let mut lines: Vec<&str> = text.lines().take(PREVIEW_LINES).collect();
            if text.lines().nth(PREVIEW_LINES).is_some() {
                lines.push("…");
            }
            lines.join("\n")
        });
        v_flex()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .gap_2()
            .when(!self.query.is_empty(), |el| {
                el.child(h_flex().gap_1().text_sm().child(div().text_color(palette.text_secondary).child("Search for:")).child(self.query.clone()))
            })
            .child(
                div()
                    .id("clipboard-history")
                    .h(px(220.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_1()
                    .border_color(palette.border)
                    .font_family(mono.clone())
                    .text_sm()
                    .children(rows)
                    .when(self.shown.is_empty(), |el| el.child(div().p_2().text_color(palette.text_secondary).child("Nothing matches"))),
            )
            .child(
                div()
                    .id("clipboard-preview")
                    .h(px(220.))
                    .p_2()
                    .overflow_scroll()
                    .border_1()
                    .border_color(palette.border)
                    .font_family(mono)
                    .text_sm()
                    .whitespace_nowrap()
                    .children(preview.unwrap_or_default().split('\n').map(|line| div().h(px(18.)).child(line.replace('\t', "    ")))),
            )
    }
}

/// Opens "Choose Content to Paste"; `paste` puts the clipboard into the
/// editor it was opened from. Nothing opens while the history is empty.
pub fn open(paste: PasteFn, window: &mut Window, cx: &mut App) {
    record_clipboard(cx);
    let items = cx.try_global::<History>().map(|h| h.0.items().to_vec()).unwrap_or_default();
    if items.is_empty() {
        return;
    }
    let view = cx.new(|cx| {
        let mut chooser = Chooser {
            items,
            query: String::new(),
            shown: Vec::new(),
            selected: BTreeSet::new(),
            lead: 0,
            anchor: 0,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            paste,
        };
        chooser.refilter();
        chooser
    });
    let shown = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let (ok, plain) = (shown.clone(), shown.clone());
        let paste = DialogAction::new().child(Button::new("paste").label("Paste").primary());
        let paste_plain = Button::new("paste-plain")
            .label("Paste as Plain Text")
            .outline()
            .on_click(move |_, window, cx| plain.update(cx, |this, cx| this.confirm(true, window, cx)));
        let cancel = DialogClose::new().child(Button::new("cancel").label("Cancel").outline());
        // IntelliJ's actions: OK, Paste as Plain Text, Cancel; macOS puts
        // the default last.
        let footer = if crate::ui::dialogs::CANCEL_LAST {
            DialogFooter::new().gap_2().child(paste).child(paste_plain).child(cancel)
        } else {
            DialogFooter::new().gap_2().child(paste_plain).child(cancel).child(paste)
        };
        dialog
            .title("Choose Content to Paste")
            .w(px(640.))
            .child(shown.clone())
            .on_ok(move |_, window, cx| {
                ok.update(cx, |this, cx| this.confirm(false, window, cx));
                false
            })
            .footer(footer)
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| window.focus(&focus, cx));
}
