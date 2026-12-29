//! TODO items, as IntelliJ finds them: comments matching the TODO patterns
//! (by default `\btodo\b.*` and `\bfixme\b.*`, case-insensitive).

use std::ops::Range;
use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};

/// IntelliJ's default patterns, as one search: the keyword starts an item
/// that runs to the end of the line.
pub const DEFAULT_PATTERN: &str = r"\b(?:todo|fixme)\b";

/// A TODO item of an editor's text.
#[derive(Debug, PartialEq)]
pub struct TodoItem {
    /// From the keyword to the end of the comment's line.
    pub range: Range<usize>,
    /// The comment lines that go on with it: those indented past the
    /// keyword's column.
    pub more: Vec<Range<usize>>,
}

/// The TODO items of `text`, whose comments are at `comments` (in order), as
/// IntelliJ's `IndexPatternSearcher` finds them.
pub fn items(text: &str, comments: &[Range<usize>]) -> Vec<TodoItem> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| RegexBuilder::new(&format!("{DEFAULT_PATTERN}.*")).case_insensitive(true).build().unwrap());
    let comments: Vec<Comment> = comments.iter().map(|c| Comment::new(text, c)).collect();
    let mut found = Vec::new();
    for (ix, comment) in comments.iter().enumerate() {
        for m in PATTERN.find_iter(&text[comment.content.clone()]) {
            let start = comment.content.start + m.start();
            let end = start + m.as_str().trim_end().len();
            found.push(TodoItem { range: start..end, more: continuation(text, start, &comments[ix..], &PATTERN) });
        }
    }
    found
}

/// A comment without what opens and closes it.
struct Comment {
    content: Range<usize>,
    /// What a continuation line may have before its text, besides spaces.
    prefix: &'static [char],
}

impl Comment {
    fn new(text: &str, range: &Range<usize>) -> Self {
        const KINDS: [(&str, &str, &[char]); 5] = [("//", "", &['/']), ("/*", "*/", &['*']), ("<!--", "-->", &[]), ("--", "", &['-']), ("#", "", &['#'])];
        let all = &text[range.clone()];
        let (open, close, prefix) = KINDS.iter().find(|k| all.starts_with(k.0)).copied().unwrap_or(("", "", &[]));
        let end = if !close.is_empty() && all.len() >= open.len() + close.len() && all.ends_with(close) { range.end - close.len() } else { range.end };
        Comment { content: range.start + open.len()..end, prefix }
    }
}

/// The lines after the one with the item starting at `start` that belong to
/// it (`IndexPatternSearcher.findContinuation`). `comments[0]` has the item.
fn continuation(text: &str, start: usize, comments: &[Comment], pattern: &Regex) -> Vec<Range<usize>> {
    let line_of = |at: usize| text[..at].rfind('\n').map_or(0, |p| p + 1);
    let end_of = |at: usize| text[at..].find('\n').map_or(text.len(), |p| at + p);
    let column = text[line_of(start)..start].chars().count();
    // The first comment's own column, which the later lines' may not pass.
    let comment_column = text.get(line_of(start)..comments[0].content.start).map_or(0, |before| before.chars().count());
    let mut comments = comments.iter();
    let Some(mut comment) = comments.next() else { return Vec::new() };
    let mut line_end = end_of(start);
    let mut more = Vec::new();
    while line_end < text.len() {
        let line = line_end + 1;
        line_end = end_of(line);
        // The keyword's column on this line: blank, with text after it.
        let Some(at) = text[line..line_end].char_indices().nth(column).map(|(p, _)| line + p) else { break };
        let rest = text[at..line_end].trim_start();
        let first = line_end - rest.len();
        if first == at || rest.trim_end().is_empty() {
            break;
        }
        if first >= comment.content.end {
            let Some(next) = comments.next() else { break };
            comment = next;
            if first < comment.content.start || first >= comment.content.end {
                break;
            }
        }
        let opens = comment.content.start.max(line);
        let ends = comment.content.end.min(line_end);
        if at < opens || text[line..opens].chars().count() > comment_column || !text[opens..at].chars().all(|c| c.is_whitespace() || comment.prefix.contains(&c)) {
            break;
        }
        if pattern.is_match(&text[opens..ends]) {
            break;
        }
        more.push(first..first + text[first..ends].trim_end().len());
    }
    more
}

/// The highlighted part of a found line: from the keyword to the end of
/// the comment (a closing `*/` or `-->` stays out).
pub fn item_range(line: &str, keyword: &Range<usize>) -> Range<usize> {
    let rest = &line[keyword.start..];
    let end = ["*/", "-->"].iter().filter_map(|close| rest.find(close)).min().unwrap_or(rest.len());
    keyword.start..keyword.start + rest[..end].trim_end().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_runs_to_the_comment_end() {
        let line = "val x = 1 // TODO: remove";
        let k = line.find("TODO").unwrap();
        assert_eq!(&line[item_range(line, &(k..k + 4))], "TODO: remove");
        let line = "/* FIXME later */ call()";
        let k = line.find("FIXME").unwrap();
        assert_eq!(&line[item_range(line, &(k..k + 5))], "FIXME later");
        let re = regex::RegexBuilder::new(DEFAULT_PATTERN).case_insensitive(true).build().unwrap();
        assert!(re.is_match("// todo fix") && re.is_match("# FIXME") && !re.is_match("// todos"));
    }

    /// The items with `[` `]` around each highlighted part.
    fn marked(source: &str) -> String {
        let comments: Vec<_> = crate::index::text_search::regions("a.kt", source).into_iter().filter(|(_, r)| *r == crate::index::text_search::Region::Comment).map(|(c, _)| c).collect();
        let mut out = source.to_string();
        let mut ranges: Vec<_> = items(source, &comments).into_iter().flat_map(|i| std::iter::once(i.range).chain(i.more)).collect();
        ranges.sort_by_key(|r| r.start);
        for r in ranges.into_iter().rev() {
            out.insert(r.end, ']');
            out.insert(r.start, '[');
        }
        out
    }

    // The cases of IntelliJ's `TodoItemsTestCase`.
    #[test]
    fn items_go_on_over_indented_comment_lines() {
        for expected in [
            "// [TODO first line]\n//      [second line]",
            "// [TODO first line]\n// second line",
            "// [TODO first line]\n//  [TODO second line]",
            "/*\n * [TODO first line]\n *  [second line]\n */",
            "    val a = 1 // [todo first]\n    //             [second]\n    val b = 2",
            "/* [FIXME: one] */ call()\n/* 中 [TODO two] */",
            "// [TODO first]\n\n//    not this",
            "val s = \"// TODO no\" // todos",
        ] {
            let source: String = expected.chars().filter(|c| !matches!(c, '[' | ']')).collect();
            assert_eq!(marked(&source), expected);
        }
    }
}
