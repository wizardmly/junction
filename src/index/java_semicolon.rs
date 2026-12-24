//! The `;` a completed Java call of a `void` method ends with, as
//! IntelliJ's `JavaFrontendCompletionUtil.insertTail` puts it: such a call
//! can only be a statement.

use super::nav::{code_chars, unmatched_before};

/// What ends the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Semicolon {
    Missing,
    /// The one after the name already.
    Present,
}

/// Whether the call whose name is at `start..end` ends with a `;`. None
/// where it doesn't: before a dot, in parentheses (an argument, a `for`'s
/// update, the lambda passed to a call), in a lambda that is part of an
/// expression.
pub fn after_call(text: &str, start: usize, end: usize) -> Option<Semicolon> {
    if text[end..].starts_with('.') {
        return None;
    }
    let block = unmatched_before(text, start, '{', '}')?;
    let inside = &text[block + 1..start];
    if unmatched_before(inside, inside.len(), '(', ')').is_some() || unmatched_before(inside, inside.len(), '[', ']').is_some() || ends_a_lambda_in_an_expression(statement(inside)) {
        return None;
    }
    Some(if text[end..].starts_with(';') { Semicolon::Present } else { Semicolon::Missing })
}

/// What `code` has after its last whole statement.
fn statement(code: &str) -> &str {
    let mut from = 0;
    let mut line = 0;
    for l in code.split_inclusive('\n') {
        if let Some((i, _)) = code_chars(l).into_iter().rfind(|(_, c)| matches!(c, ';' | '}' | '{')) {
            from = line + i + 1;
        }
        line += l.len();
    }
    &code[from..]
}

/// `r = () -> `, `a -> b -> `: not `Runnable r = () -> `, `return () -> `
/// or a switch's `case 1 -> `, where nothing follows the call.
fn ends_a_lambda_in_an_expression(statement: &str) -> bool {
    let Some((head, body)) = statement.split_once("->") else { return false };
    if body.contains("->") {
        return true;
    }
    // Past the comments after the statement before.
    let assigned = head.split_once('=').map(|(to, _)| to.lines().last().unwrap_or_default().rsplit("*/").next().unwrap_or_default().trim());
    assigned.is_some_and(|to| to.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '[' | ']')))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At `|` in a method's body.
    fn at(body: &str) -> Option<Semicolon> {
        let text = format!("class A {{\n    void f() {{\n        {body}\n    }}\n}}\n");
        let end = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let start = text[..end].trim_end_matches(|c: char| c.is_alphanumeric()).len();
        after_call(&text, start, end)
    }

    #[test]
    fn a_statement_ends_with_one() {
        for body in ["re|", "view.re|", "g(1).re|", "int a = 1;\n        re|", "if (a) re|", "if (a) { b(); }\n        re|\n        next();", "g(() -> { re| });", "g(x -> {\n    a();\n    re|\n});", "Runnable r = () -> re|", "return () -> this.re|", "switch (a) { case 1 -> re| }", "String s = \"(\"; re|"] {
            assert_eq!(at(body), Some(Semicolon::Missing), "{body}");
        }
        assert_eq!(at("view.re|;"), Some(Semicolon::Present));
        assert_eq!(at("Runnable r = () -> re|;"), Some(Semicolon::Present));
    }

    #[test]
    fn where_more_can_follow() {
        for body in ["g(re|);", "g(() -> re|);", "g(x -> view.re|)", "for (int i = 0; i < 1; it.re|) {}", "re|.b();", "r = () -> re|", "g(); // it's -\n        r = () -> re|", "this.r = () -> view.re|", "F f = a -> b -> re|", "if (re|) {}", "a[re|]"] {
            assert_eq!(at(body), None, "{body}");
        }
        // Not in a class's body, nor out of one.
        assert_eq!(after_call("re", 0, 2), None);
    }
}
