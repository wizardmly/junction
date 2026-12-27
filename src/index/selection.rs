//! Extend Selection (Ctrl+W), as IntelliJ's: the word at the caret, then
//! each enclosing syntax node, a block's contents before the block itself;
//! Shrink Selection goes back through the same steps.

use std::ops::Range;

use super::lang::Lang;
use super::symbols;
use crate::domain::line_edit::{line_end, line_start};

/// The next larger selection around `sel`; none at the whole text.
pub fn extend(lang: Option<Lang>, text: &str, sel: Range<usize>) -> Option<Range<usize>> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    if sel.is_empty() {
        let start = text[..sel.start].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(sel.start, |(i, _)| i);
        let end = text[sel.start..].char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(i, _)| sel.start + i);
        if start < end {
            return Some(start..end);
        }
    }
    let grows = |r: &Range<usize>| r.start <= sel.start && sel.end <= r.end && r.len() > sel.len();
    if let Some(tree) = lang.and_then(|lang| symbols::parse(lang, text)) {
        let mut node = tree.root_node().descendant_for_byte_range(sel.start, sel.end);
        while let Some(n) = node {
            let r = n.byte_range();
            // A block's contents (inside the braces, trimmed) come first.
            let body = &text[r.clone()];
            if r.len() >= 2 && matches!((body.as_bytes()[0], body.as_bytes()[body.len() - 1]), (b'{', b'}') | (b'(', b')') | (b'[', b']')) {
                let inner = &body[1..body.len() - 1];
                let lead = inner.len() - inner.trim_start().len();
                let trimmed = r.start + 1 + lead..r.start + 1 + inner.trim_end().len();
                if trimmed.start < trimmed.end && grows(&trimmed) {
                    return Some(trimmed);
                }
            }
            if grows(&r) {
                return Some(r);
            }
            node = n.parent();
        }
    }
    // No syntax: the line, then everything.
    let line = text[..sel.start].rfind('\n').map_or(0, |i| i + 1)..text[sel.end..].find('\n').map_or(text.len(), |i| sel.end + i);
    [line, 0..text.len()].into_iter().find(grows)
}

/// Move Statement Up / Down (Ctrl+Shift+↑/↓), as IntelliJ's: the statement
/// or declaration on the caret's line (all of its lines, a member's doc
/// comment too) swaps with the one before or after it in the same block,
/// the lines between them staying; a statement in a body moves into or out
/// of the blocks around it (`into_or_out_of_block`), elsewhere nothing
/// moves at the block's edge. Enum constants and `catch` sections swap
/// with their neighbours, the separators between them staying. Without
/// syntax, the lines move.
pub fn move_statement(lang: Option<Lang>, text: &str, sel: Range<usize>, up: bool) -> Option<crate::domain::line_edit::Edited> {
    let Some(tree) = lang.and_then(|lang| symbols::parse(lang, text)) else { return crate::domain::line_edit::move_lines(text, sel, up) };
    // A selection ending at a line's start leaves that line out.
    let sel = if sel.end > sel.start && sel.end == line_start(text, sel.end) && text[sel.start..sel.end - 1].contains(|c: char| !c.is_whitespace()) {
        sel.start..sel.end - 1
    } else {
        sel
    };
    let first = line_start(text, sel.start);
    let code = first + text[first..].len() - text[first..].trim_start_matches([' ', '\t']).len();
    if code >= text.len() || text[code..].starts_with('\n') {
        return crate::domain::line_edit::move_lines(text, sel, up);
    }
    let at_code = tree.root_node().descendant_for_byte_range(code, code)?;
    if let Some(moved) = move_in_list(text, at_code, sel.clone(), up) {
        return moved;
    }
    if text[code..].starts_with(['}', 'c', 'f']) {
        if let Some(moved) = move_catch(text, tree.root_node(), code, sel.clone(), up) {
            return moved;
        }
    }
    // The outermost node starting on this line, below the file itself.
    let mut node = at_code;
    while let Some(parent) = node.parent() {
        if parent.parent().is_none() || parent.start_byte() < first || is_statement_list(parent) {
            break;
        }
        node = parent;
    }
    // A later line of a statement or declaration (below its annotations,
    // a wrapped header or argument) moves all of it.
    let mut whole = false;
    if node.kind().contains("comment") {
        // A comment moves as lines of its own; a doc comment's later line, with its member.
        whole = node.start_byte() < first && node.parent().is_some_and(is_member_list) && text[node.byte_range()].starts_with("/**");
    } else if !text[code..].starts_with('}') {
        if let Some(unit) = enclosing_unit(node).filter(|u| u.start_byte() < first && !u.has_error()) {
            (node, whole) = (unit, true);
        }
    }
    if (node.start_byte() < first && !whole) || node.parent().is_none() {
        return None;
    }
    let lines_of = |from: tree_sitter::Node, to: tree_sitter::Node| line_start(text, from.start_byte())..line_end(text, to.end_byte().max(to.start_byte() + 1) - 1);
    // A member and its doc comment go together.
    let (from, to) = with_doc(text, node);
    let mine = lines_of(from, to);
    let mine = mine.start..mine.end.max(line_end(text, sel.end.max(sel.start)));
    let mut other = if up { from.prev_named_sibling() } else { to.next_named_sibling() };
    // A sibling on the same line (`a; b`) isn't a line of its own.
    while let Some(o) = other.filter(|o| if up { o.end_byte() > mine.start } else { o.start_byte() < mine.end }) {
        other = if up { o.prev_named_sibling() } else { o.next_named_sibling() };
    }
    // A comment outside Kotlin's `statements` meets its first or last statement.
    if let Some(list) = other.filter(|o| o.kind() == "statements") {
        other = if up { list.named_child(list.named_child_count().saturating_sub(1) as _) } else { list.named_child(0) };
    }
    // A statement goes into the block next to it, or out of its own block.
    if node.parent().is_some_and(is_statement_list) {
        if let Some(moved) = into_or_out_of_block(text, node, other, mine.clone(), sel.clone(), up) {
            return Some(moved);
        }
    }
    let (o_from, o_to) = with_doc(text, other?);
    // Enum constants swap without their `,` and `;`.
    if is_enum_constant(node) || is_enum_constant(o_to) {
        if !(is_enum_constant(node) && is_enum_constant(o_to)) {
            return None;
        }
        let (a, b) = if up { (o_from.start_byte()..o_to.end_byte(), from.start_byte()..to.end_byte()) } else { (from.start_byte()..to.end_byte(), o_from.start_byte()..o_to.end_byte()) };
        return Some(swap(text, a, b, up, sel));
    }
    let theirs = lines_of(o_from, o_to);
    let (a, b) = if up { (theirs.clone(), mine.clone()) } else { (mine.clone(), theirs.clone()) };
    let gap = &text[a.end..b.start];
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..a.start]);
    out.push_str(&text[b.clone()]);
    out.push_str(gap);
    out.push_str(&text[a.clone()]);
    out.push_str(&text[b.end..]);
    // The selection moves with its statement.
    let shift = |at: usize| if up { at - mine.start + a.start } else { at - mine.start + a.start + b.len() + gap.len() };
    Some(crate::domain::line_edit::Edited { text: out, selection: shift(sel.start)..shift(sel.end) })
}

/// Kotlin's `KotlinExpressionMover` in a parameter or argument list written
/// one per line: the line's parameters swap with the line above or below,
/// the commas staying where they were and an end-of-line comment going
/// with its parameter. At the list's edge, or next to a line shared with a
/// bracket, nothing moves. None when the caret's line isn't in such a list.
fn move_in_list(text: &str, at_code: tree_sitter::Node, sel: Range<usize>, up: bool) -> Option<Option<crate::domain::line_edit::Edited>> {
    let mut child = at_code;
    let list = loop {
        let parent = child.parent()?;
        if matches!(parent.kind(), "value_arguments" | "function_value_parameters" | "primary_constructor") {
            break parent;
        }
        if is_statement_list(parent) || is_member_list(parent) || matches!(parent.kind(), "lambda_literal" | "function_body" | "anonymous_initializer") {
            return None;
        }
        child = parent;
    };
    if !child.is_named() || child.kind().contains("comment") || list.has_error() {
        return None;
    }
    // The elements, those sharing a line taken together.
    let mut cursor = list.walk();
    let mut groups: Vec<Range<usize>> = Vec::new();
    for e in list.named_children(&mut cursor).filter(|e| !e.kind().contains("comment") && e.kind() != "modifiers") {
        match groups.last_mut() {
            Some(g) if line_start(text, g.end) == line_start(text, e.start_byte()) => g.end = e.end_byte(),
            _ => groups.push(e.byte_range()),
        }
    }
    let i = groups.iter().position(|g| g.start <= child.start_byte() && child.end_byte() <= g.end)?;
    let Some(j) = (if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < groups.len()) }) else { return Some(None) };
    // A line of its own: the elements, maybe a comma, maybe a `//` comment.
    struct Slot<'a> { lines: Range<usize>, core: &'a str, comma: bool, tail: &'a str }
    let slot = |g: &Range<usize>| {
        let lines = line_start(text, g.start)..line_end(text, g.end);
        if !text[lines.start..g.start].trim().is_empty() {
            return None;
        }
        let rest = text[g.end..lines.end].trim_start();
        let (comma, tail) = match rest.strip_prefix(',') {
            Some(after) => (true, after),
            None => (false, &text[g.end..lines.end]),
        };
        let t = tail.trim();
        (t.is_empty() || t.starts_with("//")).then(|| Slot { lines: lines.clone(), core: &text[lines.start..g.end], comma, tail })
    };
    let (Some(mine), Some(theirs)) = (slot(&groups[i]), slot(&groups[j])) else { return Some(None) };
    let (a, b) = if up { (&theirs, &mine) } else { (&mine, &theirs) };
    let line = |s: &Slot, at: &Slot| format!("{}{}{}", s.core, if at.comma { "," } else { "" }, s.tail);
    let (new_a, new_b) = (line(b, a), line(a, b));
    let mut out = String::with_capacity(text.len() + 1);
    out.push_str(&text[..a.lines.start]);
    out.push_str(&new_a);
    out.push_str(&text[a.lines.end..b.lines.start]);
    out.push_str(&new_b);
    out.push_str(&text[b.lines.end..]);
    let start = if up { a.lines.start } else { a.lines.start + new_a.len() + (b.lines.start - a.lines.end) };
    let shift = |at: usize| start + at.clamp(mine.lines.start, mine.lines.end).saturating_sub(mine.lines.start).min(mine.core.len());
    Some(Some(crate::domain::line_edit::Edited { selection: shift(sel.start)..shift(sel.end), text: out }))
}

/// A list of members: a class or enum body, the file itself.
fn is_member_list(n: tree_sitter::Node) -> bool {
    matches!(
        n.kind(),
        "class_body" | "interface_body" | "enum_body" | "enum_body_declarations" | "annotation_type_body" | "constructor_body"
            | "module_body" | "program" | "enum_class_body" | "source_file"
    )
}

/// The statement or member `n` is part of, unless that is a `when` or
/// `switch` whose branches move on their own.
fn enclosing_unit(n: tree_sitter::Node) -> Option<tree_sitter::Node> {
    let mut n = n;
    loop {
        let parent = n.parent()?;
        if is_statement_list(parent) || is_member_list(parent) {
            return Some(n);
        }
        if matches!(parent.kind(), "when_expression" | "when_entry" | "switch_block" | "switch_block_statement_group" | "switch_rule") {
            return None;
        }
        n = parent;
    }
}

/// A member with the doc comment above it (`n` being either of them), as
/// in IntelliJ's PSI, where the Javadoc / KDoc belongs to the declaration.
fn with_doc<'t>(text: &str, n: tree_sitter::Node<'t>) -> (tree_sitter::Node<'t>, tree_sitter::Node<'t>) {
    let is_doc = |c: tree_sitter::Node| c.kind().contains("comment") && text[c.byte_range()].starts_with("/**");
    if !n.parent().is_some_and(is_member_list) {
        return (n, n);
    }
    if is_doc(n) {
        if let Some(next) = n.next_named_sibling().filter(|x| !x.kind().contains("comment")) {
            return (n, next);
        }
    } else if let Some(doc) = n.prev_named_sibling().filter(|p| is_doc(*p)) {
        return (doc, n);
    }
    (n, n)
}

fn is_enum_constant(n: tree_sitter::Node) -> bool {
    matches!(n.kind(), "enum_constant" | "enum_entry")
}

/// `a` and `b` (`a` first) swapped; the selection goes with the moving one,
/// `b` going up or `a` down.
fn swap(text: &str, a: Range<usize>, b: Range<usize>, up: bool, sel: Range<usize>) -> crate::domain::line_edit::Edited {
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..a.start]);
    out.push_str(&text[b.clone()]);
    out.push_str(&text[a.end..b.start]);
    out.push_str(&text[a.clone()]);
    out.push_str(&text[b.end..]);
    let mine = if up { b.clone() } else { a.clone() };
    let new_start = if up { a.start } else { b.end - a.len() };
    let shift = |at: usize| {
        if mine.start <= at && at <= mine.end {
            return at - mine.start + new_start;
        }
        // Before it on its first line: the same column there.
        if at < mine.start && line_start(text, at) == line_start(text, mine.start) {
            let col = line_start(&out, new_start) + at - line_start(text, at);
            if col <= new_start && out.is_char_boundary(col) {
                return col;
            }
        }
        if at < mine.start { new_start } else { new_start + mine.len() }
    };
    let selection = shift(sel.start)..shift(sel.end);
    crate::domain::line_edit::Edited { text: out, selection }
}

/// On a `} catch (…) {` (or `catch (…) {`) line, IntelliJ's catch section mover: the
/// section swaps with the `catch` before or after it, or nothing moves.
/// None when the line isn't a `catch` or `finally`.
fn move_catch(text: &str, root: tree_sitter::Node, code: usize, sel: Range<usize>, up: bool) -> Option<Option<crate::domain::line_edit::Edited>> {
    let rest = text[code..].strip_prefix('}').unwrap_or(&text[code..]);
    let at = text.len() - rest.trim_start_matches([' ', '\t']).len();
    let word = |w: &str| text[at..].strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$'));
    let is_catch = |n: &tree_sitter::Node| matches!(n.kind(), "catch_clause" | "catch_block");
    let mut node = root.descendant_for_byte_range(at, at)?;
    if word("finally") && node.parent().is_some_and(|p| p.kind().starts_with("finally")) {
        return Some(None);
    }
    if !word("catch") {
        return None;
    }
    while !is_catch(&node) {
        node = node.parent()?;
    }
    let Some(other) = (if up { node.prev_named_sibling() } else { node.next_named_sibling() }).filter(is_catch) else { return Some(None) };
    let (a, b) = if up { (other.byte_range(), node.byte_range()) } else { (node.byte_range(), other.byte_range()) };
    Some(Some(swap(text, a, b, up, sel)))
}

/// A list of statements: a Kotlin body's `statements`, a Java `{ … }`
/// (a constructor's is a kind of its own).
fn is_statement_list(n: tree_sitter::Node) -> bool {
    matches!(n.kind(), "statements" | "block" | "constructor_body")
}

/// A statement with blocks a statement can move into and out of.
fn is_compound(n: tree_sitter::Node) -> bool {
    matches!(
        n.kind(),
        "if_expression" | "for_statement" | "while_statement" | "do_while_statement" | "try_expression" | "call_expression"
            | "if_statement" | "enhanced_for_statement" | "do_statement" | "try_statement" | "try_with_resources_statement"
            | "synchronized_statement" | "block"
    )
}

/// IntelliJ's Move Statement across a block's edge: up into the block that
/// ends just above (before its `}`), down into the one that starts just
/// below (after its `{`); at its own block's edge, out of it, before or
/// after the statement the block belongs to, or into the neighbouring
/// `} else {` / `} catch (…) {` block. The lines are reindented.
fn into_or_out_of_block(text: &str, node: tree_sitter::Node, other: Option<tree_sitter::Node>, mine: Range<usize>, sel: Range<usize>, up: bool) -> Option<crate::domain::line_edit::Edited> {
    let line = |at: usize| line_start(text, at)..line_end(text, at);
    let indent = |at: usize| {
        let l = &text[line(at)];
        &l[..l.len() - l.trim_start_matches([' ', '\t']).len()]
    };
    let unit = if indent(mine.start).starts_with('\t') { "\t" } else { "    " };
    let blank = |r: &Range<usize>| text[r.clone()].trim().is_empty();
    // The statement that a statement list belongs to.
    let outer = || {
        let mut n = node.parent()?;
        while !n.parent().is_some_and(is_statement_list) {
            n = n.parent()?;
        }
        Some(n).filter(|n| is_compound(*n))
    };
    let (at, new_indent) = match other {
        Some(s) if up => {
            let last = line(s.end_byte() - 1);
            if !is_compound(s) || !text[last.clone()].trim_start().starts_with('}') || last.start <= s.start_byte() {
                return None;
            }
            (last.start, format!("{}{unit}", indent(last.start)))
        }
        Some(s) => {
            if !is_compound(s) {
                return None;
            }
            let mut l = line(s.start_byte());
            while !text[l.clone()].trim_end().ends_with('{') {
                if l.end >= s.end_byte() {
                    return None;
                }
                l = line(l.end + 1);
            }
            (l.end + 1, format!("{}{unit}", indent(s.start_byte())))
        }
        None if up => {
            let mut l = line(mine.start);
            loop {
                l = line(l.start.checked_sub(1)?);
                if !blank(&l) {
                    break;
                }
            }
            let brace = text[l.clone()].trim();
            if !brace.ends_with('{') {
                return None;
            }
            if brace.starts_with('}') {
                (l.start, format!("{}{unit}", indent(l.start)))
            } else {
                let o = outer()?;
                (line_start(text, o.start_byte()), indent(o.start_byte()).to_owned())
            }
        }
        None => {
            let mut l = line(mine.end);
            loop {
                if l.end >= text.len() {
                    return None;
                }
                l = line(l.end + 1);
                if !blank(&l) {
                    break;
                }
            }
            let brace = text[l.clone()].trim();
            if !brace.starts_with('}') {
                return None;
            }
            if brace.ends_with('{') {
                (l.end + 1, format!("{}{unit}", indent(l.start)))
            } else {
                let o = outer()?;
                let end = line_end(text, o.end_byte() - 1);
                if end >= text.len() {
                    return None;
                }
                (end + 1, indent(o.start_byte()).to_owned())
            }
        }
    };
    if mine.end >= text.len() || (mine.start..=mine.end).contains(&at) && at != mine.start {
        return None;
    }
    // The lines, reindented, and where the selection lands in them.
    let old_indent = indent(mine.start);
    let mut moved = String::new();
    let mut starts = Vec::new();
    for l in text[mine.clone()].split('\n') {
        starts.push(moved.len());
        if let Some(rest) = l.strip_prefix(old_indent).filter(|r| !r.trim().is_empty()) {
            moved.push_str(&new_indent);
            moved.push_str(rest);
        } else if !l.trim().is_empty() {
            moved.push_str(l);
        }
        moved.push('\n');
    }
    let shift = |o: usize| {
        let rel = o.clamp(mine.start, mine.end) - mine.start;
        let (i, line_rel) = text[mine.start..mine.start + rel].split('\n').enumerate().last().map(|(i, l)| (i, l.len())).unwrap_or((0, 0));
        let col = if line_rel >= old_indent.len() { line_rel - old_indent.len() + new_indent.len() } else { line_rel.min(new_indent.len()) };
        starts[i] + col
    };
    let removed = mine.start..mine.end + 1;
    let mut out = String::with_capacity(text.len() + moved.len());
    let base = if at <= mine.start {
        out.push_str(&text[..at]);
        let base = out.len();
        out.push_str(&moved);
        out.push_str(&text[at..removed.start]);
        out.push_str(&text[removed.end..]);
        base
    } else {
        out.push_str(&text[..removed.start]);
        out.push_str(&text[removed.end..at]);
        let base = out.len();
        out.push_str(&moved);
        out.push_str(&text[at..]);
        base
    };
    Some(crate::domain::line_edit::Edited { text: out, selection: base + shift(sel.start)..base + shift(sel.end.max(sel.start)) })
}

/// Move Element Left / Right (Ctrl+Alt+Shift+←/→), as IntelliJ's: the
/// argument, parameter or list item at the caret swaps with the one before
/// or after it, in the nearest comma-separated list around the caret.
pub fn move_element(lang: Option<Lang>, text: &str, sel: Range<usize>, left: bool) -> Option<crate::domain::line_edit::Edited> {
    let tree = symbols::parse(lang?, text)?;
    let mut node = tree.root_node().descendant_for_byte_range(sel.start, sel.end);
    while let Some(list) = node {
        node = list.parent();
        let mut cursor = list.walk();
        let children: Vec<tree_sitter::Node> = list.children(&mut cursor).collect();
        if !children.iter().any(|c| c.kind() == ",") {
            continue;
        }
        // The elements: the runs between commas, without the brackets.
        let mut elements: Vec<Range<usize>> = Vec::new();
        let mut run: Option<Range<usize>> = None;
        for (i, c) in children.iter().enumerate() {
            let bracket = !c.is_named() && (i == 0 || i == children.len() - 1) && matches!(c.kind(), "(" | ")" | "[" | "]" | "{" | "}" | "<" | ">");
            if c.kind() == "," || bracket {
                elements.extend(run.take());
                continue;
            }
            run = Some(match run {
                Some(r) => r.start..c.end_byte(),
                None => c.start_byte()..c.end_byte(),
            });
        }
        elements.extend(run);
        let Some(at) = elements.iter().position(|r| r.start <= sel.start && sel.end <= r.end) else { continue };
        let other = if left { at.checked_sub(1)? } else { at + 1 };
        let (mine, theirs) = (elements[at].clone(), elements.get(other)?.clone());
        let (a, b) = if left { (theirs, mine.clone()) } else { (mine.clone(), theirs) };
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..a.start]);
        out.push_str(&text[b.clone()]);
        out.push_str(&text[a.end..b.start]);
        out.push_str(&text[a.clone()]);
        out.push_str(&text[b.end..]);
        let new_start = if left { a.start } else { b.end - mine.len() };
        let shift = |at: usize| at - mine.start + new_start;
        return Some(crate::domain::line_edit::Edited { text: out, selection: shift(sel.start)..shift(sel.end) });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_through_the_syntax() {
        let text = "fun f() {\n    val x = foo(a + b)\n}\n";
        let at = text.find("a +").unwrap();
        let mut sel = at..at;
        let mut steps = Vec::new();
        while let Some(next) = extend(Some(Lang::Kotlin), text, sel.clone()) {
            steps.push(text[next.clone()].to_owned());
            sel = next;
            if steps.len() > 12 {
                break;
            }
        }
        assert_eq!(&steps[..3], ["a", "a + b", "(a + b)"]);
        assert!(steps.contains(&"foo(a + b)".to_owned()), "{steps:?}");
        assert!(steps.contains(&"val x = foo(a + b)".to_owned()), "{steps:?}");
        assert_eq!(steps.last().unwrap(), text);
        assert_eq!(extend(None, "one\ntwo", 5..6), Some(4..7));
    }

    #[test]
    fn moves_whole_statements() {
        let text = "class A {\n    fun f() {\n        a()\n    }\n\n    fun g() = 1\n}\n";
        let at = text.find("fun g").unwrap();
        let up = move_statement(Some(Lang::Kotlin), text, at..at, true).unwrap();
        assert_eq!(up.text, "class A {\n    fun g() = 1\n\n    fun f() {\n        a()\n    }\n}\n");
        assert_eq!(&up.text[up.selection.start..up.selection.start + 5], "fun g");
        // And back down past the whole function.
        let down = move_statement(Some(Lang::Kotlin), &up.text, up.selection.clone(), false).unwrap();
        assert_eq!(down.text, text);
        assert_eq!(down.selection, at..at);
        // At the block's edge: nothing.
        let f = text.find("fun f").unwrap();
        assert!(move_statement(Some(Lang::Kotlin), text, f..f, true).is_none());
        // Statements in a body.
        let body = "void m() {\n    int x = 1;\n    foo(x,\n        2);\n    bar();\n}\n";
        let at = body.find("int x").unwrap();
        let down = move_statement(Some(Lang::Java), body, at..at, false).unwrap();
        assert_eq!(down.text, "void m() {\n    foo(x,\n        2);\n    int x = 1;\n    bar();\n}\n");
    }

    #[test]
    fn moves_after_intellij_java_cases() {
        let mv = |lang, text: &str, at: &str, up| {
            let at = text.find(at).unwrap();
            move_statement(Some(lang), text, at..at, up).map(|m| m.text)
        };
        // A later line of a declaration moves all of it, a doc comment too.
        let class = "class A {\n    void x() {}\n    /** Doc */\n    @Ann\n    void g() {\n    }\n}\n";
        let up = "class A {\n    /** Doc */\n    @Ann\n    void g() {\n    }\n    void x() {}\n}\n";
        assert_eq!(mv(Lang::Java, class, "void g", true).as_deref(), Some(up));
        assert_eq!(mv(Lang::Java, class, "Doc", true).as_deref(), Some(up));
        assert_eq!(mv(Lang::Java, up, "void x", true).as_deref(), Some(class));
        // Enum constants keep the separators where they are.
        let e = "enum E {\n    A,\n    /** b */\n    B;\n\n    void f() {}\n}\n";
        assert_eq!(mv(Lang::Java, e, "A,", false).as_deref(), Some("enum E {\n    /** b */\n    B,\n    A;\n\n    void f() {}\n}\n"));
        assert_eq!(mv(Lang::Java, e, "B;", false), None);
        // A `} catch (…) {` line swaps the catch sections.
        let t = "class A {\n  void m() {\n    try {\n      a();\n    } catch (IOException e) {\n      b();\n    } catch (Error e) {\n      c();\n    }\n  }\n}\n";
        let swapped = "class A {\n  void m() {\n    try {\n      a();\n    } catch (Error e) {\n      c();\n    } catch (IOException e) {\n      b();\n    }\n  }\n}\n";
        assert_eq!(mv(Lang::Java, t, "} catch (Error", true).as_deref(), Some(swapped));
        assert_eq!(mv(Lang::Java, t, "} catch (IO", false).as_deref(), Some(swapped));
        assert_eq!(mv(Lang::Java, t, "} catch (IO", true), None);
        // A selection ending at a line's start leaves that line where it is.
        let body = "void m() {\n    // c\n    a();\n\n    // d\n}\n";
        let (s, e) = (body.find("a();").unwrap(), body.find("    // d").unwrap());
        assert_eq!(move_statement(Some(Lang::Java), body, s..e, true).unwrap().text, "void m() {\n    a();\n\n    // c\n    // d\n}\n");
        // Kotlin: a comment line is a line of its own, a wrapped call all of it.
        let kt = "fun f() {\n    // c\n    val x = 1\n    foo(1,\n        2)\n}\n";
        assert_eq!(mv(Lang::Kotlin, kt, "// c", false).as_deref(), Some("fun f() {\n    val x = 1\n    // c\n    foo(1,\n        2)\n}\n"));
        // An argument sharing its line with the `)` stays, as in Kotlin's mover.
        assert_eq!(mv(Lang::Kotlin, kt, "2)", true), None);
        let chain = "fun f() {\n    val x = 1\n    foo()\n        .bar()\n}\n";
        assert_eq!(mv(Lang::Kotlin, chain, ".bar", true).as_deref(), Some("fun f() {\n    foo()\n        .bar()\n    val x = 1\n}\n"));
    }

    #[test]
    fn moves_kotlin_parameters_and_arguments() {
        let mv = |text: &str, at: &str, up| {
            let at = text.find(at).unwrap();
            move_statement(Some(Lang::Kotlin), text, at..at, up).map(|m| (m.text.clone(), m.text[m.selection.start..].lines().next().unwrap().to_owned()))
        };
        // The commas stay where they are, the comments go along.
        let call = "val x = foo(\n    a, // a\n    b, // b\n    c // c\n)\n";
        let (down, caret) = mv(call, "a,", false).unwrap();
        assert_eq!(down, "val x = foo(\n    b, // b\n    a, // a\n    c // c\n)\n");
        assert_eq!(caret, "a, // a");
        assert_eq!(mv(call, "b,", false).unwrap().0, "val x = foo(\n    a, // a\n    c, // c\n    b // b\n)\n");
        // Parameters, in a function and a class; a trailing comma stays.
        let fun = "class A {\n    fun f(\n        b: Int,\n        a: Int = 1,\n    ) {\n    }\n    class B\n}\n";
        assert_eq!(mv(fun, "b: Int", false).unwrap().0, "class A {\n    fun f(\n        a: Int = 1,\n        b: Int,\n    ) {\n    }\n    class B\n}\n");
        let class = "class A(\n    val b: Int,\n    private val a: Int\n)\n";
        assert_eq!(mv(class, "private", true).unwrap().0, "class A(\n    private val a: Int,\n    val b: Int\n)\n");
        // Elements sharing a line move together.
        let shared = "val x = listOf(\n    1,\n    4,\n    2, 3\n)\n";
        assert_eq!(mv(shared, "2, 3", true).unwrap().0, "val x = listOf(\n    1,\n    2, 3,\n    4\n)\n");
        // At the list's edge, or next to a bracket's line: nothing.
        assert_eq!(mv(call, "a,", true), None);
        assert_eq!(mv("fun t(\n    x: String,\n    y: Int) {\n}\n", "y: Int", true), None);
    }

    #[test]
    fn moves_statements_into_and_out_of_blocks() {
        let mv = |lang, text: &str, at: &str, up| {
            let at = text.find(at).unwrap();
            let moved = move_statement(Some(lang), text, at..at, up).unwrap();
            (moved.text.clone(), moved.text[moved.selection.start..].lines().next().unwrap().to_owned())
        };
        let kt = "fun f() {\n    a()\n    if (x) {\n        b()\n    } else {\n        c()\n    }\n    d()\n}\n";
        // Down into the `if`, after its `{`.
        let (down, caret) = mv(Lang::Kotlin, kt, "a()", false);
        assert_eq!(down, "fun f() {\n    if (x) {\n        a()\n        b()\n    } else {\n        c()\n    }\n    d()\n}\n");
        assert_eq!(caret, "a()");
        // Up out of it again.
        assert_eq!(mv(Lang::Kotlin, &down, "a()", true).0, kt);
        // Up into the `else` block, before its `}`.
        assert_eq!(mv(Lang::Kotlin, kt, "d()", true).0, "fun f() {\n    a()\n    if (x) {\n        b()\n    } else {\n        c()\n        d()\n    }\n}\n");
        // From the `if` block down into the `else` block, and back up.
        let (else_first, _) = mv(Lang::Kotlin, kt, "b()", false);
        assert_eq!(else_first, "fun f() {\n    a()\n    if (x) {\n    } else {\n        b()\n        c()\n    }\n    d()\n}\n");
        assert_eq!(mv(Lang::Kotlin, &else_first, "b()", true).0, kt);
        // Down out of the `else` block.
        assert_eq!(mv(Lang::Kotlin, kt, "c()", false).0, "fun f() {\n    a()\n    if (x) {\n        b()\n    } else {\n    }\n    c()\n    d()\n}\n");
        // A function body's edge: nothing.
        let first = kt.find("a()").unwrap();
        assert!(move_statement(Some(Lang::Kotlin), kt, first..first, true).is_none());
        // Java: a multi-line statement into a loop, reindented.
        let java = "class A {\n    void m() {\n        foo(1,\n            2);\n        for (int i : xs) {\n            e();\n        }\n    }\n}\n";
        let (down, _) = mv(Lang::Java, java, "foo", false);
        assert_eq!(down, "class A {\n    void m() {\n        for (int i : xs) {\n            foo(1,\n                2);\n            e();\n        }\n    }\n}\n");
        assert_eq!(mv(Lang::Java, &down, "foo", true).0, java);
        // A constructor's body is a block too.
        let ctor = "class A {\n    A() {\n        a();\n        if (x) {\n            b();\n        }\n    }\n}\n";
        let (down, _) = mv(Lang::Java, ctor, "a()", false);
        assert_eq!(down, "class A {\n    A() {\n        if (x) {\n            a();\n            b();\n        }\n    }\n}\n");
        assert_eq!(mv(Lang::Java, &down, "a()", true).0, ctor);
        let ctor = "class A {\n    A() {\n        int x = 1;\n        foo(x,\n            2);\n    }\n}\n";
        assert_eq!(mv(Lang::Java, ctor, "int x", false).0, "class A {\n    A() {\n        foo(x,\n            2);\n        int x = 1;\n    }\n}\n");
        let edge = ctor.find("int x").unwrap();
        assert!(move_statement(Some(Lang::Java), ctor, edge..edge, true).is_none());
        // A plain statement still swaps.
        let plain = "fun f() {\n    a()\n    b()\n}\n";
        assert_eq!(mv(Lang::Kotlin, plain, "a()", false).0, "fun f() {\n    b()\n    a()\n}\n");
    }

    #[test]
    fn moves_list_elements() {
        let text = "fun f(a: Int, b: String = \"x\") = g(one, h(2, 3), last)\n";
        let at = text.find("h(").unwrap();
        let right = move_element(Some(Lang::Kotlin), text, at..at, false).unwrap();
        assert_eq!(right.text, "fun f(a: Int, b: String = \"x\") = g(one, last, h(2, 3))\n");
        assert_eq!(&right.text[right.selection.start..right.selection.start + 2], "h(");
        let inner = text.find("3)").unwrap();
        assert_eq!(move_element(Some(Lang::Kotlin), text, inner..inner, true).unwrap().text, "fun f(a: Int, b: String = \"x\") = g(one, h(3, 2), last)\n");
        let param = text.find("b: S").unwrap();
        assert_eq!(move_element(Some(Lang::Kotlin), text, param..param, true).unwrap().text, "fun f(b: String = \"x\", a: Int) = g(one, h(2, 3), last)\n");
        // At the end: nothing.
        let last = text.find("last").unwrap();
        assert!(move_element(Some(Lang::Kotlin), text, last..last, false).is_none());
        let java = "class A { void m(int x, long y) { m(1, 2L); } }";
        let at = java.find("int x").unwrap();
        assert_eq!(move_element(Some(Lang::Java), java, at..at, false).unwrap().text, "class A { void m(long y, int x) { m(1, 2L); } }");
    }
}
