//! Comments an edit that joins or rewrites code has to keep: a `// …`
//! that code comes to follow on its line becomes `/* … */`, as IntelliJ's
//! `JoinLinesHandler.convertEndComments` does.

use super::intentions::Intention;
use std::ops::Range;

/// The comments of `code` written as Java and Kotlin do: where each is, and
/// whether it is a `// …`.
pub fn comments(code: &str) -> Vec<(Range<usize>, bool)> {
    let bytes = code.as_bytes();
    let until = |from: usize, end: &str| code[from..].find(end).map_or(code.len(), |i| from + i);
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.starts_with(b"//") {
            let end = until(at, "\n");
            out.push((at..at + code[at..end].trim_end().len(), true));
            at = end;
        } else if rest.starts_with(b"/*") {
            let end = (until(at + 2, "*/") + 2).min(code.len());
            out.push((at..end, false));
            at = end;
        } else if rest.starts_with(b"\"\"\"") {
            at = (until(at + 3, "\"\"\"") + 3).min(code.len());
        } else if matches!(rest[0], b'"' | b'\'') {
            // To the closing quote, at most to the line's end.
            let mut end = at + 1;
            while end < bytes.len() && bytes[end] != rest[0] && bytes[end] != b'\n' {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            at = end + 1;
        } else {
            at += 1;
        }
    }
    out
}

/// The comments next to one item of a comma-separated list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comments {
    /// Between the item before and this one.
    pub before: Vec<String>,
    /// After it, on its line.
    pub after: Vec<String>,
}

/// The comments of the list `code` (what is inside its parentheses) by the
/// item of `items` they are next to: the one before on its line (a `/* … */`
/// only before the `,`), else the next.
pub fn of_items(code: &str, items: &[Range<usize>]) -> Vec<Comments> {
    let mut out = vec![Comments::default(); items.len()];
    for (range, line) in comments(code) {
        // Those inside an item are part of its text.
        if items.iter().any(|item| item.start <= range.start && range.end <= item.end) {
            continue;
        }
        let comment = code[range.clone()].to_owned();
        let before = items.iter().rposition(|item| item.end <= range.start);
        let next = before.map_or(0, |i| i + 1);
        let same_line = before.filter(|&i| {
            let between = &code[items[i].end..range.start];
            !between.contains('\n') && (line || !between.contains(','))
        });
        match same_line {
            Some(i) => out[i].after.push(comment),
            None if next < items.len() => out[next].before.push(comment),
            None => {
                if let Some(last) = out.last_mut() {
                    last.after.push(comment);
                }
            }
        }
    }
    out
}

/// `items` with their comments, between parentheses: on one line, unless
/// `lines` gives the indent of each item and of the `)`, or a `// …` makes
/// each item need a line of its own.
pub fn join_items(items: &[(String, Comments)], lines: Option<(&str, &str)>, trailing_comma: bool, own_line: &str) -> String {
    let line = |comment: &String| comment.starts_with("//");
    let needs = items.iter().any(|(_, c)| c.before.iter().chain(&c.after).any(line));
    let indented = format!("{own_line}    ");
    let Some((pad, close)) = lines.or(needs.then_some((indented.as_str(), own_line))) else {
        let items: Vec<String> = items.iter().map(|(item, c)| c.before.iter().chain([item]).chain(&c.after).cloned().collect::<Vec<_>>().join(" ")).collect();
        return items.join(", ");
    };
    let mut out = String::new();
    for (i, (item, comments)) in items.iter().enumerate() {
        for comment in comments.before.iter().filter(|c| line(c) || c.contains('\n')) {
            out.push_str(&format!("\n{pad}{comment}"));
        }
        out.push_str(&format!("\n{pad}"));
        for comment in comments.before.iter().filter(|c| !line(c) && !c.contains('\n')) {
            out.push_str(&format!("{comment} "));
        }
        out.push_str(item);
        for comment in comments.after.iter().filter(|c| !line(c)) {
            out.push_str(&format!(" {comment}"));
        }
        if i + 1 < items.len() || trailing_comma {
            out.push(',');
        }
        for comment in comments.after.iter().filter(|c| line(c)) {
            out.push_str(&format!(" {comment}"));
        }
    }
    format!("{out}\n{close}")
}

/// Where the `// …` that `code` ends in starts.
pub fn line_comment_at_end(code: &str) -> Option<usize> {
    let (range, line) = comments(code).pop()?;
    (line && code[range.end..].chars().all(|c| matches!(c, ' ' | '\t' | '\r'))).then_some(range.start)
}

/// `// text` as `/* text */`.
pub fn as_block(comment: &str) -> String {
    let mut text = comment.strip_prefix("//").unwrap_or(comment).replace("*/", "* /");
    if text.starts_with(' ') && !text.ends_with(' ') {
        text.push(' ');
    }
    format!("/*{text}*/")
}

/// `new`, which takes the place of `old`, with each comment of `old`: a
/// `// …` that code now follows as a block comment. `None` when a comment is
/// gone. `caret` moves with the text before it.
fn keep(old: &str, new: &str, caret: usize) -> Option<(String, usize)> {
    let (mut new, mut caret) = (new.to_owned(), caret);
    let (mut lines, blocks): (Vec<_>, Vec<_>) = comments(old).into_iter().partition(|(_, line)| *line);
    // The same comment can be written more than once.
    for (range, _) in &blocks {
        let comment = &old[range.clone()];
        let written = |code: &str| comments(code).iter().filter(|(r, _)| &code[r.clone()] == comment).count();
        if written(&new) < written(old) {
            return None;
        }
    }
    // Those still whole first, so that none is taken for a longer one.
    let mut whole: Vec<usize> = Vec::new();
    lines.retain(|(range, _)| {
        let found = comments(&new).into_iter().find(|(r, line)| *line && new[r.clone()] == old[range.clone()] && !whole.contains(&r.start));
        whole.extend(found.as_ref().map(|(r, _)| r.start));
        found.is_none()
    });
    lines.sort_by_key(|(range, _)| std::cmp::Reverse(range.len()));
    for (range, _) in lines {
        let comment = &old[range];
        let block = as_block(comment);
        let followed = comments(&new).into_iter().find(|(r, line)| *line && new[r.clone()].starts_with(comment) && new[r.clone()].len() > comment.len());
        match followed {
            Some((found, _)) => {
                if caret >= found.start + comment.len() {
                    caret = caret + block.len() - comment.len();
                }
                new.replace_range(found.start..found.start + comment.len(), &block);
            }
            None if new.contains(&block) => {}
            None => return None,
        }
    }
    Some((new, caret))
}

/// The intention on `text` with its comments kept; `None` when it would lose
/// one.
pub fn keeping(text: &str, mut intention: Intention) -> Option<Intention> {
    let old = text.get(intention.range.clone())?;
    // The caret is in the text after the edit.
    let start = intention.range.start;
    let at = intention.caret.saturating_sub(start);
    let (replacement, caret) = keep(old, &intention.replacement, at)?;
    if intention.caret >= start {
        intention.caret = start + caret;
    }
    // A `// …` at the replacement's end would take what follows it along.
    let mut replacement = replacement;
    let follows = text[intention.range.end..].split('\n').next().is_some_and(|rest| !rest.trim().is_empty());
    if follows && let Some(at) = line_comment_at_end(&replacement) {
        let block = as_block(replacement[at..].trim_end());
        replacement.replace_range(at.., &block);
    }
    intention.replacement = replacement;
    Some(intention)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_comment_a_line_ends_in() {
        assert_eq!(line_comment_at_end("a() // b"), Some(4));
        assert_eq!(line_comment_at_end("val u = \"http://x\""), None);
        assert_eq!(line_comment_at_end("/*\n * http://x"), None);
        assert_eq!(line_comment_at_end("/* a */ b // c"), Some(10));
        assert_eq!(line_comment_at_end("// a\nb"), None);
        assert_eq!(as_block("// a */ b"), "/* a * / b */");
        assert_eq!(as_block("//a"), "/*a*/");
    }

    #[test]
    fn keeps_what_a_rewrite_would_lose() {
        let kept = |old: &str, new: &str| keep(old, new, new.len()).map(|(text, _)| text);
        assert_eq!(kept("a(\n1, // one\n2\n)", "a(1, // one 2)").as_deref(), Some("a(1, /* one */ 2)"));
        // Still on its own line.
        assert_eq!(kept("x // c\ny", "y // c\nx").as_deref(), Some("y // c\nx"));
        assert_eq!(kept("{\n// c\nreturn 1\n}", "= 1"), None);
        assert_eq!(kept("a /* b */ c", "a c"), None);
        assert_eq!(kept("f(a) // c", "a.f() /* c */").as_deref(), Some("a.f() /* c */"));
        // The caret after a changed comment moves with it.
        assert_eq!(keep("// c\nb", "// c b", 6), Some(("/* c */ b".to_owned(), 9)));
    }

    #[test]
    fn gives_each_item_its_comments() {
        let code = "\n    /* a */ x, // one\n    // two\n    y /* why */, z // three\n";
        let at = |item: &str| code.find(item).map(|i| i..i + item.len()).unwrap();
        let found = of_items(code, &[at("x"), at("y"), at("z")]);
        let of = |i: usize| (found[i].before.join("|"), found[i].after.join("|"));
        assert_eq!(of(0), ("/* a */".into(), "// one".into()));
        assert_eq!(of(1), ("// two".into(), "/* why */".into()));
        assert_eq!(of(2), (String::new(), "// three".into()));
        let items: Vec<(String, Comments)> = ["z", "y"].iter().map(|s| s.to_string()).zip([found[2].clone(), found[1].clone()]).collect();
        assert_eq!(join_items(&items, None, false, ""), "\n    z, // three\n    // two\n    y /* why */\n");
        let plain = [("b".to_owned(), Comments::default()), ("a".to_owned(), Comments { before: vec!["/* c */".into()], after: Vec::new() })];
        assert_eq!(join_items(&plain, None, false, ""), "b, /* c */ a");
    }

    #[test]
    fn keeps_a_comment_clear_of_what_follows_the_edit() {
        let text = "x(a // c\n) + 1";
        let intention = Intention { title: String::new(), range: 0..8, replacement: "y(a // c".to_owned(), caret: 0 };
        assert_eq!(keeping(text, intention.clone()).unwrap().replacement, "y(a // c");
        let whole = Intention { range: 0..10, replacement: "a // c".to_owned(), ..intention };
        assert_eq!(keeping(text, whole).unwrap().replacement, "a /* c */");
    }
}
