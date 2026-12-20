//! Kotlin postfix completion in the editor (IntelliJ's `PostfixLiveTemplate`):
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
    /// Expands the postfix template typed before the caret; false when
    /// there is none that applies.
    pub(super) fn expand_postfix(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.read_only() || !self.path.ends_with(".kt") && !self.path.ends_with(".kts") {
            return false;
        }
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let classes = |n: &str| self.class_texts(n, false, cx);
        let is_int = |range: std::ops::Range<usize>| crate::index::types::type_of(crate::index::lang::Lang::Kotlin, &text, range, &classes).is_some_and(|t| t.ty == "Int");
        let Some((postfix, range, _)) = postfix_templates::at_typed(&text, cursor, &is_int) else { return false };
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
                let Some(template) = postfix_templates::template(postfix, &expr) else { return false };
                let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
                let indent: String = text[line_start..start].chars().take_while(|c| c.is_whitespace()).collect();
                let expansion = crate::domain::live_templates::expand_around(&template, &expr, &indent, &crate::domain::surround::indent_unit(&text));
                self.insert_template(start..cursor, expansion.text.clone(), 0, &expansion, Vec::new(), Vec::new(), window, cx);
            }
        }
        true
    }
}
