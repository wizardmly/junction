use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, AppContext as _, AvailableSpace, Bounds, Element, ElementId, Entity, Hsla,
    InteractiveElement, IntoElement, MouseDownEvent, MouseMoveEvent, ParentElement as _, Pixels,
    Render, SharedString, StatefulInteractiveElement as _, Styled, Window, deferred, div, point,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::{
    ActiveTheme as _, ThemeStyled as _, h_flex,
    input::{EditorState, popovers::render_markdown},
    v_flex,
};
use gpui_base::input::{DiagnosticActions, DiagnosticPopoverState};

/// How wide a line of text gets; the row of links may be wider.
const MAX_WIDTH: Pixels = px(500.);
const MAX_ROW_WIDTH: Pixels = px(900.);
const MAX_DOC_HEIGHT: Pixels = px(320.);
const MAX_PROBLEM_HEIGHT: Pixels = px(160.);
const SNAP_TO_EDGE: Pixels = px(8.);

/// Junction: the popup hovering a symbol or a problem shows, as IntelliJ's
/// `EditorHoverInfo`: the problems on top with their quick fix, the
/// documentation under them.
pub struct HoverPopover {
    editor: Entity<EditorState>,
    problem: Option<Rc<DiagnosticPopoverState>>,
    /// The symbol range byte of the hover trigger, and its documentation.
    documentation: Option<(Range<usize>, SharedString)>,
}

impl HoverPopover {
    pub fn new(
        editor: Entity<EditorState>,
        problem: Option<Rc<DiagnosticPopoverState>>,
        documentation: Option<(Range<usize>, lsp_types::Hover)>,
        cx: &mut App,
    ) -> Entity<Self> {
        let documentation = documentation
            .map(|(symbol_range, hover)| (symbol_range, hover_markdown(hover).into()));
        cx.new(|_| Self {
            editor,
            problem,
            documentation,
        })
    }
}

impl Render for HoverPopover {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        Popover {
            editor: self.editor.clone(),
            problem: self.problem.clone(),
            documentation: self.documentation.clone(),
        }
    }
}

/// The new UI's `Editor.ToolTip.*`, `ToolTip.Actions.*` and
/// `ToolTip.separatorColor`.
struct TooltipColors {
    background: Hsla,
    foreground: Hsla,
    actions_background: Hsla,
    shortcut: Hsla,
    separator: Hsla,
    link: Hsla,
}

impl TooltipColors {
    fn of(cx: &App) -> Self {
        let pick = |light: u32, dark: u32| rgb(if cx.theme().is_dark() { dark } else { light }).into();
        Self {
            background: pick(0xffffff, 0x393b40),
            foreground: pick(0x000000, 0xdfe1e5),
            actions_background: pick(0xebebeb, 0x43474a),
            shortcut: pick(0x99a4ad, 0x919191),
            separator: pick(0xd1d1d1, 0x545658),
            link: pick(0x315fbd, 0x6b9bfa),
        }
    }
}

/// `LineTooltipRenderer`'s text, plain, a line between several problems,
/// and `DaemonTooltipWithActionRenderer`'s row of links.
fn render_problem(
    problem: &DiagnosticPopoverState,
    with_documentation: bool,
    colors: &TooltipColors,
    editor: &Entity<EditorState>,
    cx: &App,
) -> impl IntoElement {
    let actions = problem.actions.as_ref();
    v_flex()
        .bg(colors.background)
        .text_color(colors.foreground)
        .rounded_t(cx.theme().radius)
        .when(!with_documentation, |el| el.rounded_b(cx.theme().radius))
        .child(
            div()
                .id("problem")
                .max_h(MAX_PROBLEM_HEIGHT)
                .overflow_y_scroll()
                .pt(px(10.))
                .pl(px(20.))
                .pr(px(12.))
                .pb(px(match actions {
                    Some(_) if with_documentation => 3.,
                    _ => 10.,
                }))
                .children(problem.entries.iter().enumerate().map(|(ix, entry)| {
                    div()
                        .max_w(MAX_WIDTH - px(32.))
                        .when(ix > 0, |el| {
                            el.mt(px(6.)).pt(px(6.)).border_t_1().border_color(colors.separator)
                        })
                        .child(entry.message.clone())
                })),
        )
        .when_some(actions, |el, actions| {
            el.child(render_actions(actions, with_documentation, colors, editor, cx))
        })
}

fn render_actions(
    actions: &DiagnosticActions,
    with_documentation: bool,
    colors: &TooltipColors,
    editor: &Entity<EditorState>,
    cx: &App,
) -> impl IntoElement {
    let link = |id: &'static str, text: SharedString, run: Rc<dyn Fn(&mut Window, &mut App)>| {
        let editor = editor.clone();
        div()
            .id(id)
            .text_color(colors.link)
            .cursor_pointer()
            .hover(|el| el.underline())
            .child(text)
            .on_click(move |_, window, cx| {
                editor.update(cx, |editor, cx| editor.close_hover_popup(cx));
                run(window, cx);
            })
    };
    let shortcut = |keys: &SharedString| div().text_color(colors.shortcut).child(keys.clone());
    h_flex()
        .flex_none()
        .whitespace_nowrap()
        .pt(px(5.))
        .pb(px(if with_documentation { 10. } else { 5. }))
        .pl(px(20.))
        .pr(px(20.))
        .when(!with_documentation, |el| {
            el.bg(colors.actions_background).rounded_b(cx.theme().radius)
        })
        .child(link("fix", actions.fix.clone(), actions.run_fix.clone()))
        .child(shortcut(&actions.fix_shortcut).ml(px(8.)).mr(px(24.)))
        .child(link("more", "More actions…".into(), actions.show_more.clone()))
        .child(shortcut(&actions.more_shortcut).ml(px(8.)))
}

struct Popover {
    editor: Entity<EditorState>,
    problem: Option<Rc<DiagnosticPopoverState>>,
    documentation: Option<(Range<usize>, SharedString)>,
}

impl Popover {
    /// The text the popup is about: the pointer over it keeps the popup.
    fn trigger_bounds(&self, cx: &App) -> Option<Bounds<Pixels>> {
        let editor = self.editor.read(cx);
        let problem = self.problem.as_ref().and_then(|p| {
            let at = editor.range_to_bounds(&(p.offset..p.offset))?;
            let whole = p.entries.first().and_then(|e| editor.range_to_bounds(&e.range));
            Some(whole.map_or(at, |whole| whole.union(&at)))
        });
        let symbol = self
            .documentation
            .as_ref()
            .and_then(|(range, _)| editor.range_to_bounds(range));
        match (problem, symbol) {
            (Some(a), Some(b)) => Some(a.union(&b)),
            (a, b) => a.or(b),
        }
    }

    /// The line the popup goes under, from where its left edge is: the
    /// symbol, or the place of the problem the pointer was at, under the
    /// problem's last line (`HoverPopupContext.getPopupPosition`).
    fn anchor(&self, cx: &App) -> Option<Bounds<Pixels>> {
        let editor = self.editor.read(cx);
        let Some(problem) = &self.problem else {
            return editor.range_to_bounds(&self.documentation.as_ref()?.0);
        };
        let mut at = editor.range_to_bounds(&(problem.offset..problem.offset))?;
        let end = problem.entries.iter().map(|e| e.range.end).max()?;
        if let Some(end) = editor.range_to_bounds(&(end..end)).filter(|end| end.top() > at.top()) {
            let bottom = if end.left() > at.left() { end.bottom() } else { end.top() };
            at.size.height = bottom - at.top();
        }
        Some(at)
    }

    fn render_content(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        let colors = TooltipColors::of(cx);
        let size = window.viewport_size();
        let problem_height = if self.problem.is_some() { MAX_PROBLEM_HEIGHT } else { px(0.) };
        let max_height = (size.height - SNAP_TO_EDGE * 2 - problem_height)
            .min(MAX_DOC_HEIGHT)
            .max(px(60.));
        let joint = self.problem.is_some();
        let documentation = self.documentation.as_ref().map(|(_, text)| {
            div()
                .id("hover-popover-content")
                .max_h(max_height)
                .overflow_y_scroll()
                .px(px(16.))
                .py(px(8.))
                .rounded_b(cx.theme().radius)
                .when(joint, |el| {
                    el.bg(colors.actions_background).border_t_1().border_color(colors.separator)
                })
                .child(
                    div()
                        .max_w(MAX_WIDTH - px(32.))
                        .child(render_markdown("message", text.clone(), window, cx)),
                )
        });
        deferred(
            v_flex()
                .flex_none()
                .occlude()
                .font_family(cx.theme().font_family.clone())
                .text_size(px(13.))
                .popover_style(cx)
                .shadow_md()
                .children(self.problem.as_ref().map(|problem| {
                    render_problem(problem, documentation.is_some(), &colors, &self.editor, cx)
                }))
                .children(documentation),
        )
        .into_any_element()
    }
}

impl IntoElement for Popover {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

pub(crate) struct PopoverLayoutState {
    bounds: Bounds<Pixels>,
    element: Option<AnyElement>,
}

impl Element for Popover {
    type RequestLayoutState = PopoverLayoutState;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some("hover-popover".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        let Some(anchor) = self.anchor(cx) else {
            return (
                div().into_any_element().request_layout(window, cx),
                PopoverLayoutState {
                    bounds: Bounds::default(),
                    element: None,
                },
            );
        };

        let mut popover = self.render_content(window, cx);
        let window_size = window.viewport_size();
        let available = gpui::size(
            AvailableSpace::Definite(MAX_ROW_WIDTH.min(window_size.width - SNAP_TO_EDGE * 2)),
            AvailableSpace::MinContent,
        );
        let popover_size = popover.layout_as_root(available, window, cx);

        // Under the line, over it when there is no room.
        let below = window_size.height - SNAP_TO_EDGE - anchor.bottom();
        let above = anchor.top() - SNAP_TO_EDGE;
        let y = if popover_size.height > below && above > below {
            anchor.top() - popover_size.height
        } else {
            anchor.bottom()
        };
        let x = anchor
            .left()
            .min(window_size.width - SNAP_TO_EDGE - popover_size.width)
            .max(SNAP_TO_EDGE);

        let mut empty = div().into_any_element();
        let layout_id = empty.request_layout(window, cx);
        (
            layout_id,
            PopoverLayoutState {
                bounds: Bounds {
                    origin: point(x, y),
                    size: popover_size,
                },
                element: Some(popover),
            },
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let bounds = request_layout.bounds;
        let Some(popover) = request_layout.element.as_mut() else {
            return;
        };

        window.with_absolute_element_offset(bounds.origin, |window| {
            popover.prepaint(window, cx);
        })
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = request_layout.bounds;
        let Some(popover) = request_layout.element.as_mut() else {
            return;
        };

        popover.paint(window, cx);
        self.editor.read(cx).hover_popup_bounds().set(Some(bounds));

        let editor = self.editor.clone();
        // Mouse down out to hide; in it, it stays.
        window.on_mouse_event(move |event: &MouseDownEvent, _, _, cx| {
            editor.update(cx, |editor, cx| {
                if bounds.contains(&event.position) {
                    editor.pin_hover_popup();
                } else {
                    editor.clear_hover_state(cx);
                }
            });
        });

        // Mouse out of trigger + popover bounds
        let editor = self.editor.clone();
        let trigger_bounds = self.trigger_bounds(cx).unwrap_or(bounds);
        window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
            editor.update(cx, |editor, cx| {
                editor.hover_popup_pointer_moved(event.position, trigger_bounds, cx);
            });
        })
    }
}

/// The hover's contents as one markdown text.
pub(crate) fn hover_markdown(hover: lsp_types::Hover) -> String {
    match hover.contents {
        lsp_types::HoverContents::Scalar(scalar) => match scalar {
            lsp_types::MarkedString::String(s) => s,
            lsp_types::MarkedString::LanguageString(ls) => ls.value,
        },
        lsp_types::HoverContents::Array(arr) => arr
            .into_iter()
            .map(|item| match item {
                lsp_types::MarkedString::String(s) => s,
                lsp_types::MarkedString::LanguageString(ls) => ls.value,
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        lsp_types::HoverContents::Markup(markup) => markup.value,
    }
}
