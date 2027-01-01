//! Comments an edit that joins or rewrites code has to keep: a `// …`
//! that code comes to follow on its line becomes `/* … */`, as IntelliJ's
//! `JoinLinesHandler.convertEndComments` does.

use super::intentions::Intention;
use std::ops::Range;

/// The comments of `code` written as Java and Kotlin do: where each is, and
/// whether it is a `// …`.
fn comments(code: &str) -> Vec<(Range<usize>, bool)> {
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
    fn keeps_a_comment_clear_of_what_follows_the_edit() {
        let text = "x(a // c\n) + 1";
        let intention = Intention { title: String::new(), range: 0..8, replacement: "y(a // c".to_owned(), caret: 0 };
        assert_eq!(keeping(text, intention.clone()).unwrap().replacement, "y(a // c");
        let whole = Intention { range: 0..10, replacement: "a // c".to_owned(), ..intention };
        assert_eq!(keeping(text, whole).unwrap().replacement, "a /* c */");
    }
}
