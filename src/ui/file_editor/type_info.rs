//! View › Type Info (Ctrl+Shift+P, ⌃⇧P on macOS), as IntelliJ's
//! `ShowExpressionTypeHandler`: the type of the expression at the caret
//! (`index::type_info`) in a hint above it, the expression selected;
//! with several expressions there, the "Expressions" chooser first.
//! The hint goes away when the caret, the text or the view moves, or on
//! Escape.

use gpui_kit::{Context, FontWeight, IntoElement, KeyBinding, ParentElement as _, Pixels, Point, Styled as _, Window, actions, anchored, deferred, div, point, prelude::FluentBuilder as _, px};

use super::FileEditor;
use crate::index::type_info::{self, Target};
use crate::theme::ActivePalette as _;

actions!(file_editor, [ExpressionTypeInfo]);

pub fn bindings(context: &'static str) -> [KeyBinding; 1] {
    [KeyBinding::new("ctrl-shift-p", ExpressionTypeInfo, Some(context))]
}

pub(super) struct Shown {
    /// Where the hint points: the expression's start.
    at: usize,
    /// The type, bold, or the message.
    text: String,
    bold: bool,
    /// The selection, text length and scroll offset it was shown at.
    key: (std::ops::Range<usize>, usize, Point<Pixels>),
}

impl FileEditor {
    pub(crate) fn expression_type_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.type_info = None;
        let Some((lang, _)) = self.jvm_style() else { return };
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        let targets = type_info::targets(lang, &text, selection.clone());
        let Some(first) = targets.first().cloned() else {
            // IntelliJ's error hint at the caret.
            return self.show_type_info(selection.start..selection.start, "No expression found".into(), false, cx);
        };
        let index = self.code_index.as_ref().map(|i| i.read(cx).index.clone());
        let typed: Vec<(Target, String)> = {
            let index = index.as_ref().and_then(|i| i.read().ok());
            let classes = |n: &str| self.class_texts(n, false, cx);
            // A name typed as the receiver of a member after it would be.
            let receiver = |at: usize, name: &str| {
                let index = index.as_deref()?;
                let probe = format!("{}{name}.x{}", &text[..at], &text[at..]);
                crate::index::nav::member_receivers(index, lang, &probe, at + name.len() + 1)?.into_iter().next()
            };
            // A function's name, not a class's.
            let is_function = |name: &str| {
                index.as_deref().is_some_and(|index| {
                    let mut kinds = index.symbols_named(name).map(|(_, _, s)| s.kind);
                    let (mut function, mut class) = (false, false);
                    for kind in kinds.by_ref() {
                        function |= kind.is_callable();
                        class |= kind.is_type();
                    }
                    function && !class
                })
            };
            targets.into_iter().filter_map(|t| type_info::type_of(lang, &text, &t, &classes, &receiver, &is_function).map(|ty| (t, ty))).collect()
        };
        match typed.len() {
            0 => self.show_type_info(first.range, "Type is unknown".into(), false, cx),
            1 => {
                let (target, ty) = typed.into_iter().next().unwrap();
                self.show_type_info(target.range, ty, true, cx);
            }
            _ => self.choose_type_info_expression(&text, typed, window, cx),
        }
    }

    /// Selects `range` and shows `text` above it.
    pub(super) fn show_type_info(&mut self, range: std::ops::Range<usize>, text: String, bold: bool, cx: &mut Context<Self>) {
        if !range.is_empty() {
            self.state.update(cx, |state, cx| state.set_selected_range(range.clone(), cx));
        }
        let state = self.state.read(cx);
        let key = (state.selected_range(), state.text().len(), state.scroll_offset());
        self.type_info = Some(Shown { at: range.start, text, bold, key });
        cx.notify();
    }

    pub(super) fn close_type_info(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.type_info.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// Drops the hint once the selection, the text or the scroll position
    /// moved.
    pub(super) fn expire_type_info(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = &self.type_info else { return };
        let state = self.state.read(cx);
        if (state.selected_range(), state.text().len(), state.scroll_offset()) != shown.key {
            self.type_info = None;
        }
    }

    /// The hint, above the expression's start.
    pub(super) fn render_type_info(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let shown = self.type_info.as_ref()?;
        let at = self.state.read(cx).range_to_bounds(&(shown.at..shown.at))?;
        let palette = cx.palette().clone();
        let popover = gpui_kit::component::ActiveTheme::theme(&**cx).popover;
        Some(
            deferred(
                anchored().anchor(gpui_kit::Anchor::BottomLeft).position(point(at.left() - px(4.), at.top() - px(2.))).snap_to_window_with_margin(px(8.)).child(
                    div()
                        .px_2()
                        .py_1()
                        .text_sm()
                        .text_color(palette.text)
                        .bg(popover)
                        .border_1()
                        .border_color(palette.border)
                        .rounded_md()
                        .shadow_md()
                        .whitespace_nowrap()
                        .when(shown.bold, |d| d.font_weight(FontWeight::BOLD))
                        .child(shown.text.clone()),
                ),
            )
            .with_priority(2),
        )
    }
}
