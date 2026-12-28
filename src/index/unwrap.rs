//! Code › Unwrap/Remove (Ctrl+Shift+Delete), as IntelliJ's: the
//! statements around the caret it can take apart, innermost first —
//! "Unwrap 'if...'" keeps the branch's body in place of the `if`, "Remove
//! 'else...'" drops the else branch, and loops and `try` give up their
//! bodies the same way (a `try` keeps its `finally` code after).

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::extract_method::children;
use super::lang::Lang;
use super::symbols;
use crate::domain::intentions::Intention;

/// One way to take a statement apart: its edit, and the code it affects
/// (highlighted while it's chosen).
#[derive(Clone, Debug)]
pub struct Unwrapping {
    pub edit: Intention,
    pub affected: Range<usize>,
}

/// A body's statements: inside its braces, blank edge lines and their
/// common indent removed.
pub(super) fn body_lines(text: &str, body: Node) -> Vec<String> {
    lines_in(text, body.byte_range())
}

/// The statements in `range` (inside braces when it has them), blank edge
/// lines and their common indent removed.
fn lines_in(text: &str, range: Range<usize>) -> Vec<String> {
    let mut inner = &text[range];
    if inner.starts_with('{') && inner.ends_with('}') && inner.len() >= 2 {
        inner = &inner[1..inner.len() - 1];
    }
    let lines: Vec<&str> = inner.lines().collect();
    let first = lines.iter().position(|l| !l.trim().is_empty());
    let last = lines.iter().rposition(|l| !l.trim().is_empty());
    let (Some(first), Some(last)) = (first, last) else { return Vec::new() };
    let lines = &lines[first..=last];
    // A first line sharing the brace's line (`{ a()`) has no indent of its own.
    let indent = lines.iter().skip(usize::from(first == 0)).filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| if i == 0 && first == 0 { l.trim().to_owned() } else { l.get(indent..).unwrap_or(l.trim_start()).trim_end().to_owned() })
        .collect()
}

/// `construct` replaced by `lines`, indented as it was; the caret at the
/// first one.
pub(super) fn replace_with(text: &str, construct: Node, lines: &[String], title: String) -> Option<Unwrapping> {
    let line_start = text[..construct.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let indent = &text[line_start..construct.start_byte()];
    if !indent.trim().is_empty() {
        return None;
    }
    let end = construct.end_byte();
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let end = if text[end..line_end].trim().is_empty() { line_end } else { end };
    let replacement = if lines.is_empty() {
        String::new()
    } else {
        lines.iter().map(|l| if l.is_empty() { String::new() } else { format!("{indent}{l}") }).collect::<Vec<_>>().join("\n")
    };
    // Nothing left: the construct's whole line goes.
    let (range, replacement) = if lines.is_empty() { (line_start..(end + 1).min(text.len()), replacement) } else { (line_start..end, replacement) };
    let caret = range.start + replacement.len() - replacement.trim_start().len();
    Some(Unwrapping { edit: Intention { title, range, replacement, caret }, affected: construct.byte_range() })
}

/// Deletes `range`: its whole lines when nothing else shares them.
fn remove_lines(text: &str, range: Range<usize>) -> Intention {
    let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[range.end..].find('\n').map_or(text.len(), |i| range.end + i);
    let range = if text[line_start..range.start].trim().is_empty() && text[range.end..line_end].trim().is_empty() { line_start..(line_end + 1).min(text.len()) } else { range };
    Intention { title: String::new(), caret: range.start, range, replacement: String::new() }
}

fn contains(node: Node, at: usize) -> bool {
    node.start_byte() <= at && at <= node.end_byte()
}

/// The Unwrap/Remove choices at `offset`, innermost first.
pub fn unwrap_options(lang: Lang, text: &str, offset: usize) -> Vec<Unwrapping> {
    let mut out = Vec::new();
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return out;
    }
    let Some(tree) = symbols::parse(lang, text) else { return out };
    let mut node = tree.root_node().node_at(offset, offset);
    // The `when` / `switch` branch the caret is in, on the way up.
    let mut branch: Option<Node> = None;
    while let Some(n) = node {
        node = n.parent();
        match n.kind() {
            "when_entry" | "switch_block_statement_group" | "switch_rule" => branch = Some(n),
            "when_expression" | "switch_expression" | "switch_statement" => {
                let statement = n.parent().is_some_and(|p| matches!(p.kind(), "statements" | "control_structure_body" | "block" | "constructor_body" | "expression_statement"));
                let Some(b) = branch.take() else { continue };
                let keyword = if n.kind() == "when_expression" { "when" } else { "switch" };
                let remove = Unwrapping { edit: Intention { title: if keyword == "when" { "Remove 'when' branch".into() } else { "Remove 'case...'".into() }, ..remove_lines(text, b.byte_range()) }, affected: b.byte_range() };
                if !statement {
                    out.push(remove);
                    continue;
                }
                let parts = children(b);
                let lines = match b.kind() {
                    // `case 1: a(); break;`: the statements after the labels, without the break.
                    "switch_block_statement_group" => {
                        let body: Vec<Node> = parts.iter().filter(|c| c.kind() != "switch_label" && c.kind() != ":" && c.is_named()).copied().collect();
                        let body: Vec<Node> = body.iter().take(body.len() - usize::from(body.last().is_some_and(|l| l.kind() == "break_statement"))).copied().collect();
                        match (body.first(), body.last()) {
                            (Some(first), Some(last)) => lines_in(text, first.start_byte()..last.end_byte()),
                            _ => Vec::new(),
                        }
                    }
                    _ => parts.iter().rev().find(|c| c.is_named() && !matches!(c.kind(), "switch_label" | "when_condition")).map(|body| body_lines(text, *body)).unwrap_or_default(),
                };
                // The parent may be the expression statement holding the switch.
                let construct = if n.parent().is_some_and(|p| p.kind() == "expression_statement") { n.parent().unwrap_or(n) } else { n };
                out.extend(replace_with(text, construct, &lines, format!("Unwrap '{keyword}...'")));
                out.push(remove);
            }
            "if_expression" | "if_statement" => {
                // Kotlin's `val x = if …` is a value, not a statement.
                if lang == Lang::Kotlin && !n.parent().is_some_and(|p| matches!(p.kind(), "statements" | "control_structure_body")) {
                    continue;
                }
                let (Some(then), alt) = (n.child_by_field_name("consequence"), n.child_by_field_name("alternative")) else { continue };
                match alt {
                    Some(alt) if contains(alt, offset) && offset >= alt.start_byte() => {
                        out.extend(replace_with(text, n, &body_lines(text, alt), "Unwrap 'else...'".into()));
                        // Up to the end of the then branch.
                        let kept = &text[n.start_byte()..then.end_byte()];
                        let end = n.end_byte();
                        let edit = Intention { title: "Remove 'else...'".into(), range: n.start_byte()..end, replacement: kept.to_owned(), caret: n.start_byte() };
                        out.push(Unwrapping { edit, affected: then.end_byte()..end });
                    }
                    _ => out.extend(replace_with(text, n, &body_lines(text, then), "Unwrap 'if...'".into())),
                }
            }
            "for_statement" | "enhanced_for_statement" | "while_statement" | "do_while_statement" | "do_statement" => {
                let body = n.child_by_field_name("body").or_else(|| children(n).into_iter().rev().find(|c| c.kind() == "control_structure_body"));
                let Some(body) = body else { continue };
                let keyword = if n.kind().starts_with("do") { "do" } else if n.kind().contains("for") { "for" } else { "while" };
                out.extend(replace_with(text, n, &body_lines(text, body), format!("Unwrap '{keyword}...'")));
            }
            "try_expression" | "try_statement" => {
                let parts = children(n);
                let body = n.child_by_field_name("body").or_else(|| parts.iter().find(|c| c.kind() == "statements").copied());
                let Some(body) = body else { continue };
                let mut lines = body_lines(text, body);
                if let Some(finally) = parts.iter().find(|c| matches!(c.kind(), "finally_block" | "finally_clause")) {
                    let block = children(*finally).into_iter().find(|c| matches!(c.kind(), "statements" | "block"));
                    lines.extend(block.map(|b| body_lines(text, b)).unwrap_or_default());
                }
                out.extend(replace_with(text, n, &lines, "Unwrap 'try...'".into()));
            }
            "catch_block" | "catch_clause" | "finally_block" | "finally_clause" => {
                // From the end of what's before it, so the try stays tidy.
                let Some(prev) = n.prev_sibling() else { continue };
                let what = if n.kind().starts_with("catch") { "catch" } else { "finally" };
                let edit = Intention { title: format!("Remove '{what}...'"), range: prev.end_byte()..n.end_byte(), replacement: String::new(), caret: prev.end_byte() };
                out.push(Unwrapping { edit, affected: n.byte_range() });
            }
            // Kotlin's `run { … }`, `apply { … }`: a call of just a lambda.
            "call_expression" if lang == Lang::Kotlin && n.parent().is_some_and(|p| matches!(p.kind(), "statements" | "control_structure_body")) => {
                let parts = children(n);
                let Some(suffix) = parts.iter().find(|c| c.kind() == "call_suffix") else { continue };
                let suffix_parts = children(*suffix);
                let no_args = suffix_parts.iter().all(|c| c.kind() != "value_arguments" || children(*c).iter().all(|a| a.kind() != "value_argument"));
                let lambda = suffix_parts.iter().find(|c| c.kind() == "annotated_lambda").and_then(|l| children(*l).into_iter().find(|c| c.kind() == "lambda_literal"));
                let (true, Some(lambda)) = (no_args, lambda) else { continue };
                let name = text[parts[0].byte_range()].rsplit('.').next().unwrap_or_default().trim().to_owned();
                let lines = children(lambda).into_iter().find(|c| c.kind() == "statements").map(|b| body_lines(text, b)).unwrap_or_default();
                out.extend(replace_with(text, n, &lines, format!("Unwrap '{name} {{...}}'")));
            }
            // Java's standalone `{ … }` inside a block.
            "block" if lang == Lang::Java && n.parent().is_some_and(|p| matches!(p.kind(), "block" | "constructor_body" | "switch_block_statement_group")) => {
                out.extend(replace_with(text, n, &body_lines(text, n), "Unwrap braces".into()));
            }
            "function_declaration" | "method_declaration" | "class_body" => break,
            _ => {}
        }
    }
    out
}

/// The text after applying a choice (tests).
#[cfg(test)]
fn apply(text: &str, u: &Unwrapping) -> String {
    let mut out = text.to_owned();
    out.replace_range(u.edit.range.clone(), &u.edit.replacement);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwraps_kotlin() {
        let text = "fun f() {\n    if (a) {\n        x()\n        y()\n    } else {\n        z()\n    }\n    done()\n}\n";
        let at = text.find("y()").unwrap();
        let options = unwrap_options(Lang::Kotlin, text, at);
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap 'if...'"]);
        assert_eq!(apply(text, &options[0]), "fun f() {\n    x()\n    y()\n    done()\n}\n");
        let at = text.find("z()").unwrap();
        let options = unwrap_options(Lang::Kotlin, text, at);
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap 'else...'", "Remove 'else...'"]);
        assert_eq!(apply(text, &options[0]), "fun f() {\n    z()\n    done()\n}\n");
        assert_eq!(apply(text, &options[1]), "fun f() {\n    if (a) {\n        x()\n        y()\n    }\n    done()\n}\n");
        assert_eq!(&text[options[1].affected.clone()], " else {\n        z()\n    }");
        // Nested: innermost first; try keeps finally's code.
        let text = "fun g() {\n    for (i in l) {\n        try { q(i) } finally { s() }\n    }\n}\n";
        let options = unwrap_options(Lang::Kotlin, text, text.find("q(").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap 'try...'", "Unwrap 'for...'"]);
        assert_eq!(apply(text, &options[0]), "fun g() {\n    for (i in l) {\n        q(i)\n        s()\n    }\n}\n");
        assert_eq!(apply(text, &options[1]), "fun g() {\n    try { q(i) } finally { s() }\n}\n");
    }

    #[test]
    fn unwraps_lambdas_and_removes_catch() {
        let text = "fun f() {\n    run {\n        a()\n    }\n    try {\n        b()\n    } catch (e: E) {\n        c()\n    } finally {\n        d()\n    }\n}\n";
        let options = unwrap_options(Lang::Kotlin, text, text.find("a()").unwrap());
        assert_eq!(options[0].edit.title, "Unwrap 'run {...}'");
        assert_eq!(apply(text, &options[0])[..30], *"fun f() {\n    a()\n    try {\n  ");
        let options = unwrap_options(Lang::Kotlin, text, text.find("c()").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Remove 'catch...'", "Unwrap 'try...'"]);
        assert_eq!(apply(text, &options[0]), "fun f() {\n    run {\n        a()\n    }\n    try {\n        b()\n    } finally {\n        d()\n    }\n}\n");
        let options = unwrap_options(Lang::Kotlin, text, text.find("d()").unwrap());
        assert_eq!(apply(text, &options[0]), "fun f() {\n    run {\n        a()\n    }\n    try {\n        b()\n    } catch (e: E) {\n        c()\n    }\n}\n");
    }

    #[test]
    fn unwraps_when_and_switch() {
        let text = "fun f() {\n    when (x) {\n        1 -> a()\n        else -> {\n            b()\n            c()\n        }\n    }\n}\n";
        let options = unwrap_options(Lang::Kotlin, text, text.find("c()").unwrap());
        assert_eq!(options[0].edit.title, "Unwrap 'when...'");
        assert_eq!(apply(text, &options[0]), "fun f() {\n    b()\n    c()\n}\n");
        assert_eq!(apply(text, &unwrap_options(Lang::Kotlin, text, text.find("a()").unwrap())[0]), "fun f() {\n    a()\n}\n");
        let java = "class A {\n  void f() {\n    switch (x) {\n      case 1:\n        a();\n        break;\n      default:\n        b();\n    }\n  }\n}\n";
        let options = unwrap_options(Lang::Java, java, java.find("a()").unwrap());
        assert_eq!(options[0].edit.title, "Unwrap 'switch...'");
        assert_eq!(apply(java, &options[0]), "class A {\n  void f() {\n    a();\n  }\n}\n");
        let rules = "class A {\n  void f() {\n    switch (y) {\n      case 1 -> c();\n      default -> { d(); }\n    }\n  }\n}\n";
        assert_eq!(apply(rules, &unwrap_options(Lang::Java, rules, rules.find("d()").unwrap())[0]), "class A {\n  void f() {\n    d();\n  }\n}\n");
    }

    #[test]
    fn removes_branches_and_unwraps_braces() {
        let text = "fun f() {\n    when (x) {\n        1 -> a()\n        else -> {\n            b()\n        }\n    }\n}\n";
        let options = unwrap_options(Lang::Kotlin, text, text.find("a()").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap 'when...'", "Remove 'when' branch"]);
        assert_eq!(apply(text, &options[1]), "fun f() {\n    when (x) {\n        else -> {\n            b()\n        }\n    }\n}\n");
        // A `when` used as a value only loses the branch.
        let value = "fun f() = when (x) {\n    1 -> a()\n    else -> b()\n}\n";
        let options = unwrap_options(Lang::Kotlin, value, value.find("b()").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Remove 'when' branch"]);
        assert_eq!(apply(value, &options[0]), "fun f() = when (x) {\n    1 -> a()\n}\n");
        let java = "class A {\n  void f() {\n    switch (x) {\n      case 1:\n        a();\n        break;\n      default:\n        b();\n    }\n    {\n      int y = 1;\n      c(y);\n    }\n  }\n}\n";
        let options = unwrap_options(Lang::Java, java, java.find("a()").unwrap());
        assert_eq!(options[1].edit.title, "Remove 'case...'");
        assert_eq!(apply(java, &options[1]), java.replace("      case 1:\n        a();\n        break;\n", ""));
        let options = unwrap_options(Lang::Java, java, java.find("c(y)").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap braces"]);
        assert_eq!(apply(java, &options[0]), java.replace("    {\n      int y = 1;\n      c(y);\n    }\n", "    int y = 1;\n    c(y);\n"));
    }

    #[test]
    fn unwraps_in_a_java_constructor() {
        let text = "class A {\n  A() {\n    {\n      c();\n    }\n    switch (x) {\n      case 1:\n        a();\n    }\n  }\n}\n";
        let options = unwrap_options(Lang::Java, text, text.find("c()").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap braces"]);
        assert_eq!(apply(text, &options[0]), text.replace("    {\n      c();\n    }\n", "    c();\n"));
        let options = unwrap_options(Lang::Java, text, text.find("a()").unwrap());
        assert_eq!(options.iter().map(|o| o.edit.title.as_str()).collect::<Vec<_>>(), ["Unwrap 'switch...'", "Remove 'case...'"]);
    }

    #[test]
    fn unwraps_java() {
        let text = "class A {\n  void f() {\n    while (c)\n      w();\n    if (a) { x(); }\n  }\n}\n";
        let options = unwrap_options(Lang::Java, text, text.find("w()").unwrap());
        assert_eq!(apply(text, &options[0]), "class A {\n  void f() {\n    w();\n    if (a) { x(); }\n  }\n}\n");
        let options = unwrap_options(Lang::Java, text, text.find("x()").unwrap());
        assert_eq!(apply(text, &options[0]), "class A {\n  void f() {\n    while (c)\n      w();\n    x();\n  }\n}\n");
    }
}
