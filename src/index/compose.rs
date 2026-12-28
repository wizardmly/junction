//! Android Studio's Compose editor actions (compose-ide-plugin): Alt+Enter ›
//! Surround with widget and Remove wrapper.

use std::ops::Range;

use tree_sitter::Node;

use super::extract_method::children;
use super::lang::Lang;
use super::symbols;
use crate::domain::intentions::Intention;
use crate::domain::modules::ModuleGraph;

/// The widgets "Surround with widget" offers: the menu's text and the
/// surround template's abbreviation.
pub const WIDGETS: &[(&str, &str)] = &[("Surround with Container", "W"), ("Surround with Row", "WR"), ("Surround with Column", "WC")];

/// Whether Compose is on in a file: its module builds with it, or it
/// already imports from it.
pub fn compose_file(modules: &ModuleGraph, path: &str, text: &str) -> bool {
    modules.uses_compose(path) || text.contains("import androidx.compose.")
}

/// The code "Surround with widget" wraps: the call statement at the caret,
/// or the whole statements a selection touches, in composable code.
pub fn surround_range(text: &str, selection: Range<usize>) -> Option<Range<usize>> {
    let tree = symbols::parse(Lang::Kotlin, text)?;
    let root = tree.root_node();
    if selection.is_empty() {
        let call = statement_call(root, text, selection.start)?;
        return composable(call, text).then(|| whole_lines(text, call.byte_range()));
    }
    let first = statement_call(root, text, selection.start).map_or(selection.start, |c| c.start_byte().min(selection.start));
    let last = statement_call(root, text, selection.end).map_or(selection.end, |c| c.end_byte().max(selection.end));
    // Blank ends of the selection aside.
    let inner = &text[first..last];
    let first = first + (inner.len() - inner.trim_start().len());
    let last = last - (inner.len() - inner.trim_end().len());
    if first >= last {
        return None;
    }
    // The innermost block holding both ends: its statements in between.
    let mut block = root.descendant_for_byte_range(first, last)?;
    while block.kind() != "statements" {
        // (A comment before a block's first statement is outside its
        // `statements`.)
        match children(block).into_iter().find(|c| c.kind() == "statements" && c.end_byte() >= last && only_comments(&text[first.min(c.start_byte())..c.start_byte()])) {
            Some(inside) => block = inside,
            None => block = block.parent()?,
        }
    }
    let touched: Vec<Node> = children(block).into_iter().filter(|c| c.start_byte() < last && c.end_byte() > first).collect();
    // Half a statement can't be wrapped.
    if touched.iter().any(|c| c.start_byte() < first || c.end_byte() > last) {
        return None;
    }
    let code = touched.iter().find(|c| !c.kind().contains("comment"))?;
    let end = touched.last()?.end_byte();
    let start = if only_comments(&text[first..touched[0].start_byte().max(first)]) { first } else { touched[0].start_byte() };
    composable(*code, text).then(|| whole_lines(text, start..end.max(last.min(block.end_byte()))))
}

/// Blank lines and comments only.
fn only_comments(between: &str) -> bool {
    between.lines().all(|l| {
        let l = l.trim();
        l.is_empty() || l.starts_with("//") || l.starts_with("/*") || l.starts_with('*')
    })
}

/// The innermost call statement at `offset`; past a line's end, the one
/// that ends there.
fn statement_call<'t>(root: Node<'t>, text: &str, offset: usize) -> Option<Node<'t>> {
    let rest = &text[offset.min(text.len())..];
    let at_break = rest[..rest.len() - rest.trim_start().len()].contains('\n') || rest.is_empty();
    let offset = if at_break { text[..offset.min(text.len())].trim_end().len().checked_sub(1)? } else { offset };
    let mut node = root.descendant_for_byte_range(offset, offset + 1);
    while let Some(n) = node {
        match n.kind() {
            "function_declaration" => return None,
            "call_expression" if n.parent().is_some_and(|p| p.kind() == "statements") => return Some(n),
            _ => node = n.parent(),
        }
    }
    None
}

/// In a `@Composable` function, or a lambda that takes composable content.
fn composable(node: Node, text: &str) -> bool {
    let mut n = Some(node);
    while let Some(x) = n {
        match x.kind() {
            "function_declaration" => {
                return children(x).iter().any(|c| c.kind() == "modifiers" && text[c.byte_range()].contains("@Composable"));
            }
            "call_expression" => {
                if matches!(callee(x, text), "setContent" | "composable") {
                    return true;
                }
            }
            _ => {}
        }
        n = x.parent();
    }
    false
}

/// The name a call is made by.
fn callee<'t>(call: Node, text: &'t str) -> &'t str {
    let mut head = call;
    while head.kind() == "call_expression" {
        let Some(first) = head.child(0) else { break };
        head = first;
    }
    text[head.byte_range()].rsplit('.').next().unwrap_or_default().trim()
}

/// `range` as whole lines, when nothing else is on them.
fn whole_lines(text: &str, range: Range<usize>) -> Range<usize> {
    let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[range.end..].find('\n').map_or(text.len(), |i| range.end + i);
    if text[line_start..range.start].trim().is_empty() && text[range.end..line_end].trim().is_empty() {
        line_start..(line_end + 1).min(text.len())
    } else {
        range
    }
}

/// Alt+Enter › Remove wrapper, the caret on a `Box`, `Row` or `Column`
/// call's name: its content takes its place.
pub fn remove_wrapper(text: &str, caret: usize) -> Option<Intention> {
    let tree = symbols::parse(Lang::Kotlin, text)?;
    let name = tree.root_node().descendant_for_byte_range(caret, caret + 1).filter(|n| n.kind() == "simple_identifier")?;
    let word = &text[name.byte_range()];
    let imported = |path: &str| text.lines().any(|l| l.trim().strip_prefix("import ").is_some_and(|i| i.trim() == path));
    if !matches!(word, "Box" | "Row" | "Column") || !(imported(&format!("androidx.compose.foundation.layout.{word}")) || imported("androidx.compose.foundation.layout.*")) {
        return None;
    }
    let mut call = name.parent().filter(|p| p.kind() == "call_expression" && p.child(0) == Some(name))?;
    while let Some(outer) = call.parent().filter(|p| p.kind() == "call_expression" && p.child(0) == Some(call)) {
        call = outer;
    }
    let lambda = children(call)
        .into_iter()
        .find(|c| c.kind() == "call_suffix")
        .and_then(|s| children(s).into_iter().find(|c| c.kind() == "annotated_lambda"))
        .and_then(|l| children(l).into_iter().find(|c| c.kind() == "lambda_literal"))?;
    let lines = children(lambda).into_iter().find(|c| c.kind() == "statements").map(|b| super::unwrap::body_lines(text, b)).unwrap_or_default();
    let mut intention = super::unwrap::replace_with(text, call, &lines, String::new())?.edit;
    intention.title = "Remove wrapper".into();
    Some(intention)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `<s>` … `</s>` a selection, `|` a caret; the code that would be
    /// wrapped, its indentation trimmed per line.
    fn wrapped(marked: &str) -> Option<String> {
        let (text, selection) = if let Some(start) = marked.find("<s>") {
            let text = marked.replacen("<s>", "", 1);
            let end = text.find("</s>").unwrap();
            (text.replacen("</s>", "", 1), start..end)
        } else {
            let at = marked.find('|').unwrap();
            (marked.replacen('|', "", 1), at..at)
        };
        surround_range(&text, selection).map(|r| text[r].lines().map(str::trim).collect::<Vec<_>>().join("\n"))
    }

    fn story(body: &str) -> String {
        format!("package a\n\n@Composable\nfun NewsStory() {{\n{body}\n}}\n")
    }

    const THREE: &str = "    Text(\"A day in Shark Fin Cove\")\n    Text(\"Davenport, California\")\n    Text(\"December 2018\")";

    #[test]
    fn surrounds_the_call_at_the_caret() {
        let at = |needle: &str, with: &str| wrapped(&story(&THREE.replacen(needle, with, 1)));
        assert_eq!(at("A day ", "A day |").as_deref(), Some("Text(\"A day in Shark Fin Cove\")"));
        assert_eq!(at("Text(\"Dav", "|Text(\"Dav").as_deref(), Some("Text(\"Davenport, California\")"));
        assert_eq!(at("2018\")", "2018\")|").as_deref(), Some("Text(\"December 2018\")"));
        // A call with a trailing lambda, whole; an argument's call isn't
        // what's wrapped.
        let button = story("    Button(onClick = {}) {|\n        Text(\"Davenport\")\n    }");
        assert_eq!(wrapped(&button).as_deref(), Some("Button(onClick = {}) {\nText(\"Davenport\")\n}"));
        let argument = story("    Text(\"a\", style = TextStyle(|fontSize = 1.sp))");
        assert_eq!(wrapped(&argument).as_deref(), Some("Text(\"a\", style = TextStyle(fontSize = 1.sp))"));
        // Not on the function's name or brace, a comment, or plain code.
        assert_eq!(wrapped(&story(THREE).replace("NewsStory", "News|Story")), None);
        assert_eq!(wrapped(&story(THREE).replace("() {", "() {|")), None);
        assert_eq!(wrapped(&story(&format!("    // A |comment\n{THREE}"))), None);
        assert_eq!(wrapped("fun main() {\n    pri|ntln(1)\n}\n"), None);
    }

    #[test]
    fn surrounds_the_statements_a_selection_touches() {
        let partial = story(&THREE.replacen("A day ", "A day <s>", 1).replacen("Davenport, Cali", "Davenport, Cali</s>", 1));
        assert_eq!(wrapped(&partial).as_deref(), Some("Text(\"A day in Shark Fin Cove\")\nText(\"Davenport, California\")"));
        let comment = story(&format!("    <s>// A comment\n    Column {{\n{THREE}\n    }}</s>"));
        assert_eq!(wrapped(&comment).unwrap().lines().count(), 6);
        let nested = story(&format!("    Column {{\n        <s>{}</s>\n    }}", THREE.trim()));
        assert_eq!(wrapped(&nested).unwrap().lines().count(), 3);
        // Half of a block, two functions, a function's name.
        assert_eq!(wrapped(&story("    // c<s>\n    Box {\n        Text(\"a\")\n        Text(\"b\")</s>\n        Text(\"c\")\n    }")), None);
        let two = format!("{}{}", story("    Box {\n        <s>Text(\"a\")\n    }"), story("    Box {\n        Text(\"b\")</s>\n    }"));
        assert_eq!(wrapped(&two), None);
        assert_eq!(wrapped(&story("    Box {\n        Text(\"a</s>\")\n    }").replace("NewsStory", "NewsStory<s>")), None);
    }

    #[test]
    fn removes_a_wrapper() {
        let text = "import androidx.compose.foundation.layout.Row\n\n@Composable\nfun NewsStory() {\n    Row(modifier = Modifier) {\n        Text(\"a\")\n        Text(\"b\")\n    }\n}\n";
        let edit = remove_wrapper(text, text.find("Row(").unwrap() + 1).unwrap();
        let mut out = text.to_owned();
        out.replace_range(edit.range.clone(), &edit.replacement);
        assert_eq!(out, "import androidx.compose.foundation.layout.Row\n\n@Composable\nfun NewsStory() {\n    Text(\"a\")\n    Text(\"b\")\n}\n");
        assert!(remove_wrapper(text, text.find("Text(").unwrap()).is_none());
        // Some other `Row`.
        let own = text.replace("androidx.compose.foundation.layout.Row", "my.Row");
        assert!(remove_wrapper(&own, own.find("Row(").unwrap()).is_none());
    }
}
