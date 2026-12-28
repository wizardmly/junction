use crate::input::InputModeKind;
use gpui::{Context, Pixels, Point, Window, px};
use sum_tree::Bias;

use crate::input::{
    CaretScroll, InputBaseState, MoveDown, MoveEnd, MoveHome, MoveLeft, MovePageDown, MovePageUp, MoveRight, SelectPageDown, SelectPageUp,
    MoveToEnd, MoveToNextWord, MoveToPreviousWord, MoveToStart, MoveUp, RopeExt as _,
    cursor::CursorSelection,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveDirection {
    Up,
    Down,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Compute the column anchor for the given `offset`. Wrap/fold-aware.
    pub(super) fn preferred_column_for(&self, offset: usize) -> Option<(Pixels, usize)> {
        self.preferred_column_for_with_affinity(offset, false)
    }

    /// Like [`Self::preferred_column_for`], but resolves an offset on a soft wrap
    /// boundary to the row the caret is drawn on.
    pub(super) fn preferred_column_for_with_affinity(
        &self,
        offset: usize,
        line_end_affinity: bool,
    ) -> Option<(Pixels, usize)> {
        let last_layout = self.last_layout.as_ref()?;
        let point = self.text.offset_to_point(offset);
        let line = last_layout.line(point.row)?;
        let pos = line.position_for_index(point.column, last_layout, line_end_affinity)?;
        Some((pos.x, point.column))
    }

    /// The line-end affinity that applies to `sel`. Only the active cursor
    /// carries one; every other cursor sits at the start of its row.
    pub(super) fn line_end_affinity_for(&self, sel: &CursorSelection) -> bool {
        sel.id == self.active_selection().id && self.cursor_line_end_affinity
    }

    /// The line-end affinity for a cursor known only by its offset. Cursors never share an
    /// offset, so this is the active cursor's affinity when `offset` is where it sits.
    pub(super) fn line_end_affinity_at(&self, offset: usize) -> bool {
        offset == self.cursor() && self.cursor_line_end_affinity
    }

    /// Called after moving the cursor. Updates the active selection's
    /// `column_anchor` if we know where the cursor now is.
    pub(super) fn update_preferred_column(&mut self) {
        let anchor =
            self.preferred_column_for_with_affinity(self.cursor(), self.cursor_line_end_affinity);
        self.active_selection_mut().column_anchor = anchor;
    }

    /// Move the cursor to the given offset.
    ///
    /// The offset is the UTF-8 offset.
    ///
    /// Ensure the offset use self.next_boundary or self.previous_boundary to get the correct offset.
    pub(crate) fn move_to(
        &mut self,
        offset: usize,
        direction: Option<MoveDirection>,
        cx: &mut Context<Self>,
    ) {
        self.move_to_with_affinity(offset, direction, false, cx);
    }

    /// Like [`Self::move_to`], but also carries the caret's line-end affinity.
    ///
    /// A soft wrap boundary is one offset shared by the end of one visual line and the start of
    /// the next, so the offset alone cannot say where to draw the caret. Callers that resolved
    /// the offset from a visual position -- a click, a drag, a vertical move -- already know
    /// which of the two rows the user meant, and pass it here. Taking it in the same call as the
    /// move is what keeps the two from drifting apart.
    pub(crate) fn move_to_with_affinity(
        &mut self,
        offset: usize,
        direction: Option<MoveDirection>,
        line_end_affinity: bool,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.selections.remove_all_but_active();
        let offset = self.cursor_boundary(offset, Bias::Left);
        self.cursor_line_end_affinity = line_end_affinity;
        self.set_cursor_to(offset);
        self.scroll_to(offset, direction, cx);
        self.pause_blink_cursor(cx);
        self.update_preferred_column();
        M::hide_context_menu(self, cx);
        // Junction: the caret moving closes the hover popup.
        M::close_hover_popup(self, cx);
        M::clear_inline_completion(self, cx);
        cx.notify()
    }

    /// Compute the target offset when moving a cursor at `offset` vertically by
    /// `move_lines`, honoring the remembered `column_anchor`. Wrap/fold-aware.
    ///
    /// Returns the new offset together with the line-end affinity the caret
    /// should carry there.
    pub(super) fn vertical_target(
        &self,
        offset: usize,
        column_anchor: Option<(Pixels, usize)>,
        line_end_affinity: bool,
        move_lines: isize,
    ) -> (usize, bool) {
        let Some(last_layout) = &self.last_layout else {
            return (offset, line_end_affinity);
        };

        // Start from the row the caret is drawn on, not the row the raw offset falls in: on a
        // soft wrap boundary those are two different rows.
        let mut display_point = self
            .display_map
            .offset_to_wrap_display_point_with_affinity(offset, line_end_affinity);

        // Convert wrap row → display row (skips folded rows), move, then convert back
        let current_display_row = self
            .display_map
            .wrap_row_to_display_row(display_point.row)
            .unwrap_or_else(|| {
                self.display_map
                    .nearest_visible_display_row(display_point.row)
            });
        let max_display_row = self.display_map.display_row_count().saturating_sub(1);
        let target_display_row = current_display_row
            .saturating_add_signed(move_lines)
            .min(max_display_row);
        let target_wrap_row = self
            .display_map
            .display_row_to_wrap_row(target_display_row)
            .unwrap_or(display_point.row);

        display_point.row = target_wrap_row;
        display_point.column = 0;
        let mut new_offset = self.display_map.wrap_display_point_to_offset(display_point);

        let column_anchor = column_anchor
            .or_else(|| self.preferred_column_for_with_affinity(offset, line_end_affinity));
        let mut new_affinity = false;
        if let Some((preferred_x, column)) = column_anchor {
            // Get display point again to update local_row.
            let mut next_display_point = self.display_map.offset_to_wrap_display_point(new_offset);
            next_display_point.column = 0;
            let next_point = self
                .display_map
                .wrap_display_point_to_point(next_display_point);
            let line_start_offset = self.text.line_start_offset(next_point.row);

            // If in visible range, prefer to use position to get column.
            if let Some(line) = last_layout.line(next_point.row) {
                if let Some((x, line_end_affinity)) = line.closest_index_for_position(
                    Point {
                        x: preferred_x,
                        y: next_display_point.local_row * last_layout.line_height,
                    },
                    last_layout,
                ) {
                    new_offset = line_start_offset + x;
                    // Landing on a wrap boundary means the preferred column pointed past the
                    // last glyph of the target row, so the caret stays on that row.
                    new_affinity = line_end_affinity;
                }
            } else {
                // Not in visible range, use column directly.
                let max_line_len = self.text.slice_line(next_point.row).len();
                new_offset = line_start_offset + column.min(max_line_len);
            }
        }

        (new_offset, new_affinity)
    }

    /// Extend to the document edge when there is no further visual row. Plain
    /// movement retains its column there, but selection must still reach the
    /// remaining text on the first or last row.
    pub(super) fn vertical_selection_target(
        &self,
        offset: usize,
        column_anchor: Option<(Pixels, usize)>,
        line_end_affinity: bool,
        move_lines: isize,
    ) -> (usize, bool) {
        let target = self.vertical_target(offset, column_anchor, line_end_affinity, move_lines);
        if self.last_layout.is_some() {
            let row = |offset, affinity| {
                self.display_map
                    .offset_to_wrap_display_point_with_affinity(offset, affinity)
                    .row
            };
            if row(offset, line_end_affinity) == row(target.0, target.1) {
                return (if move_lines < 0 { 0 } else { self.text.len() }, false);
            }
        }
        target
    }

    /// Move every cursor through `f`, which maps each selection to a
    /// `(new_offset, column_anchor, line_end_affinity)`, collapsing each to a
    /// cursor. Overlapping cursors are merged, then the standard post-move
    /// sequence runs. Only the active cursor's affinity is kept, see
    /// [`Self::move_to_with_affinity`].
    pub(super) fn move_all_cursors(
        &mut self,
        f: impl Fn(&Self, &CursorSelection) -> (usize, Option<(Pixels, usize)>, bool),
        direction: Option<MoveDirection>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        let mut active_affinity = false;
        let new_selections: Vec<CursorSelection> = self
            .selections
            .iter()
            .map(|sel| {
                let (offset, anchor, line_end_affinity) = f(self, sel);
                if sel.id == self.active_selection().id {
                    active_affinity = line_end_affinity;
                }
                let mut new_sel = *sel;
                let offset = self.cursor_boundary(offset, Bias::Left);
                let offset = self.step_out_of_collapsed_fold(offset, sel.cursor_offset());
                new_sel.place_at(offset, anchor);
                new_sel
            })
            .collect();
        self.selections.replace_all(new_selections);
        self.selections.merge_overlapping();

        self.cursor_line_end_affinity = active_affinity;
        self.scroll_to(self.cursor(), direction, cx);
        self.pause_blink_cursor(cx);
        M::hide_context_menu(self, cx);
        M::clear_inline_completion(self, cx);
        cx.notify();
    }

    /// Move every cursor vertically by `move_lines`.
    ///
    /// When `collapse` is set, a non-empty selection first collapses to just
    /// outside its start (up) or end (down) before moving, otherwise the cursor
    /// offset is used.
    fn move_vertical(
        &mut self,
        move_lines: isize,
        collapse: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_single_line() {
            return;
        }
        self.pause_blink_cursor(cx);

        let direction = if move_lines < 0 {
            MoveDirection::Up
        } else {
            MoveDirection::Down
        };

        self.move_all_cursors(
            move |s, sel| {
                let (effective, anchor, affinity) = if sel.is_empty() || !collapse {
                    (
                        sel.cursor_offset(),
                        sel.column_anchor,
                        s.line_end_affinity_for(sel),
                    )
                } else if move_lines < 0 {
                    let e = s.previous_boundary(sel.start.saturating_sub(1));
                    (e, s.preferred_column_for(e), false)
                } else {
                    let e = s.next_boundary(sel.end.saturating_sub(1));
                    let affinity = s.line_end_affinity_at(e);
                    (
                        e,
                        s.preferred_column_for_with_affinity(e, affinity),
                        affinity,
                    )
                };
                let anchor =
                    anchor.or_else(|| s.preferred_column_for_with_affinity(effective, affinity));
                let (offset, affinity) = s.vertical_target(effective, anchor, affinity, move_lines);
                (offset, anchor, affinity)
            },
            Some(direction),
            window,
            cx,
        );
    }

    pub(super) fn left(&mut self, _: &MoveLeft, window: &mut Window, cx: &mut Context<Self>) {
        // With a lone cursor at the very start there is nowhere to move.
        // Propagate the keystroke so an ancestor (e.g. a navigable command
        // palette) can act on it. This is harmless when nothing is bound there.
        // With multiple cursors the others can still move, so only the
        // single-cursor case propagates.
        if self.selections.is_single() && self.active_selection().is_empty() && self.cursor() == 0 {
            cx.propagate();
            return;
        }

        // Junction: an open completion list follows the caret in its word.
        let listed = M::completion_passes(self, false);
        self.move_all_cursors(
            |s, sel| {
                let offset = if sel.is_empty() {
                    s.previous_boundary(sel.cursor_offset())
                } else {
                    sel.start
                };
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
        if let Some(passed) = listed {
            M::refilter_completion(self, passed, window, cx);
        }
    }

    pub(super) fn right(&mut self, _: &MoveRight, window: &mut Window, cx: &mut Context<Self>) {
        // Mirror `left`: a lone cursor at the end of the text has nowhere to
        // move, so let the keystroke bubble to an ancestor.
        if self.selections.is_single()
            && self.active_selection().is_empty()
            && self.cursor() == self.text.len()
        {
            cx.propagate();
            return;
        }

        // Junction: an open completion list follows the caret in its word.
        let listed = M::completion_passes(self, true);
        self.move_all_cursors(
            |s, sel| {
                let offset = if sel.is_empty() {
                    s.next_boundary(sel.cursor_offset())
                } else {
                    sel.end
                };
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
        if let Some(passed) = listed {
            M::refilter_completion(self, passed, window, cx);
        }
    }

    pub(super) fn up(&mut self, action: &MoveUp, window: &mut Window, cx: &mut Context<Self>) {
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }

        self.move_vertical(-1, true, window, cx);
    }

    pub(super) fn down(&mut self, action: &MoveDown, window: &mut Window, cx: &mut Context<Self>) {
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }

        self.move_vertical(1, true, window, cx);
    }

    pub(super) fn page_up(&mut self, action: &MovePageUp, window: &mut Window, cx: &mut Context<Self>) {
        // Junction: in an open completion list these page through it.
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }
        self.page(false, false, window, cx);
    }

    pub(super) fn page_down(
        &mut self,
        action: &MovePageDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Junction: in an open completion list these page through it.
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }
        self.page(true, false, window, cx);
    }

    pub(super) fn select_page_up(&mut self, _: &SelectPageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.page(false, true, window, cx);
    }

    pub(super) fn select_page_down(&mut self, _: &SelectPageDown, window: &mut Window, cx: &mut Context<Self>) {
        self.page(true, true, window, cx);
    }

    /// Junction: IntelliJ's Page Up / Down (`EditorActionUtil.moveCaretPageUp`
    /// / `moveCaretPageDown`): the view scrolls by the rows that fit in it,
    /// to a row's top and not past the text, then every caret moves as many
    /// rows, so it keeps its place on screen. `select` extends the
    /// selections (Page Up / Down with Selection); in column mode the block
    /// grows by the page.
    pub(super) fn page(&mut self, down: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_single_line() {
            return;
        }
        let Some(line_height) = self.last_layout.as_ref().map(|l| l.line_height) else {
            return;
        };
        let rows = (self.input_bounds.size.height / line_height).floor().max(1.) as isize;
        let rows = if down { rows } else { -rows };
        let mut offset = self
            .deferred_scroll_offset
            .take()
            .unwrap_or_else(|| self.scroll_handle.offset());
        let top = -offset.y + line_height * rows as f32;
        offset.y = -(line_height * (top / line_height).floor());
        self.update_scroll_offset(Some(offset), cx);
        if !select {
            return self.move_vertical(rows, false, window, cx);
        }
        if self.column_mode {
            return self.grow_column_block(rows, 0, cx);
        }
        self.select_all_cursors_to_with_affinity(
            |s, sel| {
                s.vertical_selection_target(
                    sel.cursor_offset(),
                    sel.column_anchor,
                    s.line_end_affinity_for(sel),
                    rows,
                )
            },
            true,
            cx,
        );
    }

    pub(super) fn home(&mut self, _: &MoveHome, window: &mut Window, cx: &mut Context<Self>) {
        self.move_all_cursors(
            |s, sel| {
                let offset = s.smart_start_of_line_at(sel.cursor_offset(), s.line_end_affinity_for(sel));
                (offset, s.preferred_column_for(offset), false)
            },
            Some(MoveDirection::Up),
            window,
            cx,
        );
    }

    pub(super) fn end(&mut self, _: &MoveEnd, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((range, indent)) = self.end_on_blank_line() {
            let before = *self.active_selection();
            let changed = self.text.slice(range.clone()).to_string() != indent;
            if changed {
                self.undo_manager.break_transaction_coalescing();
                self.replace_text_in_ranges(&[(range.clone(), indent.clone())], window, cx);
            }
            self.set_cursor_to(range.start + indent.len());
            self.update_preferred_column();
            if changed {
                self.undo_manager.record_selections(vec![before], self.selections.iter().copied().collect());
            }
            self.pause_blink_cursor(cx);
            cx.notify();
            return;
        }
        self.move_all_cursors(
            |s, sel| {
                let affinity = s.line_end_affinity_for(sel);
                let offset = s.smart_end_of_line_at(sel.cursor_offset(), affinity);
                // The caret belongs at the end of the visual row it is on.
                let at_end = offset == s.end_of_line_at(sel.cursor_offset(), affinity);
                (offset, s.preferred_column_for(offset), at_end)
            },
            Some(MoveDirection::Down),
            window,
            cx,
        );
    }

    pub(super) fn move_to_start(
        &mut self,
        _: &MoveToStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(0, None, cx);
    }

    pub(super) fn move_to_end(&mut self, _: &MoveToEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.text.len(), None, cx);
    }

    pub(super) fn move_to_previous_word(
        &mut self,
        _: &MoveToPreviousWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_all_cursors(
            |s, sel| {
                let offset = s.previous_start_of_word_at(sel.cursor_offset());
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
    }

    pub(super) fn move_to_next_word(
        &mut self,
        _: &MoveToNextWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_all_cursors(
            |s, sel| {
                let offset = s.next_end_of_word_at(sel.cursor_offset());
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
    }

    /// Junction: scroll the viewport by `lines` display rows (negative is
    /// up), leaving the carets where they are -- IntelliJ's Scroll Up /
    /// Scroll Down (`EditorActionUtil.scrollRelatively` without moving the
    /// caret).
    pub fn scroll_by_lines(&mut self, lines: isize, cx: &mut Context<Self>) {
        if self.is_single_line() || lines == 0 {
            return;
        }
        let Some(line_height) = self.last_layout.as_ref().map(|l| l.line_height) else {
            return;
        };
        let mut offset = self
            .deferred_scroll_offset
            .take()
            .unwrap_or_else(|| self.scroll_handle.offset());
        offset.y -= line_height * lines as f32;
        self.update_scroll_offset(Some(offset), cx);
    }

    /// Junction: IntelliJ's Scroll to Center (`ScrollToCenterAction`, scroll
    /// type `CENTER` in `ScrollPositionCalculatorImpl`): the caret's row to a
    /// third of the way down the view (IntelliJ's historical center), or to
    /// the middle when that would hide the scroll offset's rows above it;
    /// the carets stay.
    pub fn scroll_caret_to_center(&mut self, cx: &mut Context<Self>) {
        if self.is_single_line() {
            return;
        }
        let Some(line_height) = self.last_layout.as_ref().map(|l| l.line_height) else {
            return;
        };
        let top = self.caret_center_top(line_height, self.input_bounds.size.height);
        let mut offset = self
            .deferred_scroll_offset
            .take()
            .unwrap_or_else(|| self.scroll_handle.offset());
        offset.y = -top.max(px(0.));
        self.update_scroll_offset(Some(offset), cx);
    }

    /// Junction: IntelliJ's navigation scroll (`OpenFileDescriptor` runs
    /// `scrollToCaret` in `runWhenLoaded`): the caret's row to where
    /// `scroll_caret_to_center` puts it, decided at the next layout with
    /// that frame's viewport, so a file just opened, or an editor shown
    /// again at another height, scrolls by its real size. `always` is
    /// `ScrollType.CENTER` (scroll even when the caret is in view);
    /// otherwise only a caret out of view (or within the scroll offset of
    /// an edge) scrolls, as `MAKE_VISIBLE`.
    pub fn scroll_caret_to_center_on_layout(&mut self, always: bool, cx: &mut Context<Self>) {
        let kind = if always { CaretScroll::Center } else { CaretScroll::MakeVisible };
        self.scroll_caret_on_layout(kind, cx);
    }

    /// Junction: a scroll to the caret of the given kind, decided at the
    /// next layout (see `scroll_caret_to_center_on_layout`). A `Center`
    /// already waiting stays.
    pub fn scroll_caret_on_layout(&mut self, kind: CaretScroll, cx: &mut Context<Self>) {
        if self.is_single_line() {
            return;
        }
        if self.pending_center != Some(CaretScroll::Center) {
            self.pending_center = Some(kind);
        }
        cx.notify();
    }

    /// Junction: applies `scroll_caret_on_layout` with the line height and
    /// viewport height being laid out, as a deferred offset; when to
    /// scroll as `ScrollPositionCalculatorImpl.getVerticalOffset`.
    pub(super) fn apply_pending_center(&mut self, line_height: Pixels, height: Pixels) {
        let Some(kind) = self.pending_center.take() else {
            return;
        };
        let mut offset = self.deferred_scroll_offset.unwrap_or_else(|| self.scroll_handle.offset());
        let center = self.caret_center_top(line_height, height);
        if kind != CaretScroll::Center {
            let cursor = self.cursor();
            let caret_y = line_height * self.caret_display_row(cursor, self.line_end_affinity_at(cursor)) as f32;
            let margin = line_height * self.cursor_surrounding_lines.unwrap_or(1) as f32;
            let view_top = -offset.y;
            let in_view = caret_y - margin >= view_top + self.top_inset && caret_y + line_height + margin <= view_top + height;
            let past_center = match kind {
                CaretScroll::CenterUp => view_top > center,
                CaretScroll::CenterDown => view_top < center,
                _ => false,
            };
            if in_view && !past_center {
                return;
            }
        }
        offset.y = -center.max(px(0.));
        self.deferred_scroll_offset = Some(offset);
    }

    /// Top of the viewport that puts the caret's row a third of the way
    /// down (`ScrollPositionCalculatorImpl`'s `centerPosition`), or in the
    /// middle when the scroll offset's rows above it wouldn't show.
    /// The rows under `top_inset` are left out of the view, as IntelliJ
    /// takes the sticky panel's height off the view and the target.
    fn caret_center_top(&self, line_height: Pixels, height: Pixels) -> Pixels {
        let inset = self.top_inset.min(height - line_height).max(px(0.));
        self.caret_center_top_in(line_height, height - inset) - inset
    }

    fn caret_center_top_in(&self, line_height: Pixels, height: Pixels) -> Pixels {
        let cursor = self.cursor();
        let row = self.caret_display_row(cursor, self.line_end_affinity_at(cursor));
        let caret_y = line_height * row as f32;
        let one_third = caret_y - height / 3.;
        let top_bound = caret_y - line_height * self.cursor_surrounding_lines.unwrap_or(1) as f32;
        if one_third < top_bound {
            one_third
        } else {
            caret_y - (height - line_height).max(px(0.)) / 2.
        }
    }

    /// The first and last display rows wholly inside the viewport (a row cut
    /// by an edge is skipped when there is another), `None` before layout.
    fn fully_visible_display_rows(&self) -> Option<(usize, usize)> {
        let line_height = f32::from(self.last_layout.as_ref()?.line_height);
        if line_height <= 0. {
            return None;
        }
        let y = self
            .deferred_scroll_offset
            .map_or_else(|| self.scroll_handle.offset().y, |o| o.y);
        let top = f32::from(-y).max(0.);
        let bottom = top + f32::from(self.input_bounds.size.height);
        let max_row = self.display_map.display_row_count().saturating_sub(1);
        // A sliver under a pixel is rounding, not a cut-off row.
        let first = ((top / line_height - 0.01).ceil().max(0.) as usize).min(max_row);
        let last = ((bottom / line_height + 0.01).floor() as usize)
            .saturating_sub(1)
            .clamp(first, max_row);
        Some((first, last))
    }

    /// The display row a caret at `offset` is drawn on.
    fn caret_display_row(&self, offset: usize, line_end_affinity: bool) -> usize {
        let wrap_row = self
            .display_map
            .offset_to_wrap_display_point_with_affinity(offset, line_end_affinity)
            .row;
        self.display_map
            .wrap_row_to_display_row(wrap_row)
            .unwrap_or_else(|| self.display_map.nearest_visible_display_row(wrap_row))
    }

    /// Where a caret lands `lines` display rows away, keeping its column:
    /// by x when its row was laid out, else (a caret scrolled out of view
    /// with no remembered x) by its column in the buffer line.
    fn page_edge_target(
        &self,
        sel: &CursorSelection,
        lines: isize,
    ) -> (usize, Option<(Pixels, usize)>, bool) {
        let affinity = self.line_end_affinity_for(sel);
        let anchor = sel
            .column_anchor
            .or_else(|| self.preferred_column_for_with_affinity(sel.cursor_offset(), affinity));
        let (mut offset, affinity) = self.vertical_target(sel.cursor_offset(), anchor, affinity, lines);
        if anchor.is_none() {
            let column = self.text.offset_to_point(sel.cursor_offset()).column;
            let row = self.text.offset_to_point(offset).row;
            offset = self.text.line_start_offset(row) + column.min(self.text.slice_line(row).len());
        }
        (offset, anchor, affinity)
    }

    /// Junction: Move Caret to Page Top / Bottom (IntelliJ's
    /// `EditorActionUtil.moveCaretPageTop` / `moveCaretPageBottom`): every
    /// caret goes to the first (last) row wholly in view, keeping its column;
    /// `select` extends the selections instead.
    pub fn move_caret_to_page_edge(
        &mut self,
        bottom: bool,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_single_line() {
            return;
        }
        let Some((first, last)) = self.fully_visible_display_rows() else {
            return;
        };
        let target = if bottom { last } else { first } as isize;
        let delta = |s: &Self, sel: &CursorSelection| {
            let affinity = s.line_end_affinity_for(sel);
            target - s.caret_display_row(sel.cursor_offset(), affinity) as isize
        };
        if select {
            self.select_all_cursors_to_with_affinity(
                |s, sel| {
                    let (offset, _, affinity) = s.page_edge_target(sel, delta(s, sel));
                    (offset, affinity)
                },
                true,
                cx,
            );
        } else {
            self.move_all_cursors(
                |s, sel| s.page_edge_target(sel, delta(s, sel)),
                None,
                window,
                cx,
            );
        }
    }
}
