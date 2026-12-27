//! Kotlin and Java postfix completion in the editor (IntelliJ's `PostfixLiveTemplate`):
//! `expr.key` then Tab, or the template picked in the completion popup,
//! puts the expression in the template (`user.nn` → `if (user != null) {
//! | }`); `.val` / `.var` run Introduce Variable on it, in place, `.when`
//! / `.try` Surround With.

use gpui_kit::{Context, Window};

use super::FileEditor;
use crate::domain::postfix_templates::{self, Action, Expression, Match, Postfix};

/// The completion popup's command for a postfix template picked there.
pub const POSTFIX_COMMAND: &str = "junction.expandPostfixTemplate";

impl FileEditor {
    /// Expands the postfix template typed before the caret: the one with
    /// the example `choice`, or (Tab) the first that applies; false when
    /// there is none. Where it can go around several expressions
    /// (`a + b.par`), the `.key` goes and "Expressions" lists them.
    pub(super) fn expand_postfix(&mut self, choice: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((lang, _)) = self.jvm_style().filter(|_| !self.read_only()) else { return false };
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let index = self.code_index.as_ref().map(|i| i.read(cx).index.clone()).unwrap_or_default();
        let found = index.read().ok().and_then(|index| crate::index::postfix::templates(&index, lang, &text, cursor, Match::Key));
        let Some(found) = found else { return false };
        let applied = found.templates.iter().find(|t| Some(t.postfix.example) == choice).unwrap_or(&found.templates[0]);
        let mut expressions: Vec<Expression> = applied.expressions.iter().map(|&i| found.expressions[i].clone()).collect();
        if expressions.len() == 1 {
            return self.expand_postfix_on(applied.postfix, expressions.remove(0), window, cx);
        }
        self.replace_postfix_key(expressions[0].range.end, "", window, cx);
        self.choose_postfix_expression(&text, applied.postfix, expressions, window, cx);
        true
    }

    /// What is typed after the expression ending at `end`, up to the
    /// caret, made `with`.
    fn replace_postfix_key(&mut self, end: usize, with: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.edit_range(end..state.cursor(), with, window, cx);
        });
    }

    /// Puts `postfix` around `expression`, which ends at the caret or at
    /// the `.key` before it.
    pub(super) fn expand_postfix_on(&mut self, postfix: &'static Postfix, expression: Expression, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let java = self.jvm_style().is_some_and(|(lang, _)| lang == crate::index::lang::Lang::Java);
        let text = self.text(cx);
        let cursor = self.state.read(cx).cursor();
        let expr = postfix_templates::wrapped(postfix, &expression, &text);
        let range = expression.range;
        match postfix.action {
            Action::Introduce(var) => {
                // Without `.val`, Introduce Variable on the expression;
                // Java's `x.var` as a statement: `T name = x;`.
                let semicolon = java && text[cursor..].split('\n').next().unwrap_or("").trim().is_empty();
                self.replace_postfix_key(range.end, if semicolon { ";" } else { "" }, window, cx);
                self.introduce_for(crate::ui::introduce_dialog::Introduce::Variable, range, window, cx);
                if var {
                    self.declare_var_in_place(window, cx);
                }
            }
            // `.field`: Introduce Field on the expression.
            Action::IntroduceField => {
                let semicolon = text[cursor..].split('\n').next().unwrap_or("").trim().is_empty();
                self.replace_postfix_key(range.end, if semicolon { ";" } else { "" }, window, cx);
                self.introduce_for(crate::ui::introduce_dialog::Introduce::Field, range, window, cx);
            }
            // Java's `try`: around the whole statement, given its `;`.
            Action::Surround(surrounder @ crate::domain::surround::Surrounder::TryCatch) if java => {
                let semicolon = text[cursor..].split('\n').next().unwrap_or("").trim().is_empty();
                self.replace_postfix_key(range.end, if semicolon { ";" } else { "" }, window, cx);
                let text = self.text(cx);
                let start = text[..expression.declaration.unwrap_or(range.start)].rfind('\n').map_or(0, |i| i + 1);
                let end = text[range.end..].find('\n').map_or(text.len(), |i| range.end + i);
                self.surround(surrounder, start..end, false, window, cx);
            }
            Action::Surround(surrounder) => {
                self.replace_postfix_key(range.end, "", window, cx);
                self.surround(surrounder, range, true, window, cx);
            }
            Action::Template(_) => {
                let expr = if java && postfix.key == "if" { postfix_templates::unparenthesized(&expr) } else { &expr };
                let template = if java {
                    let closing = match expression.ty.as_deref() {
                        Some(ty) if postfix.key == "twr" => self.closer_exceptions(&text, range.start, ty, cx),
                        _ => Vec::new(),
                    };
                    postfix_templates::template_java(postfix, expr, expression.ty.as_deref(), &closing)
                } else {
                    postfix_templates::template(postfix, expr, expression.components.as_deref(), expression.ty.as_deref()).map(|t| (t, Vec::new()))
                };
                let Some((template, imports)) = template else { return false };
                let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
                let indent: String = text[line_start..range.start].chars().take_while(|c| c.is_whitespace()).collect();
                let expansion = crate::domain::live_templates::expand_around(&template, expr, &indent, &crate::domain::surround::indent_unit(&text));
                self.insert_template(range.start..cursor, expansion.text.clone(), 0, &expansion, imports, Vec::new(), window, cx);
            }
        }
        true
    }
}
