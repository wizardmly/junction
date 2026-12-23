//! Kotlin's `if`, `when` and `try` as expressions: what each branch
//! gives, for the type they have together.

use std::ops::Range;

use tree_sitter::{Node, Tree};

/// What one way through the expression gives.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Branch {
    /// The value of the expression there.
    Value(Range<usize>),
    /// Nothing useful: it ends with a declaration or a loop.
    Unit,
    /// It returns or throws: it has no value.
    Leaves,
}

/// Whether `source` starts with one of the three.
pub(super) fn starts(source: &str) -> bool {
    ["if", "when", "try"].iter().any(|k| source.strip_prefix(k).is_some_and(|r| r.trim_start().starts_with(['(', '{'])))
}

fn is_branching(node: Node) -> bool {
    matches!(node.kind(), "if_expression" | "when_expression" | "try_expression")
}

/// The branches of the whole expression at `range`; None when it is
/// something else.
pub(super) fn of(tree: &Tree, text: &str, range: &Range<usize>) -> Option<Vec<Branch>> {
    let mut node = tree.root_node().descendant_for_byte_range(range.start, range.end)?;
    while !is_branching(node) || node.byte_range() != *range {
        node = node.parent().filter(|n| n.start_byte() >= range.start && n.end_byte() <= range.end)?;
    }
    let mut out = Vec::new();
    collect(node, text, &mut out);
    Some(out)
}

/// Where the expression starting at `start` ends, past an `else` or a
/// `catch` on a line of its own.
pub(super) fn end(tree: &Tree, start: usize) -> Option<usize> {
    let mut node = tree.root_node().descendant_for_byte_range(start, start + 1)?;
    let mut found = false;
    loop {
        found |= is_branching(node);
        match node.parent().filter(|p| p.start_byte() == start && p.kind().ends_with("_expression")) {
            Some(parent) => node = parent,
            None => return found.then(|| node.end_byte()),
        }
    }
}

/// The last statement of the lambda whose braces are at `lambda`, when it
/// is one of the three.
pub(super) fn last_of(tree: &Tree, lambda: Range<usize>) -> Option<Range<usize>> {
    let mut node = tree.root_node().descendant_for_byte_range(lambda.start, lambda.end)?;
    while node.kind() != "lambda_literal" {
        node = node.parent().filter(|n| n.byte_range() == lambda)?;
    }
    let mut c = node.walk();
    let statements = node.named_children(&mut c).find(|n| n.kind() == "statements")?;
    last(statements).filter(|n| is_branching(*n)).map(|n| n.byte_range())
}

/// The last statement of a block.
fn last(statements: Node) -> Option<Node> {
    let mut c = statements.walk();
    statements.named_children(&mut c).filter(|n| !n.is_extra()).last()
}

fn collect(node: Node, text: &str, out: &mut Vec<Branch>) {
    let mut c = node.walk();
    let children: Vec<Node> = node.named_children(&mut c).filter(|n| !n.is_extra()).collect();
    match node.kind() {
        "if_expression" => match (node.child_by_field_name("consequence"), node.child_by_field_name("alternative")) {
            (yes, Some(no)) => {
                body(yes, text, out);
                value(no, text, out);
            }
            // Without an `else` it isn't a value.
            _ => out.push(Branch::Unit),
        },
        "when_expression" => {
            for entry in children.iter().filter(|n| n.kind() == "when_entry") {
                let mut c = entry.walk();
                body(entry.named_children(&mut c).find(|n| n.kind() == "control_structure_body"), text, out);
            }
        }
        // What `finally` ends with is dropped.
        "try_expression" => {
            body(children.first().copied().filter(|n| n.kind() == "statements"), text, out);
            for catch in children.iter().filter(|n| n.kind() == "catch_block") {
                let mut c = catch.walk();
                body(catch.named_children(&mut c).find(|n| n.kind() == "statements"), text, out);
            }
        }
        _ => {}
    }
}

/// An empty block gives `Unit`.
fn body(node: Option<Node>, text: &str, out: &mut Vec<Branch>) {
    match node {
        Some(node) => value(node, text, out),
        None => out.push(Branch::Unit),
    }
}

fn value(node: Node, text: &str, out: &mut Vec<Branch>) {
    match node.kind() {
        "control_structure_body" | "statements" => body(last(node), text, out),
        "jump_expression" => out.push(Branch::Leaves),
        "call_expression" if node.named_child(0).is_some_and(|c| matches!(&text[c.byte_range()], "error" | "TODO" | "exitProcess")) => out.push(Branch::Leaves),
        "assignment" | "property_declaration" | "function_declaration" | "class_declaration" | "for_statement" | "while_statement" | "do_while_statement" => out.push(Branch::Unit),
        _ if is_branching(node) => collect(node, text, out),
        _ => out.push(Branch::Value(node.byte_range())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{lang::Lang, symbols};

    /// What the branches of the `source` a `val` is set to give.
    fn branches(source: &str) -> Option<Vec<String>> {
        let text = format!("fun f() {{\n    val a = {source}\n    done()\n}}\n");
        let tree = symbols::parse(Lang::Kotlin, &text).unwrap();
        let start = text.find(source).unwrap();
        assert_eq!(end(&tree, start), Some(start + source.len()));
        let found = of(&tree, &text, &(start..start + source.len()))?;
        Some(
            found
                .into_iter()
                .map(|b| match b {
                    Branch::Value(range) => text[range].to_owned(),
                    Branch::Unit => "Unit".to_owned(),
                    Branch::Leaves => "-".to_owned(),
                })
                .collect(),
        )
    }

    #[test]
    fn every_branch_gives_its_last_expression() {
        let given = |source: &str| branches(source).unwrap().join(", ");
        assert_eq!(given("if (x) a else b + 1"), "a, b + 1");
        assert_eq!(given("if (x) {\n        log()\n        a // the one\n    }\n    else {\n        b\n    }"), "a, b");
        assert_eq!(given("if (x) a else if (y) b else return"), "a, b, -");
        assert_eq!(given("when (x) {\n        1, 2 -> a\n        is B -> { log(); b }\n        3 -> {}\n        else -> throw E()\n    }"), "a, b, Unit, -");
        assert_eq!(given("when {\n        x -> if (y) a else b\n        else -> error(\"no\")\n    }"), "a, b, -");
        assert_eq!(given("try {\n        a\n    } catch (e: E) {\n        null\n    } finally {\n        c\n    }"), "a, null");
        assert_eq!(given("if (x) a = 1 else b"), "Unit, b");
        assert_eq!(branches("when (x) { else -> a } ?: b"), None, "an elvis");
        assert_eq!(branches("if (x) a else b ?: c").unwrap(), ["a", "b ?: c"]);
    }
}
