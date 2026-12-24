//! View › Parameter Info (Ctrl+P), as IntelliJ's: above the call around
//! the caret, each declaration's parameters (overloads one per line), the
//! one the caret's argument goes to bold, declarations that can't take
//! the arguments grayed; it follows the caret and closes when the caret
//! leaves the call or on Escape. It also pops up a moment after `(` is
//! typed after a name, as IntelliJ's autopopup does.

use gpui_kit::{
    AppContext as _, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Subscription, Window, anchored, deferred, div, point, prelude::FluentBuilder as _, px,
};
use gpui_kit::component::{h_flex, v_flex};

use super::FileEditor;
use crate::domain::parameter_info::{self as pi, Call};
use crate::index::lang::Lang;
use crate::index::parameter_types::{self, Declared};
use crate::index::service::Nav;
use crate::theme::ActivePalette as _;

/// IntelliJ's "Autopopup in (ms)" for parameter info.
const AUTOPOPUP_MS: u64 = 1000;

pub(super) struct ParameterInfo {
    /// The call's `(`.
    open: usize,
    kotlin: bool,
    /// Each declaration's parameters, as declared.
    overloads: Vec<Vec<String>>,
    declared: Vec<Declared>,
    /// The parameters with the types this call gives them.
    shown: Vec<Vec<String>>,
    /// Each declaration's doc comment.
    docs: Vec<Option<pi::Doc>>,
    /// The arguments with the types their declarations show, and the
    /// text they were read from.
    arguments: (Vec<String>, String),
    _observe: Subscription,
}

impl FileEditor {
    /// Ctrl+P: the parameters of the call at the caret.
    pub(super) fn show_parameter_info(&mut self, explicit: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, style)) = self.jvm_style() else { return };
        let kotlin = style == crate::domain::imports::ImportStyle::Kotlin;
        let lang = if kotlin { Lang::Kotlin } else { Lang::Java };
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let caret = self.state.read(cx).cursor();
        let Some(call) = pi::call_around(&text, 0, caret, kotlin) else { return };
        // The declarations' files as the editors have them, unsaved edits
        // included: the targets' lines are those of the index, which
        // follows them.
        let (reader, own, own_text) = (index.read(cx).reader(), self.path.clone(), text.clone());
        let store = index.read(cx).index.clone();
        // `this(`: this class's constructors; `super(`: its superclass's.
        let class = matches!(call.name.as_str(), "this" | "super").then(|| pi::enclosing_class(&text, call.name_at)).flatten();
        let local = (call.name == "this").then(|| class.map(|at| pi::declarations(&text, at))).flatten();
        let lookup = match call.name.as_str() {
            "this" => None,
            "super" => class.and_then(|at| pi::superclass(&text, at)),
            _ => Some(call.name_at),
        };
        let task = lookup.map(|at| index.read(cx).go_to(self.path.clone(), text.clone(), at, cx));
        self.parameter_task = Some(cx.spawn_in(window, async move |this, cx| {
            let targets = match task {
                Some(task) => match task.await {
                    Nav::Targets(targets) => targets,
                    Nav::Declaration => Vec::new(),
                },
                None => Vec::new(),
            };
            // Each declaration's parameters and doc, from its source.
            let typed = (text, call.name_at);
            let (declared, docs, shown) = cx
                .background_spawn(async move {
                    // Every overload, not only the one the arguments fit.
                    let store = store.read().unwrap();
                    let targets: Vec<_> = targets.iter().flat_map(|t| crate::index::overloads::declared_with(&store, t)).collect();
                    let mut out: Vec<(Declared, Option<pi::Doc>)> = Vec::new();
                    let mut add = |found: Vec<(Declared, Option<pi::Doc>)>| {
                        for (declared, doc) in found {
                            if !out.iter().any(|(d, _)| d.params == declared.params) {
                                out.push((declared, doc));
                            }
                        }
                    };
                    add(local.unwrap_or_default().into_iter().map(|(params, doc)| (Declared::plain(lang, params), doc)).collect());
                    for t in targets {
                        let Some(source) = (if t.path == own { Some(own_text.clone()) } else { reader.read(&t.path) }) else { continue };
                        let Some(at) = offset_of(&source, t.line, t.col) else { continue };
                        // A class: its constructors (none written takes none).
                        let (params, docs): (Vec<_>, Vec<_>) = pi::declarations(&source, at).into_iter().unzip();
                        add(Declared::read(&store, &t, &source, params).into_iter().zip(docs).collect());
                    }
                    let (declared, docs): (Vec<_>, Vec<_>) = out.into_iter().unzip();
                    let shown = shown(&store, lang, &typed.0, typed.1, call.open, &declared);
                    (declared, docs, shown)
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                if declared.is_empty() {
                    if explicit {
                        Self::hint("Parameter Info", "No parameters", window, cx);
                    }
                    return;
                }
                // Still in the same call.
                let text = this.text(cx);
                let caret = this.state.read(cx).cursor();
                if pi::call_around(&text, call.open, caret, kotlin).is_none_or(|c| c.open != call.open) {
                    return;
                }
                let _observe = cx.observe(&this.state, |this, _, cx| this.follow_parameter_info(cx));
                let arguments = (this.inferred_arguments(&text, call.open, kotlin, cx), text.to_string());
                let overloads = declared.iter().map(|d| d.params.clone()).collect();
                this.parameter_info = Some(ParameterInfo { open: call.open, kotlin, overloads, declared, shown, docs, arguments, _observe });
                cx.notify();
            })
            .ok();
        }));
    }

    /// The caret moved or the text changed: closes once out of the call.
    fn follow_parameter_info(&mut self, cx: &mut Context<Self>) {
        let Some(info) = &self.parameter_info else { return };
        let (open, kotlin) = (info.open, info.kotlin);
        let state = self.state.read(cx);
        let caret = state.cursor();
        let text = state.value();
        let still = caret > open && text.as_bytes().get(open) == Some(&b'(') && pi::call_around(&text, open, caret, kotlin).is_some_and(|c| c.open == open);
        if !still {
            self.parameter_info = None;
        } else if info.arguments.1 != text.as_str() {
            let text = text.to_string();
            let arguments = self.inferred_arguments(&text, open, kotlin, cx);
            if let Some(info) = &mut self.parameter_info {
                info.arguments = (arguments, text);
            }
            self.show_parameter_types(cx);
        }
        cx.notify();
    }

    /// The parameters' types once more, for the arguments as they are now.
    fn show_parameter_types(&mut self, cx: &mut Context<Self>) {
        let (Some(info), Some(index)) = (&self.parameter_info, &self.code_index) else { return };
        let (open, kotlin, declared, text) = (info.open, info.kotlin, info.declared.clone(), info.arguments.1.clone());
        let store = index.read(cx).index.clone();
        self.parameter_task = Some(cx.spawn(async move |this, cx| {
            let of = text.clone();
            let shown = cx
                .background_spawn(async move {
                    let call = pi::call_from(&text, open, open + 1, kotlin)?;
                    Some(shown(&store.read().unwrap(), if kotlin { Lang::Kotlin } else { Lang::Java }, &text, call.name_at, open, &declared))
                })
                .await;
            this.update(cx, |this, cx| {
                if let (Some(shown), Some(info)) = (shown, this.parameter_info.as_mut().filter(|i| i.open == open && i.arguments.1 == of)) {
                    info.shown = shown;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// The call's arguments, each typed as far as declarations show: a
    /// variable's, a call's return type or a field's (with its
    /// supertypes, to pick the most specific overload).
    fn inferred_arguments(&self, text: &str, open: usize, kotlin: bool, cx: &mut Context<Self>) -> Vec<String> {
        let lang = if kotlin { Lang::Kotlin } else { Lang::Java };
        let classes = |n: &str| self.class_texts(n, false, cx);
        let mut args = pi::typed_arguments(text, open, kotlin);
        for (arg, range) in args.iter_mut().zip(pi::argument_ranges(text, open)) {
            let ty = match pi::typed_type(arg) {
                Some(ty) => ty.to_owned(),
                // Literals and lambdas speak for themselves.
                None if !arg.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '(') || matches!(arg.as_str(), "true" | "false" | "null") => continue,
                None => match self.type_at(lang, text, range, cx) {
                    Some(found) => found.ty,
                    None => continue,
                },
            };
            let supertypes = crate::index::types::supertypes(&ty, text, &classes);
            *arg = pi::typed(&ty, supertypes.as_deref());
        }
        args
    }

    /// After a `(` typed after a name: Parameter Info a moment later, if
    /// the caret is still in that call.
    pub(super) fn parameter_info_autopopup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.parameter_info.is_some() || self.jvm_style().is_none() {
            return;
        }
        let kotlin = self.jvm_style().is_some_and(|(_, s)| s == crate::domain::imports::ImportStyle::Kotlin);
        // Detached: typing on mustn't cancel a popup a `(` scheduled.
        cx.spawn_in(window, async move |this, cx| {
            // The edit's caret is placed after the event.
            cx.background_executor().timer(std::time::Duration::from_millis(1)).await;
            this.update_in(cx, |this, window, cx| {
                let state = this.state.read(cx);
                let caret = state.cursor();
                let text = state.value();
                let typed_paren = caret > 0 && text.as_bytes().get(caret - 1) == Some(&b'(') && text[..caret - 1].trim_end().ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '>');
                if !typed_paren {
                    return;
                }
                let open = caret - 1;
                this.parameter_task = Some(cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(AUTOPOPUP_MS)).await;
                    this.update_in(cx, |this, window, cx| {
                        let state = this.state.read(cx);
                        let (caret, text) = (state.cursor(), state.value());
                        if this.parameter_info.is_none() && caret > open && pi::call_around(&text, open, caret, kotlin).is_some_and(|c| c.open == open) {
                            this.show_parameter_info(false, window, cx);
                        }
                    })
                    .ok();
                }));
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn close_parameter_info(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.parameter_info.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// The popup, above the call's line at its `(`.
    pub(super) fn render_parameter_info(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let info = self.parameter_info.as_ref()?;
        let state = self.state.read(cx);
        let caret = state.cursor();
        let text = state.value();
        let call: Call = pi::call_around(&text, info.open, caret, info.kotlin)?;
        let at = state.range_to_bounds(&(info.open..info.open))?;
        let palette = cx.palette().clone();
        // The overload the written arguments pick, highlighted.
        let best = pi::best_overload(&info.overloads, &info.arguments.0);
        // A declaration without a parameter some written `name =` names
        // can't take the call: grayed, as IntelliJ grays it.
        let written = pi::arguments(&text, info.open);
        let fits = |params: &[String]| pi::fits(params, &call) && pi::names_fit(params, &written);
        let mut rows = v_flex().gap_0p5();
        for (ix, params) in info.overloads.iter().enumerate() {
            let fits = fits(params);
            let current = pi::current_parameter(params, &call).filter(|_| fits);
            let color = if fits { palette.text } else { palette.text_disabled };
            // A long list wraps between parameters, as IntelliJ's does.
            let mut row = h_flex().flex_wrap().text_color(color).whitespace_nowrap().px_1().rounded_sm().when(best == Some(ix), |el| el.bg(palette.selection_inactive));
            if params.is_empty() {
                row = row.child("<no parameters>");
            }
            for (i, p) in info.shown.get(ix).unwrap_or(params).iter().enumerate() {
                // A parameter and its comma stay together on a line.
                row = row.child(
                    h_flex()
                        .child(div().when(current == Some(i), |el| el.font_weight(FontWeight::BOLD)).child(p.clone()))
                        .when(i + 1 < params.len(), |el| el.child(div().pr_1().child(","))),
                );
            }
            rows = rows.child(row);
        }
        // The doc of the overload the call picks (else the only one, else
        // the first that fits): its summary and the current parameter's.
        let shown = best.or_else(|| (info.overloads.len() == 1).then_some(0)).or_else(|| info.overloads.iter().position(|p| fits(p)));
        let mut doc_lines = Vec::new();
        if let Some(ix) = shown
            && let Some(Some(doc)) = info.docs.get(ix)
        {
            let params = &info.overloads[ix];
            if !doc.summary.is_empty() {
                doc_lines.push(div().child(clipped(&doc.summary)));
            }
            if let Some(i) = pi::current_parameter(params, &call)
                && let Some(text) = doc.parameter(&params[i])
            {
                let name = pi::parameter_name(&params[i]).to_owned();
                doc_lines.push(h_flex().gap_1().child(div().font_weight(FontWeight::BOLD).child(name)).child(div().text_color(palette.text_secondary).child(clipped(text))));
            }
        }
        if !doc_lines.is_empty() {
            rows = rows.child(v_flex().mt_1().pt_1().px_1().border_t_1().border_color(palette.border).whitespace_nowrap().children(doc_lines));
        }
        // Above the call's line, its left edge at the `(`, no wider than
        // the editor: the popup grows upwards from its bottom-left corner.
        let max_width = (state.input_bounds().size.width - px(16.)).max(px(240.));
        Some(
            deferred(
                anchored().anchor(gpui_kit::Anchor::BottomLeft).position(point(at.left() - px(8.), at.top() - px(2.))).snap_to_window_with_margin(px(8.)).child(
                    div()
                        .max_w(max_width)
                        .px_1()
                        .py_1()
                        .text_sm()
                        .bg(gpui_kit::component::ActiveTheme::theme(&**cx).popover)
                        .border_1()
                        .border_color(palette.border)
                        .rounded_md()
                        .shadow_md()
                        .child(rows),
                ),
            )
            .with_priority(2),
        )
    }
}

/// The parameters of each of `declared` as the call at `name` shows them.
fn shown(index: &crate::index::store::ProjectIndex, lang: Lang, text: &str, name: usize, open: usize, declared: &[Declared]) -> Vec<Vec<String>> {
    let call = parameter_types::Call::read(index, lang, text, name, open);
    declared.iter().map(|d| d.shown(&call)).collect()
}

/// Doc text cut to one popup line.
fn clipped(text: &str) -> String {
    const MAX: usize = 100;
    match text.char_indices().nth(MAX) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

/// A 0-based line and UTF-16 column as a byte offset.
pub(super) fn offset_of(text: &str, line: u32, col: u32) -> Option<usize> {
    let start: usize = text.split_inclusive('\n').take(line as usize).map(str::len).sum();
    let line_text = text.get(start..)?.split('\n').next()?;
    let mut units = 0;
    for (i, ch) in line_text.char_indices() {
        if units >= col {
            return Some(start + i);
        }
        units += ch.len_utf16() as u32;
    }
    Some(start + line_text.len())
}
