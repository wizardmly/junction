//! Kotlin and Java postfix completion in the editor (IntelliJ's `PostfixLiveTemplate`):
//! `expr.key` then Tab, or the template picked in the completion popup,
//! puts the expression in the template (`user.nn` → `if (user != null) {
//! | }`); `.val` / `.var` run Introduce Variable on it, in place, `.when`
//! / `.try` Surround With.

use gpui_kit::{Context, Window};

use super::FileEditor;
use crate::domain::postfix_templates::{self, Action};

/// The completion popup's command for a postfix template picked there.
pub const POSTFIX_COMMAND: &str = "junction.expandPostfixTemplate";

impl FileEditor {
    /// Expands the postfix template typed before the caret, the
    /// `choice`th of those that apply (Tab: the first); false when there
    /// is none.
    pub(super) fn expand_postfix(&mut self, choice: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.read_only() {
            return false;
        }
        if self.path.ends_with(".java") {
            return self.expand_java_postfix(window, cx);
        }
        if !self.path.ends_with(".kt") && !self.path.ends_with(".kts") {
            return false;
        }
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let classes = |n: &str| self.class_texts(n, false, cx);
        let type_of = |range: std::ops::Range<usize>| crate::index::types::type_of(crate::index::lang::Lang::Kotlin, &text, range, &classes).map(|t| t.ty);
        let data_class = |name: &str| self.code_index.as_ref().and_then(|i| i.read(cx).data_class_components(name));
        let Some(found) = postfix_templates::at_kotlin(&text, cursor, &type_of, &data_class) else { return false };
        let (postfix, range) = (found.templates.get(choice).copied().unwrap_or(found.templates[0]), found.range.clone());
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
                let Some(template) = postfix_templates::template(postfix, &expr, found.components.as_deref()) else { return false };
                let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
                let indent: String = text[line_start..start].chars().take_while(|c| c.is_whitespace()).collect();
                let expansion = crate::domain::live_templates::expand_around(&template, &expr, &indent, &crate::domain::surround::indent_unit(&text));
                self.insert_template(start..cursor, expansion.text.clone(), 0, &expansion, Vec::new(), Vec::new(), window, cx);
            }
        }
        true
    }

    /// [`Self::expand_postfix`] in a Java file (`JavaPostfixTemplateProvider`).
    fn expand_java_postfix(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use crate::index::lang::Lang;
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let classes = |n: &str| self.class_texts(n, false, cx);
        let type_of = |range: std::ops::Range<usize>| {
            let dot = text[range.end..cursor].find('.').map_or(range.end, |i| range.end + i);
            crate::index::types::type_of(Lang::Java, &postfix_templates::java_text(&text, dot, cursor), range, &classes).map(|t| t.ty)
        };
        let Some((postfix, range, _, known)) = postfix_templates::at_java(&text, cursor, &type_of) else { return false };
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
