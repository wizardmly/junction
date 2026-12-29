//! IntelliJ's error stripe: a narrow column right of the editor's scroll
//! bar with a mark for each line that has an error or warning, for each
//! highlighted usage of the element at the caret, for each match of the
//! open Find bar, for each TODO comment and for each bookmark, at its place in the file; thin marks down its left edge
//! show the lines changed since the last commit. Hovering a mark shows its
//! line and what is there; clicking a mark (or anywhere) goes to that line.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::RopeExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    Bounds, Context, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _,
    canvas, div, fill, point, px, relative, size,
};

use super::FileEditor;
use super::inspection_popup::InspectionPopup;
use crate::settings::HighlightingLevel;
use crate::domain::diagnostics::Severity;
use crate::theme::ActivePalette as _;
use crate::ui::as_icons as icons;

pub const WIDTH: f32 = 10.;
/// The stripe's marks start this far down, under the inspection widget.
const TOP: f32 = 22.;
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
        let rope = self.state.read(cx).text().clone();
        let lines = rope.lines_len().max(1) as u32;
        let palette = cx.palette();
        let dark = palette.dark;
        let (added, modified, deleted) = (palette.status_added, palette.status_modified, palette.status_deleted);
        let rgb = |hex: u32| -> Hsla { gpui_kit::rgb(hex).into() };
        // IntelliJ's ERROR_STRIPE_COLOR of each attribute, Dark / Light.
        let (error, warning, read, write, found, bookmark) = if dark {
            (rgb(0xe55765), rgb(0xe9b34a), rgb(0x5b786a), rgb(0xba6387), rgb(0x72d6d6), rgb(0xf7e9c6))
        } else {
            (rgb(0xe55765), rgb(0xc29e4a), rgb(0xd0a1ff), rgb(0xf0a8d2), rgb(0xc47233), rgb(0x000000))
        };
        // VCS changes as thin marks spanning their lines, like IntelliJ's
        // line status tracker.
        let mut changes: Vec<(u32, u32, Hsla)> = Vec::new();
        let mut tips: Vec<(u32, Hsla, String)> = Vec::new();
        for h in &self.hunks {
            let (color, what) = if h.new.is_empty() {
                (deleted, "Deleted lines")
            } else if h.old.is_empty() {
                (added, "Added lines")
            } else {
                (modified, "Modified lines")
            };
            changes.push((h.new.start as u32, h.new.end.max(h.new.start + 1) as u32, color));
            tips.push((h.new.start as u32, color, what.into()));
        }
        let mut marks: Vec<(u32, Hsla)> = Vec::new();
        if let Some(file) = self.bookmark_file() {
            for b in crate::bookmarks::Bookmarks::get(cx).of_file(&file) {
                let Some(line) = b.place() else { continue };
                marks.push((line, bookmark));
                tips.push((line, bookmark, b.mnemonic.map_or("Bookmark".into(), |m| format!("Bookmark {m}"))));
            }
        }
        let todo = rgb(if dark { 0x73ad2b } else { 0x54aae3 });
        for (line, says) in &self.todos.items {
            marks.push((*line, todo));
            tips.push((*line, todo, says.clone()));
        }
        let find = self.find.read(cx);
        if find.open {
            let len = rope.len();
            let mut last = None;
            for m in find.matches() {
                let line = rope.offset_to_point(m.start.min(len)).row as u32;
                if last != Some(line) {
                    marks.push((line, found));
                    tips.push((line, found, "Search result".into()));
                    last = Some(line);
                }
            }
        }
        for &(line, w) in &self.caret_usages.lines {
            let color = if w { write } else { read };
            marks.push((line, color));
            tips.push((line, color, if w { "Write usage" } else { "Usage" }.into()));
        }
        // Problems last, so they're painted over the rest.
        let (mut errors, mut warnings) = (0usize, 0usize);
        for p in self.problems() {
            let (color, kind) = if p.severity == Severity::Error {
                errors += 1;
                (error, "Error")
            } else {
                warnings += 1;
                (warning, "Warning")
            };
            marks.push((p.start.line, color));
            tips.push((p.start.line, color, format!("{kind}: {}", p.message)));
        }
        let lines_of: Vec<u32> = marks.iter().map(|(l, _)| *l).chain(changes.iter().map(|(l, _, _)| *l)).collect();
        let slots = buckets(tips.iter().map(|(l, _, _)| *l), lines);
        let tips = Rc::new(tips);
        let hover = slots.into_iter().map(|(slot, ixs)| {
            let (tips, rope) = (tips.clone(), rope.clone());
            div()
                .id(("error-stripe-tip", slot as usize))
                .absolute()
                .left_0()
                .w_full()
                .top(relative(slot as f32 / SLOTS as f32))
                .h(relative(1. / SLOTS as f32))
                .min_h(px(4.))
                .tooltip(move |window, cx| {
                    let (tips, rope, ixs) = (tips.clone(), rope.clone(), ixs.clone());
                    Tooltip::element(move |_, cx| tip_content(&tips, &ixs, &rope, cx)).build(window, cx)
                })
        });
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let at = bounds.clone();
        let hover_at = bounds.clone();
        let marks_area = div()
            .id("editor-error-stripe-marks")
            .absolute()
            .top(px(TOP))
            .bottom_0()
            .left_0()
            .right_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    let b = at.get();
                    let line = line_at(f32::from(e.position.y - b.origin.y), f32::from(b.size.height), lines, &lines_of);
                    this.go_to(line, 0, window, cx);
                    this.focus(window, cx);
                }),
            )
            // IntelliJ's code lens for lines out of view.
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let b = hover_at.get();
                if !b.contains(&e.position) {
                    return;
                }
                let line = line_at(f32::from(e.position.y - b.origin.y), f32::from(b.size.height), lines, &[]);
                this.stripe_hover(line, e.position.y, b.origin.x, cx);
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered {
                    this.hide_stripe_lens(cx);
                }
            }))
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |b, _, window, _| {
                        let height = f32::from(b.size.height);
                        for (start, end, color) in &changes {
                            let top = mark_y(*start, lines, height);
                            let h = (mark_y(*end, lines, height) - top).max(2.);
                            window.paint_quad(fill(Bounds::new(point(b.origin.x, b.origin.y + px(top)), size(px(2.), px(h))), *color));
                        }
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
            .when(!self.stripe_lens.active(), |el| el.children(hover));
        div()
            .id("editor-error-stripe")
            .relative()
            .w(px(WIDTH))
            .h_full()
            .flex_shrink_0()
            .child(marks_area)
            .child(self.render_traffic_light(errors, warnings, cx))
            .children(self.render_stripe_lens(cx))
    }

    /// IntelliJ's inspection widget above the stripe: an icon and a count
    /// for errors and for warnings, or a check when there are none (a click
    /// opens the Problems tool window, hovering shows its popup), then
    /// Previous / Next Highlighted Error while there are problems.
    fn render_traffic_light(&self, errors: usize, warnings: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.palette();
        let item = |icon: icons::AsIcon, count: usize| h_flex().gap_0p5().child(Icon::new(icon).xsmall()).child(count.to_string());
        let level = self.highlight_level();
        let compact = !crate::settings::Settings::get(cx).diff.show_inspection_widget;
        let editor = cx.entity().downgrade();
        let counts = h_flex()
            .id("editor-traffic-light")
            .h_full()
            .px_1()
            .gap_1p5()
            .rounded_sm()
            .hover(|s| s.bg(palette.hover))
            .cursor_pointer()
            // Compact View: only the most severe icon (IntelliJ's
            // `smallIconLabel` with the analyzer status icon).
            .when(compact && errors > 0, |el| el.child(Icon::new(icons::STATUS_ERROR).xsmall()))
            .when(compact && errors == 0 && warnings > 0, |el| el.child(Icon::new(icons::STATUS_WARNING).xsmall()))
            .when(!compact && errors > 0, |el| el.child(item(icons::STATUS_ERROR, errors)))
            .when(!compact && warnings > 0, |el| el.child(item(icons::STATUS_WARNING, warnings)))
            // Highlighting None: IntelliJ's "traffic off" icon.
            .when(errors == 0 && warnings == 0, |el| {
                el.child(Icon::new(if level == HighlightingLevel::None { icons::INSPECTIONS_TRAFFIC_OFF } else { icons::STATUS_SUCCESS }).xsmall())
            })
            // IntelliJ's TrafficLightPopup, which the mouse can move into.
            .hoverable_tooltip(move |_, cx| gpui_kit::AppContext::new(cx, |_| InspectionPopup::new(editor.clone(), errors, warnings, level)).into())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, window, cx| window.dispatch_action(Box::new(crate::ui::workspace::ToggleProblemsWindow), cx));
        // IntelliJ's Previous / Next Highlighted Error next to the counts,
        // while there are problems (`withNavigation`).
        let hover = palette.hover;
        let arrow = |id: &'static str, icon: icons::AsIcon, tip: &'static str, forward: bool| {
            div()
                .id(id)
                .h_full()
                .px_0p5()
                .flex()
                .items_center()
                .rounded_sm()
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .child(Icon::new(icon).xsmall())
                .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, window, cx| this.goto_error(forward, window, cx)))
        };
        let problems = !compact && errors + warnings > 0;
        h_flex()
            .absolute()
            .top(px(2.))
            .right(px(2.))
            .h(px(TOP - 4.))
            .text_xs()
            .text_color(palette.text_secondary)
            .bg(palette.panel)
            .rounded_sm()
            .child(counts)
            .when(problems, |el| {
                el.child(arrow("editor-previous-problem", icons::CHEVRON_UP, "Previous Highlighted Error  Shift+F2", false))
                    .child(arrow("editor-next-problem", icons::CHEVRON_DOWN, "Next Highlighted Error  F2", true))
            })
    }
}

/// The tooltip for the marks `ixs` of `tips`: per line (at most a few),
/// the line's number and text, then a row for each mark on it.
fn tip_content(tips: &[(u32, Hsla, String)], ixs: &[usize], rope: &gpui_kit::component::input::Rope, cx: &gpui_kit::App) -> impl IntoElement + use<> {
    let muted = cx.palette().text_secondary;
    let mut lines: Vec<u32> = ixs.iter().map(|&ix| tips[ix].0).collect();
    lines.sort_unstable();
    lines.dedup();
    let more = lines.len().saturating_sub(MAX_TIP_LINES);
    lines.truncate(MAX_TIP_LINES);
    let mut col = div().flex().flex_col().gap_1().max_w(px(520.));
    for line in lines {
        let text: String = if (line as usize) < rope.lines_len() { rope.slice_line(line as usize).to_string() } else { String::new() };
        let text = text.trim();
        let text: String = if text.chars().count() > 80 { format!("{}…", text.chars().take(80).collect::<String>()) } else { text.to_string() };
        col = col.child(div().flex().gap_2().child(div().text_color(muted).child(format!("{}", line + 1))).child(text));
        for &ix in ixs.iter().filter(|&&ix| tips[ix].0 == line) {
            let (_, color, what) = &tips[ix];
            col = col.child(div().flex().items_center().gap_2().pl_2().child(div().size(px(8.)).flex_shrink_0().bg(*color)).child(what.clone()));
        }
    }
    if more > 0 {
        col = col.child(div().text_color(muted).child(format!("{more} more lines")));
    }
    col
}

/// How many hover slots the stripe is cut into.
const SLOTS: u32 = 200;
const MAX_TIP_LINES: usize = 4;

/// The marks on `lines` grouped by hover slot: the slot of a mark on line
/// `l` of a file with `lines` lines is `l * SLOTS / lines`. Ordered by slot.
pub fn buckets(marks: impl Iterator<Item = u32>, lines: u32) -> Vec<(u32, Vec<usize>)> {
    let mut by: std::collections::BTreeMap<u32, Vec<usize>> = std::collections::BTreeMap::new();
    for (ix, line) in marks.enumerate() {
        let slot = (line as u64 * SLOTS as u64 / lines.max(1) as u64).min(SLOTS as u64 - 1) as u32;
        by.entry(slot).or_default().push(ix);
    }
    by.into_iter().collect()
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

    #[test]
    fn marks_group_into_hover_slots() {
        // 1000 lines in 200 slots: five lines a slot.
        assert_eq!(buckets([0, 4, 5, 999].into_iter(), 1000), vec![(0, vec![0, 1]), (1, vec![2]), (199, vec![3])]);
        // Past the end (a stale mark) lands in the last slot.
        assert_eq!(buckets([12].into_iter(), 10), vec![(199, vec![0])]);
    }
}
