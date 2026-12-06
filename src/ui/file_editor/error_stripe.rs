//! IntelliJ's error stripe: a narrow column right of the editor's scroll
//! bar with a mark for each line that has an error or warning and for each
//! highlighted usage of the element at the caret, at its place in the
//! file. Clicking a mark (or anywhere) goes to that line.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::{
    Bounds, Context, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Styled as _, canvas, div, fill, point, px,
    size,
};

use super::FileEditor;
use crate::domain::diagnostics::Severity;
use crate::theme::ActivePalette as _;

pub const WIDTH: f32 = 10.;
/// A click this close (in pixels) to a mark goes to the mark's line.
const SNAP: f32 = 4.;

/// The marks of a file with `lines` lines in a stripe `height` high: the y
/// of each mark's line.
pub fn mark_y(line: u32, lines: u32, height: f32) -> f32 {
    line as f32 / lines.max(1) as f32 * height
}

/// The line a click at `y` goes to: the nearest mark's within [`SNAP`],
/// else the line at that place.
pub fn line_at(y: f32, height: f32, lines: u32, marks: &[u32]) -> u32 {
    let nearest = marks.iter().map(|&l| (l, (mark_y(l, lines, height) - y).abs())).filter(|(_, d)| *d <= SNAP).min_by(|a, b| a.1.total_cmp(&b.1));
    match nearest {
        Some((line, _)) => line,
        None => ((y / height.max(1.)) * lines as f32).clamp(0., lines.saturating_sub(1) as f32) as u32,
    }
}

impl FileEditor {
    pub(super) fn render_error_stripe(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.state.read(cx).text().lines_len().max(1) as u32;
        let dark = cx.palette().dark;
        let rgb = |hex: u32| -> Hsla { gpui_kit::rgb(hex).into() };
        // IntelliJ's ERROR_STRIPE_COLOR of each attribute, Dark / Light.
        let (error, warning, read, write) = if dark {
            (rgb(0xe55765), rgb(0xe9b34a), rgb(0x5b786a), rgb(0xba6387))
        } else {
            (rgb(0xe55765), rgb(0xc29e4a), rgb(0xd0a1ff), rgb(0xf0a8d2))
        };
        let mut marks: Vec<(u32, Hsla)> = self.caret_usages.lines.iter().map(|&(line, w)| (line, if w { write } else { read })).collect();
        // Problems last, so they're painted over usages.
        marks.extend(self.problems().into_iter().map(|p| (p.start.line, if p.severity == Severity::Error { error } else { warning })));
        let lines_of: Vec<u32> = marks.iter().map(|(l, _)| *l).collect();
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let at = bounds.clone();
        div()
            .id("editor-error-stripe")
            .w(px(WIDTH))
            .h_full()
            .flex_shrink_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    let b = at.get();
                    let line = line_at(f32::from(e.position.y - b.origin.y), f32::from(b.size.height), lines, &lines_of);
                    this.go_to(line, 0, window, cx);
                    this.focus(window, cx);
                }),
            )
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |b, _, window, _| {
                        let height = f32::from(b.size.height);
                        let x = b.origin.x + px(2.);
                        let w = b.size.width - px(4.);
                        for (line, color) in &marks {
                            let top = b.origin.y + px(mark_y(*line, lines, height));
                            window.paint_quad(fill(Bounds::new(point(x, top), size(w, px(3.))), *color));
                        }
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_snap_to_nearby_marks() {
        // 100 lines in 200px: a line every 2px.
        assert_eq!(mark_y(50, 100, 200.), 100.);
        assert_eq!(line_at(103., 200., 100, &[50, 90]), 50);
        assert_eq!(line_at(120., 200., 100, &[50, 90]), 60);
        assert_eq!(line_at(500., 200., 100, &[]), 99);
        assert_eq!(line_at(0., 200., 0, &[]), 0);
    }
}
