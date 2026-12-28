//! Java's pattern variables: the `s` of `o instanceof String s`, the `x`
//! of `case Point(int x, int y)`. They aren't seen in a block but where the
//! pattern has matched (JLS 6.3): after `&&`, in the statement that `if`
//! runs, and after an `if (!(o instanceof String s)) return;`.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::extract_method::children;
use super::lang::Lang;
use super::symbols;

/// The pattern that `name` declares a variable in.
pub(super) fn pattern(name: Node) -> Option<Node> {
    if name.kind() != "identifier" {
        return None;
    }
    let parent = name.parent()?;
    let declares = match parent.kind() {
        "instanceof_expression" => parent.child_by_field_name("name") == Some(name),
        "type_pattern" | "record_pattern_component" => parent.named_child_count() > 1 && parent.named_child(parent.named_child_count() as u32 - 1) == Some(name),
        _ => false,
    };
    declares.then_some(parent)
}

pub(super) fn is_pattern(binding: Node) -> bool {
    matches!(binding.kind(), "instanceof_expression" | "type_pattern" | "record_pattern_component")
}

/// The type that the pattern says; None for `var`.
pub(super) fn written_type(pattern: Node) -> Option<Node> {
    let ty = if pattern.kind() == "instanceof_expression" { pattern.child_by_field_name("right") } else { children(pattern).into_iter().find(|c| c.is_named() && c.kind() != "modifiers") };
    ty.filter(|t| t.kind() != "identifier")
}

/// The pattern variable declared at `at` as Quick Documentation shows it:
/// `String text`.
pub(super) fn shown(text: &str, at: usize) -> Option<String> {
    let tree = symbols::parse(Lang::Java, text)?;
    let pattern = pattern(tree.root_node().node_at(at, at + 1)?)?;
    let name = pattern.child_by_field_name("name").or_else(|| pattern.named_child(pattern.named_child_count() as u32 - 1))?;
    let ty = pattern.child_by_field_name("right").or_else(|| children(pattern).into_iter().find(|c| c.is_named() && c.kind() != "modifiers"))?;
    Some(format!("{} {}", &text[ty.byte_range()], &text[name.byte_range()]))
}

/// Where the variables of `pattern` are seen.
pub(super) fn seen_in(pattern: Node) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let Some(mut node) = std::iter::successors(Some(pattern), |n| n.parent()).find(|n| matches!(n.kind(), "instanceof_expression" | "switch_label" | "ERROR")) else { return out };
    if node.kind() == "switch_label" {
        // The guard, and what the case runs.
        out.extend(node.parent().map(|case| pattern.end_byte()..case.end_byte()));
        return out;
    }
    if node.kind() == "ERROR" {
        out.push(pattern.end_byte()..node.end_byte());
        return out;
    }
    // Whether it is where the condition so far holds that they are seen.
    let mut holds = true;
    while let Some(parent) = node.parent() {
        let is = |field: &str| parent.child_by_field_name(field) == Some(node);
        let mut see = |field: &str| out.extend(parent.child_by_field_name(field).map(|n| n.byte_range()));
        match parent.kind() {
            "parenthesized_expression" => {}
            "unary_expression" if parent.child(0).is_some_and(|c| c.kind() == "!") => holds = !holds,
            "binary_expression" => {
                let operator = parent.child_by_field_name("operator").map_or("", |o| o.kind());
                if !(operator == "&&" && holds || operator == "||" && !holds) {
                    break;
                }
                if is("left") {
                    see("right");
                }
            }
            "ternary_expression" if is("condition") => {
                see(if holds { "consequence" } else { "alternative" });
                break;
            }
            "if_statement" if is("condition") => {
                see(if holds { "consequence" } else { "alternative" });
                let leaves = parent.child_by_field_name("consequence").is_some_and(leaves);
                if !holds && leaves && parent.child_by_field_name("alternative").is_none() {
                    out.extend(rest_of_block(parent));
                }
                break;
            }
            "while_statement" | "for_statement" if is("condition") => {
                if holds {
                    see("body");
                    see("update");
                } else if !parent.child_by_field_name("body").is_some_and(|body| breaks(body, true)) {
                    out.extend(rest_of_block(parent));
                }
                break;
            }
            "do_statement" if is("condition") => {
                if !holds && !parent.child_by_field_name("body").is_some_and(|body| breaks(body, true)) {
                    out.extend(rest_of_block(parent));
                }
                break;
            }
            // Being typed.
            "ERROR" => {
                out.push(node.end_byte()..parent.end_byte());
                break;
            }
            _ => break,
        }
        node = parent;
    }
    out
}

/// What follows the statement in its block.
fn rest_of_block(statement: Node) -> Option<Range<usize>> {
    let block = statement.parent().filter(|p| matches!(p.kind(), "block" | "constructor_body" | "switch_block_statement_group"))?;
    Some(statement.end_byte()..block.end_byte())
}

/// Whether what comes after the statement isn't run after it.
fn leaves(statement: Node) -> bool {
    match statement.kind() {
        "return_statement" | "throw_statement" | "break_statement" | "continue_statement" | "yield_statement" => true,
        "block" => children(statement).into_iter().rfind(|c| c.is_named() && !c.kind().ends_with("comment")).is_some_and(leaves),
        "if_statement" => ["consequence", "alternative"].iter().all(|f| statement.child_by_field_name(f).is_some_and(leaves)),
        _ => false,
    }
}

/// Whether the loop's body has a `break` out of it (`own`: one without a
/// label is the loop's).
fn breaks(node: Node, own: bool) -> bool {
    match node.kind() {
        "break_statement" => own || node.named_child_count() > 0,
        "lambda_expression" | "class_body" => false,
        "while_statement" | "for_statement" | "enhanced_for_statement" | "do_statement" | "switch_expression" => children(node).into_iter().any(|c| breaks(c, false)),
        _ => children(node).into_iter().any(|c| breaks(c, own)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::locals;
    use super::*;

    /// `§` is before the `s` that a pattern declares, `✓` before its uses,
    /// `✗` before those of the field `s`.
    fn check(body: &str) {
        let text = format!("class A {{ Object s; void f(Object o, boolean b) {{ {body} }} }}");
        let mut plain = String::new();
        let (mut declared, mut ours, mut others) = (0, Vec::new(), Vec::new());
        for part in text.split_inclusive(['§', '✓', '✗']) {
            plain.push_str(part.trim_end_matches(['§', '✓', '✗']));
            match part.chars().last() {
                Some('§') => declared = plain.len(),
                Some('✓') => ours.push(plain.len()),
                Some('✗') => others.push(plain.len()),
                _ => {}
            }
        }
        let found = locals::resolve(Lang::Java, &plain, declared).unwrap_or_else(|| panic!("{plain}"));
        assert_eq!((found.decl, found.on_decl, found.member), (declared, true, false), "{plain}");
        assert_eq!(found.uses, ours, "{plain}");
        for at in &ours {
            assert_eq!(locals::resolve(Lang::Java, &plain, *at).map(|l| l.decl), Some(declared), "{}", &plain[*at..]);
        }
        for at in others {
            // The field.
            assert_eq!(locals::resolve(Lang::Java, &plain, at).map(|l| l.decl), plain.find("s;"), "{}", &plain[at..]);
        }
    }

    #[test]
    fn seen_where_the_pattern_matched() {
        check("if (o instanceof String §s && ✓s.isEmpty() || g(✗s)) { g(✗s); } g(✗s);");
        check("if (b && o instanceof final String §s) { g(✓s); } else { g(✗s); } g(✗s);");
        check("if (!(o instanceof String §s)) { g(✗s); return; } g(✓s); while (b) g(✓s);");
        check("if (!(o instanceof String §s) || ✓s.isEmpty()) throw e; g(✓s);");
        check("if (!(o instanceof String §s)) { g(✗s); } g(✗s);");
        check("if (!(o instanceof String §s)) g(✗s); else g(✓s);");
        check("g(o instanceof String §s ? ✓s : ✗s, ✗s);");
        check("while (!(o instanceof String §s)) { o = g(✗s); } g(✓s);");
        check("while (!(o instanceof String §s)) { if (b) break; } g(✗s);");
        check("for (; o instanceof String §s; g(✓s)) { g(✓s); } g(✗s);");
    }

    #[test]
    fn in_a_case_and_a_record() {
        check("switch (o) { case String §s when ✓s.isEmpty() -> g(✓s); default -> g(✗s); }");
        check("switch (o) { case String §s: g(✓s); g(✓s); break; default: g(✗s); }");
        check("switch (o) { case Box(Pair(var §s, int t), int u) -> { g(✓s, t); } default -> {} }");
        check("if (o instanceof A.Box(String §s) && ✓s.isEmpty()) g(✓s);");
    }

    #[test]
    fn shown_as_type_and_name() {
        let text = "class A { void f(Object o) { if (o instanceof final List<String> all && b) {} switch (o) { case P(var x, int y) -> {} } } }";
        let at = |name: &str| shown(text, text.find(name).unwrap());
        assert_eq!(at("all &&").as_deref(), Some("List<String> all"));
        assert_eq!(at("x,").as_deref(), Some("var x"));
        assert_eq!(at("y)").as_deref(), Some("int y"));
        assert_eq!(at("o)"), None);
    }

    #[test]
    fn completed_where_it_is_seen() {
        let names = |body: &str| -> Vec<(String, Option<String>)> {
            let text = format!("class A {{ void f(Object o) {{ {body} }} }}");
            let at = text.find('|').unwrap();
            locals::visible(Lang::Java, &text.replacen('|', "", 1), at).into_iter().filter(|v| v.name != "o").map(|v| (v.name, v.ty)).collect()
        };
        let string = |name: &str| vec![(name.to_owned(), Some("String".to_owned()))];
        assert_eq!(names("if (o instanceof String text) { te| }"), string("text"));
        assert_eq!(names("if (o instanceof String text && te|) {}"), string("text"));
        assert_eq!(names("if (o instanceof String text) { } te|"), []);
        assert_eq!(names("switch (o) { case Box(String text, var n) -> g(te|); }"), [string("text"), vec![("n".to_owned(), None)]].concat());
    }
}
