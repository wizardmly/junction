//! Sticky Lines (Settings › Editor › General › Sticky Lines, on by
//! default as in Android Studio): while a scope's body is scrolled
//! through, its first line stays pinned over the top of the editor, as
//! IntelliJ's `StickyLinesPanel`. Which scopes and where they sit are
//! `index::sticky_lines`; here they are found off the main thread after
//! each edit and drawn with the editor's own highlighting, line numbers
//! and font. A click goes to the line, the wheel scrolls the editor, and
//! the right button opens IntelliJ's `EditorStickyLinesSettings` group
//! (Configure Sticky Lines…, Disable for <language>, Disable).

use std::rc::Rc;

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, ScrollWheelEvent,
    StyledText, Styled as _, anchored, deferred, div, point, prelude::FluentBuilder as _,
};

use super::FileEditor;
use crate::index::sticky_lines;
use crate::theme::ActivePalette as _;

impl FileEditor {
    /// Finds the file's scopes again, `debounce`d while typing.
    pub(super) fn update_sticky_lines(&mut self, debounce: bool, cx: &mut Context<Self>) {
        let lang = crate::index::lang::Lang::from_path(&self.path);
        let view = &crate::settings::Settings::get(cx).diff;
        let lang_off = lang.is_some_and(|l| view.sticky_lines_off.iter().any(|k| k == l.key()));
        if !view.sticky_lines || lang_off || self.image.is_some() || lang.is_none() {
            self.sticky_scopes = Rc::default();
            self.sticky_task = None;
            return;
        }
        let Some(lang) = lang else { return };
        self.sticky_task = Some(cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
            }
            let Ok(text) = this.update(cx, |this, cx| this.text(cx)) else { return };
            let scopes = cx.background_spawn(async move { sticky_lines::scopes(lang, &text) }).await;
            this.update(cx, |this, cx| {
                this.sticky_scopes = Rc::new(scopes);
                cx.notify();
            })
            .ok();
        }));
    }

    /// The pinned lines over the top of the editor. The editor keeps the
    /// caret out from under them (`set_top_inset`), as IntelliJ's scrolling
    /// takes the sticky panel's height off the view.
    pub(super) fn render_sticky_lines(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let panel = self.sticky_panel(cx);
        let inset = panel.as_ref().map_or(gpui_kit::px(0.), |(_, inset)| *inset);
        self.state.update(cx, |state, _| state.set_top_inset(inset));
        panel.map(|(panel, _)| panel)
    }

    fn sticky_panel(&self, cx: &mut Context<Self>) -> Option<(impl IntoElement + use<>, gpui_kit::Pixels)> {
        if self.sticky_scopes.is_empty() || !crate::settings::Settings::get(cx).diff.sticky_lines {
            return None;
        }
        let state = self.state.read(cx);
        let line_height = state.line_height()?;
        let lh = f32::from(line_height);
        let input = state.input_bounds();
        let scroll = state.scroll_offset();
        let top = f32::from(-scroll.y) / lh;
        let rows = f32::from(input.size.height) / lh;
        let limit = crate::settings::Settings::get(cx).diff.sticky_lines_limit.clamp(1, 20);
        let pinned = sticky_lines::pinned(&self.sticky_scopes, top, rows, limit, |line| state.display_row_of_line(line as usize) as u32);
        if pinned.is_empty() {
            return None;
        }
        let rope = state.text();
        // Where the text and the line numbers sit, as the editor lays them out.
        let text_left = state.visible_row_range().and_then(|rows| {
            let at = rope.line_start_offset(rows.start.min(rope.lines_len().saturating_sub(1)));
            state.range_to_bounds(&(at..at)).map(|b| b.left())
        })?;
        let text_area = text_left - scroll.x - input.left();
        let numbers_right = state.gutter_extra_left().map(|x| x - input.left());
        let show_numbers = crate::settings::Settings::get(cx).diff.show_line_numbers;
        let style = state.editor_style();
        let (background, foreground, muted) = (style.background, cx.palette().editor_text, style.muted_foreground);
        // Opaque, so a line sliding out underneath doesn't show through.
        let hover = background.blend(cx.palette().hover);
        let theme = gpui_kit::component::ActiveTheme::theme(&**cx);
        let (font, font_size) = (theme.mono_font_family.clone(), gpui_kit::px(crate::ui::diff_panes::font_size()));
        let height = pinned.iter().map(|p| p.y + 1.).fold(0., f32::max);
        // The editor's top padding (gpui-component's Input, medium size):
        // text scrolls under it, so the panel covers it too.
        let pad = gpui_kit::component::Size::Medium.input_py();
        // Drawn last to first: a line being pushed out slides under the
        // one above it, as in IntelliJ.
        let rows: Vec<_> = pinned
            .iter()
            .enumerate()
            .rev()
            .map(|(ix, p)| {
                let start = rope.line_start_offset(p.line as usize);
                let text = rope.slice_line(p.line as usize).to_string();
                let end = start + text.len();
                let highlights: Vec<_> = state
                    .syntax_styles(start..end)
                    .into_iter()
                    .filter_map(|(range, style)| {
                        let (a, b) = (range.start.max(start) - start, range.end.min(end).saturating_sub(start));
                        (a < b && text.is_char_boundary(a) && text.is_char_boundary(b)).then_some((a..b, style))
                    })
                    .collect();
                let (line, slot) = (p.line, p.y);
                div()
                    .id(("sticky-line", ix))
                    .absolute()
                    .top(pad + line_height * p.y)
                    .left_0()
                    .w(input.size.width)
                    .h(line_height)
                    // On each line, so the panel's context menu keeps the UI font.
                    .font_family(font.clone())
                    .text_size(font_size)
                    .line_height(line_height)
                    .bg(background)
                    .hover(move |s| s.bg(hover))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.go_to_sticky_line(line, slot, window, cx);
                    }))
                    .when_some(numbers_right.filter(|_| show_numbers), |el, right| {
                        el.child(div().absolute().top_0().left_0().w(right).h(line_height).flex().justify_end().items_center().text_color(muted).child((line + 1).to_string()))
                    })
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left(text_area)
                            .right_0()
                            .h(line_height)
                            .overflow_hidden()
                            .child(div().ml(scroll.x).h(line_height).flex().items_center().whitespace_nowrap().text_color(foreground).child(StyledText::new(text).with_highlights(highlights))),
                    )
            })
            .collect();
        let state = self.state.clone();
        let lang = crate::index::lang::Lang::from_path(&self.path);
        Some((
            deferred(
                anchored().position(point(input.left(), input.top() - pad)).child(
                    div()
                        .id("sticky-lines")
                        .occlude()
                        .relative()
                        .w(input.size.width)
                        .h(pad + line_height * height)
                        .bg(background)
                        .shadow_md()
                        .on_scroll_wheel(move |event: &ScrollWheelEvent, _, cx| {
                            state.update(cx, |state, cx| {
                                let delta = event.delta.pixel_delta(line_height);
                                state.set_scroll_offset(state.scroll_offset() + delta, cx);
                            });
                        })
                        .children(rows)
                        .context_menu(move |menu, _, _| {
                            let menu = menu.item(PopupMenuItem::new("Configure Sticky Lines…").on_click(|_, window, cx| {
                                crate::ui::settings_dialog::open_page(None, "General", window, cx);
                            }));
                            let menu = match lang {
                                Some(lang) => menu.item(PopupMenuItem::new(format!("Disable for {}", lang.name())).on_click(move |_, _, cx| {
                                    crate::settings::Settings::update(cx, |s| s.diff.sticky_lines_off.push(lang.key().to_owned()));
                                })),
                                None => menu,
                            };
                            menu.item(PopupMenuItem::new("Disable").on_click(|_, _, cx| {
                                crate::settings::Settings::update(cx, |s| s.diff.sticky_lines = false);
                            }))
                        }),
                ),
            )
            .with_priority(0),
            line_height * height,
        ))
    }

    /// A click on a pinned line: the caret goes to the line's text and the
    /// line shows where it was pinned, as IntelliJ's sticky line navigation.
    fn go_to_sticky_line(&mut self, line: u32, slot: f32, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let text = state.text().slice_line(line as usize).to_string();
            let column = text.len() - text.trim_start().len();
            let character = text[..column].encode_utf16().count() as u32;
            let row = state.display_row_of_line(line as usize) as f32;
            let Some(line_height) = state.line_height() else { return };
            state.set_cursor_position(gpui_kit::component::input::Position { line, character }, window, cx);
            let x = state.scroll_offset().x;
            state.set_scroll_offset(point(x, -line_height * (row - slot.floor()).max(0.)), cx);
        });
    }
}
