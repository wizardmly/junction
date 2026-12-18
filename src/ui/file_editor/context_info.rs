//! View › Context Info (Alt+Q, ⌃⇧Q on macOS), as IntelliJ's
//! `ShowContainerInfoHandler`: when the class or method around the caret
//! starts above the viewport, its header (`index::context_info`) floats
//! over the top of the editor, gutter and line numbers included, as
//! IntelliJ's editor fragment hint (a read-only copy of the text scrolled
//! to the header, so the gutter lines up with the editor's); pressed again, the next declaration out. It goes
//! away when the caret moves, the text changes, the view scrolls, or on
//! Escape or a click.

use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Pixels, Point, Styled as _, Window,
    actions, anchored, deferred, div, point, px,
};

use super::FileEditor;
use crate::index::context_info::{self, Header};
use crate::theme::ActivePalette as _;

actions!(file_editor, [ContextInfo]);

pub fn bindings(context: &'static str) -> [KeyBinding; 1] {
    [KeyBinding::new(if cfg!(target_os = "macos") { "ctrl-shift-q" } else { "alt-q" }, ContextInfo, Some(context))]
}

pub(super) struct Shown {
    header: Header,
    state: Entity<EditorState>,
    /// The caret, text length and scroll offset it was shown at.
    key: (usize, usize, Point<Pixels>),
}

impl FileEditor {
    pub(crate) fn context_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.context_info.take().map(|s| s.header.start);
        cx.notify();
        let Some(lang) = crate::index::lang::Lang::from_path(&self.path) else { return };
        let text = self.text(cx);
        let caret_line = self.state.read(cx).cursor_position().line;
        let chain = cx.background_spawn(async move { context_info::chain(lang, &text, caret_line) });
        cx.spawn_in(window, async move |this, cx| {
            let chain = chain.await;
            this.update_in(cx, |this, window, cx| this.show_context_info(&chain, shown, window, cx)).ok();
        })
        .detach();
    }

    fn show_context_info(&mut self, chain: &[Header], shown: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(line_height) = state.line_height() else { return };
        let top = f32::from(-state.scroll_offset().y);
        let line_height = f32::from(line_height);
        // IntelliJ's isDeclarationVisible: the first line's top is in view.
        let visible = |line: u32| state.display_row_of_line(line as usize) as f32 * line_height >= top - 0.5;
        let Some(header) = context_info::pick(chain, shown, visible) else { return };
        let key = (state.cursor(), state.text().len(), state.scroll_offset());
        let gutter_extra = state.gutter_extra();
        let view = crate::settings::Settings::get(cx).diff.clone();
        let text = self.text(cx);
        let language = super::language_for(&self.path);
        let tab = super::preview_tab_size(&self.path, language, &text, cx);
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language(language)
                .line_number(view.show_line_numbers)
                .indent_guides(view.show_indent_guides)
                .soft_wrap(false)
                .tab_size(tab)
                .default_value(text);
            state.set_readonly(true, cx);
            state.set_gutter_extra(gutter_extra, cx);
            state.set_scroll_offset(point(px(0.), px(-line_height * header.start as f32)), cx);
            state
        });
        self.context_info = Some(Shown { header, state, key });
        cx.notify();
    }

    pub(super) fn close_context_info(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.context_info.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// Drops the hint once the caret, the text or the scroll position moved
    /// (IntelliJ's HIDE_BY_ANY_KEY, HIDE_BY_TEXT_CHANGE, HIDE_BY_SCROLLING).
    pub(super) fn expire_context_info(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = &self.context_info else { return };
        let state = self.state.read(cx);
        if (state.cursor(), state.text().len(), state.scroll_offset()) != shown.key {
            self.context_info = None;
        }
    }

    /// The header over the top of the editor.
    pub(super) fn render_context_info(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let shown = self.context_info.as_ref()?;
        let state = self.state.read(cx);
        let input = state.input_bounds();
        let line_height = state.line_height()?;
        let background = state.editor_style().background;
        let border = cx.palette().border;
        let lines = (shown.header.end - shown.header.start + 1) as f32;
        let fragment = shown.state.clone();
        // The editor's own padding (gpui-component's Input, medium size):
        // the copy's text and gutter sit where the editor's do, and the
        // hint covers the top padding, which text scrolls under.
        let size = gpui_kit::component::Size::Medium;
        let (pad_left, pad_right, pad_y) = (size.input_px().min(px(6.)), size.input_px(), size.input_py());
        Some(
            deferred(
                anchored().position(point(input.left(), input.top() - pad_y)).child(
                    div()
                        .id("context-info")
                        .occlude()
                        .w(input.size.width)
                        .h(pad_y + line_height * lines + px(1.))
                        .relative()
                        .overflow_hidden()
                        .bg(background)
                        .border_b_1()
                        .border_color(border)
                        .shadow_md()
                        .text_size(px(crate::ui::diff_panes::font_size()))
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.close_context_info(cx);
                        }))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(-pad_left)
                                .w(input.size.width + pad_left + pad_right)
                                .h(line_height * lines + pad_y * 2.)
                                .child(Editor::new(&fragment).bordered(false).h_full().text_size(gpui_kit::px(crate::ui::diff_panes::font_size()))),
                        ),
                ),
            )
            .with_priority(1),
        )
    }
}
