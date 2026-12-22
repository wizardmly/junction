//! Kotlin and Java postfix completion in the editor (IntelliJ's `PostfixLiveTemplate`):
//! `expr.key` then Tab, or the template picked in the completion popup,
//! puts the expression in the template (`user.nn` → `if (user != null) {
//! | }`); `.val` / `.var` run Introduce Variable on it, in place, `.when`
//! / `.try` Surround With.

use gpui_kit::{Context, Window};

use super::FileEditor;
use crate::domain::postfix_templates::{self, Action, Found, Match, Postfix};

/// The completion popup's command for a postfix template picked there.
pub const POSTFIX_COMMAND: &str = "junction.expandPostfixTemplate";

impl FileEditor {
    /// Expands the postfix template typed before the caret: the one with
    /// the example `choice`, or (Tab) the first that applies; false when
    /// there is none.
    pub(super) fn expand_postfix(&mut self, choice: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use crate::index::lang::Lang;
        let Some((lang, _)) = self.jvm_style().filter(|_| !self.read_only()) else { return false };
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let index = self.code_index.as_ref().map(|i| i.read(cx).index.clone()).unwrap_or_default();
        let found = index.read().ok().and_then(|index| crate::index::postfix::templates(&index, lang, &text, cursor, Match::Key));
        let Some(found) = found else { return false };
        let postfix = found.templates.iter().find(|p| Some(p.example) == choice).copied().unwrap_or(found.templates[0]);
        if lang == Lang::Java {
            return self.expand_java_postfix(postfix, found, window, cx);
        }
        let range = found.range.clone();
        let start = range.start;
        let expr = text[range.clone()].to_owned();
        match postfix.action {
            Action::Introduce(var) => {
                // Without `.val`, Introduce Variable on the expression.
                self.state.update(cx, |state, cx| {
                    state.set_selected_range(range.end..cursor, cx);
                    state.replace("", window, cx);
                });
                self.introduce_for(crate::ui::introduce_dialog::Introduce::Variable, range, window, cx);
                if var {
                    self.declare_var_in_place(window, cx);
                }
            }
            Action::Surround(surrounder) => {
                self.state.update(cx, |state, cx| {
                    state.set_selected_range(range.end..cursor, cx);
                    state.replace("", window, cx);
                });
                self.surround(surrounder, range, true, window, cx);
            }
            Action::Template(_) => {
                let Some(template) = postfix_templates::template(postfix, &expr, found.components.as_deref(), found.ty.as_deref()) else { return false };
                let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
                let indent: String = text[line_start..start].chars().take_while(|c| c.is_whitespace()).collect();
                let expansion = crate::domain::live_templates::expand_around(&template, &expr, &indent, &crate::domain::surround::indent_unit(&text));
                self.insert_template(start..cursor, expansion.text.clone(), 0, &expansion, Vec::new(), Vec::new(), window, cx);
            }
        }
        true
    }

    /// [`Self::expand_postfix`] in a Java file (`JavaPostfixTemplateProvider`).
    fn expand_java_postfix(&mut self, postfix: &Postfix, found: Found, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let (range, known) = (found.range, found.ty);
        let start = range.start;
        let expr = text[range.clone()].to_owned();
        match postfix.action {
            Action::Introduce(_) => {
                // `x.var` as a statement: `T name = x;`.
                let rest = &text[cursor..];
                let semicolon = if rest.split('\n').next().unwrap_or("").trim().is_empty() { ";" } else { "" };
                self.state.update(cx, |state, cx| {
                    state.set_selected_range(range.end..cursor, cx);
                    state.replace(semicolon, window, cx);
                });
                self.introduce_for(crate::ui::introduce_dialog::Introduce::Variable, range, window, cx);
            }
            Action::Surround(surrounder) => {
                self.state.update(cx, |state, cx| {
                    state.set_selected_range(range.end..cursor, cx);
                    state.replace("", window, cx);
                });
                self.surround(surrounder, range, true, window, cx);
            }
            Action::Template(_) => {
                let Some((template, imports)) = postfix_templates::template_java(postfix, &expr, known.as_deref()) else { return false };
                let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
                let indent: String = text[line_start..start].chars().take_while(|c| c.is_whitespace()).collect();
                let expansion = crate::domain::live_templates::expand_around(&template, &expr, &indent, &crate::domain::surround::indent_unit(&text));
                self.insert_template(start..cursor, expansion.text.clone(), 0, &expansion, imports, Vec::new(), window, cx);
            }
        }
        true
    }
}
