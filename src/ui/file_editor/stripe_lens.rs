//! IntelliJ's code lens on the error stripe (`EditorFragmentRenderer`):
//! while the mouse is over the stripe at a line the editor doesn't show,
//! a preview of the code around that line pops up beside the stripe,
//! `PREVIEW_LINES` lines above and below it with their numbers and colors,
//! and the errors and warnings on those lines in boxes after their text.
//! The first one waits a moment; then it follows the mouse. Settings ›
//! Editor › General › Appearance › "Show code lens on scrollbar hover"
//! turns it off.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::highlighter::SyntaxHighlighter;
use gpui_kit::component::input::RopeExt as _;
use gpui_kit::component::{ActiveTheme as _, Rope};
use gpui_kit::{
    AnyElement, Context, HighlightStyle, Hsla, IntoElement, ParentElement as _, Pixels, SharedString, Styled as _, StyledText, Task, anchored, deferred, div, point,
    px,
};

use super::FileEditor;
use crate::theme::ActivePalette as _;

/// Lines shown above and below the hovered one (IntelliJ's `preview.lines`).
pub const PREVIEW_LINES: u32 = 5;
const DELAY: std::time::Duration = std::time::Duration::from_millis(300);

#[derive(Default)]
pub struct StripeLens {
    /// The hovered line and the mouse's y in the window, while it is a
    /// line the editor doesn't show.
    target: Option<(u32, Pixels)>,
    /// The stripe's left edge in the window.
    left: Pixels,
    shown: bool,
    task: Option<Task<()>>,
    content: Option<Rc<Content>>,
    highlighter: Option<(&'static str, SyntaxHighlighter)>,
}

impl StripeLens {
    /// Whether the mouse is at a line the lens is for (the stripe's marks
    /// then show no tooltips of their own, as in IntelliJ).
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
}

/// The previewed lines.
struct Content {
    first: u32,
    lines: Vec<Line>,
}

struct Line {
    text: SharedString,
    styles: Vec<(Range<usize>, HighlightStyle)>,
    /// The errors and warnings that end on this line.
    problems: Vec<String>,
}

/// The lines previewed around `line` in a file of `lines` lines.
pub fn preview_range(line: u32, lines: u32) -> Range<u32> {
    let last = lines.saturating_sub(1);
    let line = line.min(last);
    line.saturating_sub(PREVIEW_LINES)..(line + PREVIEW_LINES).min(last) + 1
}

/// `styles` of a text cut down to `range` of it, from 0.
pub fn clip_styles(styles: &[(Range<usize>, HighlightStyle)], range: &Range<usize>) -> Vec<(Range<usize>, HighlightStyle)> {
    styles
        .iter()
        .filter_map(|(r, s)| {
            let (start, end) = (r.start.max(range.start), r.end.min(range.end));
            (start < end).then(|| (start - range.start..end - range.start, *s))
        })
        .collect()
}

impl FileEditor {
    /// The mouse moved over the stripe at `line`, at `y` in the window; the
    /// stripe's left edge is at `left`.
    pub(super) fn stripe_hover(&mut self, line: u32, y: Pixels, left: Pixels, cx: &mut Context<Self>) {
        let enabled = crate::settings::Settings::get(cx).diff.show_code_lens;
        let visible = {
            let state = self.state.read(cx);
            state.visible_row_range().is_none_or(|rows| rows.contains(&state.display_row_of_line(line as usize)))
        };
        if !enabled || visible {
            self.hide_stripe_lens(cx);
            return;
        }
        let lens = &mut self.stripe_lens;
        let was = lens.target;
        lens.target = Some((line, y));
        lens.left = left;
        let first = preview_range(line, self.state.read(cx).text().lines_len().max(1) as u32).start;
        if self.stripe_lens.content.as_ref().is_none_or(|c| c.first != first) {
            self.stripe_lens.content = Some(Rc::new(self.lens_content(line, cx)));
        }
        if self.stripe_lens.shown {
            cx.notify();
        } else if was.is_none() {
            // The marks' tooltips go away at once.
            cx.notify();
            self.stripe_lens.task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(DELAY).await;
                this.update(cx, |this, cx| {
                    if this.stripe_lens.target.is_some() {
                        this.stripe_lens.shown = true;
                        cx.notify();
                    }
                })
                .ok();
            }));
        }
    }

    pub(super) fn hide_stripe_lens(&mut self, cx: &mut Context<Self>) {
        let lens = &mut self.stripe_lens;
        if lens.target.is_some() || lens.shown {
            lens.target = None;
            lens.shown = false;
            lens.task = None;
            cx.notify();
        }
        // The text may change before the next one.
        lens.content = None;
    }

    fn lens_content(&mut self, line: u32, cx: &mut Context<Self>) -> Content {
        let rope = self.state.read(cx).text().clone();
        let range = preview_range(line, rope.lines_len().max(1) as u32);
        let mut text = String::new();
        let mut spans = Vec::new();
        for l in range.clone() {
            let start = text.len();
            text.push_str(rope.slice_line(l as usize).to_string().trim_end_matches(['\r', '\n']));
            spans.push(start..text.len());
            text.push('\n');
        }
        let language = super::language_for(&self.path);
        let highlighter = match &mut self.stripe_lens.highlighter {
            Some((lang, h)) if *lang == language => h,
            slot => &mut slot.insert((language, SyntaxHighlighter::new(language))).1,
        };
        highlighter.update(None, &Rope::from_str(&text), None);
        let styles = highlighter.styles(&(0..text.len()), &*cx.theme().highlight_theme);
        let problems = self.problems();
        let lines = range
            .clone()
            .zip(spans)
            .map(|(l, span)| Line {
                text: SharedString::from(text[span.clone()].to_owned()),
                styles: clip_styles(&styles, &span),
                problems: problems.iter().filter(|p| p.end.line == l).map(|p| p.message.split_whitespace().collect::<Vec<_>>().join(" ")).collect(),
            })
            .collect();
        Content { first: range.start, lines }
    }

    /// The lens, left of the stripe and centered on the mouse.
    pub(super) fn render_stripe_lens(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let lens = &self.stripe_lens;
        let (line, y) = lens.target.filter(|_| lens.shown)?;
        let content = lens.content.clone()?;
        let palette = cx.palette().clone();
        let theme = cx.theme().clone();
        let style = &theme.highlight_theme.style;
        let (background, foreground) = (style.editor_background.unwrap_or(palette.panel), style.editor_foreground.unwrap_or(palette.text));
        let numbers = style.editor_line_number.unwrap_or(palette.text_secondary);
        let state = self.state.read(cx);
        let font_size = px(crate::settings::Settings::get(cx).editor_font_size());
        let line_height = state.line_height().unwrap_or(font_size * 1.4);
        // Over the editor, gutter included, like IntelliJ's.
        let width = (lens.left - state.input_bounds().origin.x - px(4.)).max(px(320.));
        let digits = (content.first as usize + content.lines.len()).to_string().len();
        // IntelliJ's MessageType.WARNING popup background.
        let (box_bg, box_border): (Hsla, Hsla) = if palette.dark {
            (gpui_kit::rgb(0x5c4d2e).into(), gpui_kit::rgb(0xc8c8c8).into())
        } else {
            (gpui_kit::rgb(0xfff8e3).into(), gpui_kit::rgb(0x808080).into())
        };
        let height = line_height * content.lines.len() as f32 + px(2.);
        // The hovered line across from the mouse.
        let above = line_height * (line.saturating_sub(content.first)) as f32 + line_height / 2.;
        let at = point(lens.left - width - px(4.), y - above);
        let rows = content.lines.iter().enumerate().map(|(ix, l)| {
            div()
                .flex()
                .items_center()
                .h(line_height)
                .flex_shrink_0()
                .child(div().flex_none().w(font_size * (0.6 * digits as f32 + 1.2)).pr(font_size * 0.6).text_right().text_color(numbers).child(format!("{}", content.first as usize + ix + 1)))
                .child(div().flex_none().whitespace_nowrap().child(StyledText::new(l.text.clone()).with_highlights(l.styles.clone())))
                .children(l.problems.iter().map(|p| {
                    div()
                        .flex_none()
                        .ml(px(9.))
                        .mr(px(4.))
                        .px(px(6.))
                        .h(line_height - px(2.))
                        .flex()
                        .items_center()
                        .whitespace_nowrap()
                        .text_size(font_size * 0.8)
                        .rounded(px(3.))
                        .border_1()
                        .border_color(box_border)
                        .bg(box_bg)
                        .text_color(palette.text)
                        .child(p.clone())
                }))
        });
        Some(
            deferred(
                anchored().position(at).snap_to_window_with_margin(px(4.)).child(
                    div()
                        .w(width)
                        .h(height)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .py(px(1.))
                        .bg(background)
                        .text_color(foreground)
                        .border_1()
                        .border_color(palette.border)
                        .rounded(px(2.))
                        .shadow_md()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(font_size)
                        .line_height(line_height)
                        .children(rows),
                ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_five_lines_each_way_within_the_file() {
        assert_eq!(preview_range(20, 100), 15..26);
        assert_eq!(preview_range(2, 100), 0..8);
        assert_eq!(preview_range(98, 100), 93..100);
        assert_eq!(preview_range(0, 1), 0..1);
        // A line past the end (the text got shorter) previews the end.
        assert_eq!(preview_range(500, 100), 94..100);
    }

    #[test]
    fn styles_are_cut_to_each_line() {
        let s = HighlightStyle::default();
        let styles = vec![(0..3, s), (5..12, s), (14..16, s)];
        assert_eq!(clip_styles(&styles, &(4..10)).into_iter().map(|(r, _)| r).collect::<Vec<_>>(), vec![1..6]);
        assert_eq!(clip_styles(&styles, &(10..20)).into_iter().map(|(r, _)| r).collect::<Vec<_>>(), vec![0..2, 4..6]);
    }
}
