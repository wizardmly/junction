use std::{cell::Cell, rc::Rc};

use anyhow::Result;
use futures::future::{Either, join, select};
use gpui::{App, Bounds, Context, MouseMoveEvent, Pixels, Point, Task, Window};
use instant::Duration;
use ropey::Rope;

use crate::input::{
    DiagnosticActions, DiagnosticEntry, DiagnosticPopoverState, EditorMode, HoverPopoverState,
    InputBaseState, RopeExt,
};

/// Junction: IntelliJ's "Tooltip delay" and "Show quick documentation on
/// hover".
#[derive(Clone, Copy, Debug)]
pub struct HoverSettings {
    pub delay: Duration,
    pub documentation: bool,
}

impl Default for HoverSettings {
    fn default() -> Self {
        Self {
            delay: Duration::from_millis(500),
            documentation: true,
        }
    }
}

/// How long a problem waits for its quick fix and the documentation, so
/// that the popup comes up whole.
const REST_WAIT: Duration = Duration::from_millis(300);

/// Hover provider
///
/// https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_hover
pub trait HoverProvider {
    /// textDocument/hover
    ///
    /// https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_hover
    fn hover(
        &self,
        _text: &Rope,
        _offset: usize,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<Option<lsp_types::Hover>>>;

    /// Junction: the documentation of a completion item, looked up in `text`
    /// as it would read with the item picked (`offset` is where its word
    /// starts). The text is not the editor's, so nothing should keep it.
    fn completion_documentation(
        &self,
        text: &Rope,
        offset: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Option<lsp_types::Hover>>> {
        self.hover(text, offset, window, cx)
    }

    /// Junction: the quick fix links under the problems at `offset`.
    fn diagnostic_actions(
        &self,
        _text: &Rope,
        _offset: usize,
        _problems: &[DiagnosticEntry],
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Option<DiagnosticActions>> {
        Task::ready(None)
    }

    fn hover_settings(&self, _cx: &App) -> HoverSettings {
        HoverSettings::default()
    }
}

/// Junction: where the hover popup is, and how the pointer moves: the popup
/// stays while the pointer goes to it (IntelliJ's `MouseMovementTracker`).
#[derive(Clone, Default)]
pub struct HoverMotion {
    pub popup: Rc<Cell<Option<Bounds<Pixels>>>>,
    places: (Option<Point<Pixels>>, Option<Point<Pixels>>),
}

impl HoverMotion {
    /// The pointer is at `position` now; the same place twice is one move.
    fn moved(&mut self, position: Point<Pixels>) {
        if self.places.1 != Some(position) {
            self.places = (self.places.1, Some(position));
        }
    }

    /// The pointer is over the popup (or `tolerance` from it), or its last
    /// move goes towards it.
    fn holds(&self, tolerance: Pixels) -> bool {
        let (Some(popup), Some(now)) = (self.popup.get(), self.places.1) else {
            return false;
        };
        let popup = popup.dilate(tolerance);
        if popup.contains(&now) {
            return true;
        }
        let Some(before) = self.places.0 else {
            return false;
        };
        towards(before, now, popup)
    }
}

/// Whether the ray from `from` through `to` reaches `bounds`.
fn towards(from: Point<Pixels>, to: Point<Pixels>, bounds: Bounds<Pixels>) -> bool {
    let (mut first, mut last) = (0f32, f32::INFINITY);
    for (at, step, low, high) in [
        (to.x, to.x - from.x, bounds.left(), bounds.right()),
        (to.y, to.y - from.y, bounds.top(), bounds.bottom()),
    ] {
        let (at, step) = (f32::from(at), f32::from(step));
        let (low, high) = (f32::from(low), f32::from(high));
        if step == 0. {
            if at < low || at > high {
                return false;
            }
            continue;
        }
        let (a, b) = ((low - at) / step, (high - at) / step);
        first = first.max(a.min(b));
        last = last.min(a.max(b));
    }
    first <= last
}

impl InputBaseState<EditorMode> {
    /// Shows the hover for `offset` right away and keeps it open until a
    /// click, blur or [`Self::clear_hover_state`]: the keyboard's
    /// Quick Documentation. Pointer moves leave it be.
    pub fn show_hover_at(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<InputBaseState<EditorMode>>,
    ) {
        if self.extras.lsp.hover_provider.is_none() {
            return;
        }
        // A problem's popup, or a hover over another symbol, gives way.
        if self.diagnostic_popover.is_some() || !self.hover_covers(offset) {
            self.close_hover_popup(cx);
        }
        self.extras.hover_pinned = true;
        if !self.hover_covers(offset) {
            self.request_hover(offset, true, Vec::new(), false, window, cx);
        }
    }

    /// Whether the hover was asked for from the keyboard.
    pub fn is_hover_pinned(&self) -> bool {
        self.extras.hover_pinned
    }

    /// Junction: whether the hover popup (a problem, documentation or both)
    /// is open.
    pub fn is_hover_popup_open(&self) -> bool {
        self.extras.hover_popover.is_some() || self.diagnostic_popover.is_some()
    }

    /// Junction: where the popup's element says it is.
    #[doc(hidden)]
    pub fn hover_popup_bounds(&self) -> Rc<Cell<Option<Bounds<Pixels>>>> {
        self.extras.hover_motion.popup.clone()
    }

    /// The documentation shown is the symbol's at `offset`.
    fn hover_covers(&self, offset: usize) -> bool {
        self.extras.hover_popover.as_ref().is_some_and(|popover| {
            let range = &popover.symbol_range;
            range.start <= offset && offset <= range.end
        })
    }

    /// Asks for what the popup shows at `offset`: the `problems` with their
    /// quick fix, and the symbol's documentation when `documentation`.
    fn request_hover(
        &mut self,
        offset: usize,
        documentation: bool,
        problems: Vec<DiagnosticEntry>,
        delay: bool,
        window: &mut Window,
        cx: &mut Context<InputBaseState<EditorMode>>,
    ) {
        let provider = self.extras.lsp.hover_provider.clone();
        let settings = provider
            .as_ref()
            .map_or_else(HoverSettings::default, |p| p.hover_settings(cx));
        let documentation = documentation && (!delay || settings.documentation);
        if problems.is_empty() && (!documentation || provider.is_none()) {
            self.extras.lsp._hover_task = Task::ready(Ok(()));
            return;
        }

        let text = self.text.clone();
        let symbol_range = self.text.word_range(offset).unwrap_or(offset..offset);
        // Ask the provider only after the delay: every mouse move replaces this
        // task, so positions the pointer merely passes over never reach it.
        self.extras.lsp._hover_task = cx.spawn_in(window, async move |this, cx| {
            if delay {
                cx.background_executor().timer(settings.delay).await;
            }

            let (hover, actions) = cx.update(|window, cx| {
                let hover = provider
                    .as_ref()
                    .filter(|_| documentation)
                    .map(|p| p.hover(&text, offset, window, cx));
                let actions = provider
                    .as_ref()
                    .filter(|_| !problems.is_empty())
                    .map(|p| p.diagnostic_actions(&text, offset, &problems, window, cx));
                (hover, actions)
            })?;
            let rest = Box::pin(join(
                async move {
                    match hover {
                        Some(task) => task.await.ok().flatten(),
                        None => None,
                    }
                },
                async move {
                    match actions {
                        Some(task) => task.await,
                        None => None,
                    }
                },
            ));

            let (hover, actions) = if problems.is_empty() {
                rest.await
            } else {
                // A slow language server doesn't keep the problem back.
                let timer = Box::pin(cx.background_executor().timer(REST_WAIT));
                match select(rest, timer).await {
                    Either::Left((found, _)) => found,
                    Either::Right((_, rest)) => {
                        this.update(cx, |this, cx| {
                            this.show_problems(offset, &problems, None, cx)
                        })?;
                        rest.await
                    }
                }
            };

            this.update(cx, |this, cx| {
                this.show_problems(offset, &problems, actions, cx);
                let hover = hover.map(|hover| {
                    let symbol_range = hover.range.map_or(symbol_range, |range| {
                        this.text.position_to_offset(&range.start)
                            ..this.text.position_to_offset(&range.end)
                    });
                    HoverPopoverState {
                        symbol_range,
                        hover,
                    }
                });
                if hover.is_none() && problems.is_empty() {
                    // Nothing to keep open: the pointer hovers again.
                    this.extras.hover_pinned = false;
                }
                if hover.is_some() || this.extras.hover_popover.is_some() {
                    this.extras.hover_popover = hover;
                    cx.notify();
                }
            })?;

            Ok(())
        });
    }

    /// The popup's problems; those it shows already stay where they are.
    fn show_problems(
        &mut self,
        offset: usize,
        problems: &[DiagnosticEntry],
        actions: Option<DiagnosticActions>,
        cx: &mut Context<Self>,
    ) {
        let shown = self
            .diagnostic_popover
            .as_ref()
            .filter(|shown| shown.entries == problems);
        let fix = |actions: &Option<DiagnosticActions>| actions.as_ref().map(|a| a.fix.clone());
        if problems.is_empty() {
            if self.diagnostic_popover.take().is_some() {
                cx.notify();
            }
            return;
        }
        if shown.is_some_and(|shown| fix(&shown.actions) == fix(&actions)) {
            return;
        }
        self.diagnostic_popover = Some(Rc::new(DiagnosticPopoverState {
            entries: problems.to_vec(),
            offset: shown.map_or(offset, |shown| shown.offset),
            actions,
        }));
        cx.notify();
    }

    /// What the pointer moving does to the popup, as IntelliJ's
    /// `EditorMouseHoverPopupManager`: another problem or symbol closes it
    /// and asks for the new one after the delay; it stays while the pointer
    /// is over the same one or goes to the popup.
    pub(crate) fn handle_mouse_move(
        &mut self,
        offset: usize,
        past_end: usize,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extras.hover_motion.moved(event.position);
        if event.modifiers.alt {
            self.clear_hover_state(cx);
            return;
        }
        let link = event.modifiers.secondary() && past_end == 0;
        if link {
            self.handle_hover_definition(offset, window, cx);
        } else {
            self.clear_hover_definition(cx);
        }
        if self.extras.hover_pinned || self.selecting {
            return;
        }
        // IntelliJ shows it only with no modifier down, and not over the
        // completion list.
        if event.modifiers.modified() || self.extras.context_menu_content.completion.open {
            self.close_hover_popup(cx);
            return;
        }
        if self.is_hover_popup_open() && self.is_popup_held() {
            self.extras.lsp._hover_task = Task::ready(Ok(()));
            return;
        }

        // A problem at a line's end is a column wide there.
        let problems = match self.mode.diagnostics() {
            Some(set) if past_end <= 1 => set.most_severe_at(offset),
            _ => Vec::new(),
        };
        let symbol = past_end == 0;
        let shown = self.diagnostic_popover.as_ref();
        let same_problems = shown.map_or(&[][..], |shown| &shown.entries[..]) == &problems[..];
        let same_symbol = symbol && self.hover_covers(offset);
        if self.is_hover_popup_open() {
            if !same_problems || (problems.is_empty() && !same_symbol) {
                self.close_hover_popup(cx);
            } else if same_symbol {
                self.extras.lsp._hover_task = Task::ready(Ok(()));
                return;
            }
        }
        self.request_hover(offset, symbol, problems, true, window, cx);
    }

    fn is_popup_held(&self) -> bool {
        let line_height = self
            .last_layout
            .as_ref()
            .map_or(Pixels::ZERO, |layout| layout.line_height);
        self.extras.hover_motion.holds(line_height / 3.)
    }

    /// The pointer moved anywhere in the window with the popup open: out of
    /// the popup and `keep`, the text it is about, closes it.
    #[doc(hidden)]
    pub fn hover_popup_pointer_moved(
        &mut self,
        position: Point<Pixels>,
        keep: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.extras.hover_motion.moved(position);
        if !self.extras.hover_pinned && !keep.contains(&position) && !self.is_popup_held() {
            self.close_hover_popup(cx);
        }
    }

    /// Junction: a click in the popup keeps it while the pointer moves.
    #[doc(hidden)]
    pub fn pin_hover_popup(&mut self) {
        self.extras.hover_pinned = true;
    }

    /// Junction: closes the hover popup and drops what is asked for it.
    pub fn close_hover_popup(&mut self, cx: &mut Context<Self>) {
        if self.drop_hover_popup() {
            cx.notify();
        }
    }

    /// Whether there was one.
    pub(crate) fn drop_hover_popup(&mut self) -> bool {
        let open = self.is_hover_popup_open();
        self.extras.hover_popover = None;
        self.diagnostic_popover = None;
        self.extras.hover_pinned = false;
        self.extras.hover_motion.popup.set(None);
        self.extras.lsp._hover_task = Task::ready(Ok(()));
        open
    }

    pub fn clear_hover_state(&mut self, cx: &mut Context<Self>) {
        self.clear_hover_definition(cx);
        self.close_hover_popup(cx);
    }

    /// Junction: the Ctrl-hover link goes, and a lookup still on its way.
    fn clear_hover_definition(&mut self, cx: &mut Context<Self>) {
        self.extras.lsp._hover_definition_task = Task::ready(Ok(()));
        // Repaint only when the definition underline goes away; the hover
        // and definition results notify when they arrive.
        if !self.extras.hover_definition.is_empty() {
            self.extras.hover_definition.clear();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::{HoverMotion, towards};

    #[test]
    fn popup_is_held_while_the_pointer_goes_to_it() {
        let popup = Bounds::new(point(px(100.), px(50.)), size(px(200.), px(80.)));
        let mut motion = HoverMotion::default();
        motion.moved(point(px(150.), px(30.)));
        assert!(!motion.holds(px(6.)), "no popup");
        motion.popup.set(Some(popup));
        assert!(!motion.holds(px(6.)), "one place is no direction");
        // Down, aslant, and past the popup's corner.
        motion.moved(point(px(152.), px(34.)));
        assert!(motion.holds(px(6.)));
        motion.moved(point(px(160.), px(34.)));
        assert!(!motion.holds(px(6.)), "along the line");
        motion.moved(point(px(160.), px(34.)));
        assert!(!motion.holds(px(6.)), "the same place is no move");
        motion.moved(point(px(120.), px(45.)));
        assert!(motion.holds(px(6.)), "within the tolerance");
        let from = point(px(150.), px(40.));
        assert!(!towards(from, point(px(150.), px(38.)), popup), "away");
        assert!(!towards(from, point(px(50.), px(42.)), popup), "beside it");
    }
}
