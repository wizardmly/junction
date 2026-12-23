//! View › Context Info (Alt+Q, ⌃⇧Q on macOS), as IntelliJ's
//! `ShowContainerInfoHandler`: the declarations around the caret, each
//! with the lines of its header (`DeclarationRangeUtil`'s range: from the
//! annotations to the body's `{`), innermost first.

use super::lang::Lang;
use super::symbols;

/// A declaration's header, as 0-based lines, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub start: u32,
    pub end: u32,
}

/// The longest header shown.
const MAX_HEADER_LINES: u32 = 12;

/// The classes and functions whose bodies hold `caret_line`, innermost
/// first.
pub fn chain(lang: Lang, text: &str, caret_line: u32) -> Vec<Header> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<(Header, u32)> = symbols::extract(lang, text)
        .into_iter()
        .filter(|s| s.kind.is_type() || s.kind.is_callable())
        .filter_map(|s| {
            let header = header(&lines, s.line, s.col, s.end_line);
            (header.start <= caret_line && caret_line <= s.end_line).then_some((header, s.end_line))
        })
        .collect();
    out.sort_by(|a, b| b.0.start.cmp(&a.0.start).then(a.1.cmp(&b.1)));
    out.dedup_by_key(|(h, _)| h.start);
    out.into_iter().map(|(h, _)| h).collect()
}

/// The header to show: the innermost declaration whose first line is
/// scrolled out of view, or after `shown` (Context Info pressed again
/// while its hint is up) the next one out.
pub fn pick(chain: &[Header], shown: Option<u32>, visible: impl Fn(u32) -> bool) -> Option<Header> {
    let skip = match shown {
        Some(start) => chain.iter().position(|h| h.start == start)? + 1,
        None => 0,
    };
    chain[skip..].iter().find(|h| !visible(h.start)).copied()
}

/// The lines from the annotations above the name to the body's `{` (or
/// an expression body's `=`, or the name's line when there is neither).
fn header(lines: &[&str], line: u32, col: u32, end_line: u32) -> Header {
    let mut start = line;
    while start > 0 && lines.get(start as usize - 1).is_some_and(|l| super::quick_doc::is_annotation(l)) {
        start -= 1;
    }
    let mut depth = 0i32;
    let last = end_line.min(line + MAX_HEADER_LINES - 1);
    for row in line..=last {
        let Some(text) = lines.get(row as usize) else { break };
        let from = if row == line { utf16_to_byte(text, col) } else { 0 };
        let mut quote: Option<char> = None;
        let mut prev = '\0';
        for c in text[from..].chars() {
            match quote {
                Some(q) => {
                    if c == q && prev != '\\' {
                        quote = None;
                    }
                }
                None => match c {
                    '"' | '\'' => quote = Some(c),
                    '/' if prev == '/' => break,
                    '(' | '[' | '<' => depth += 1,
                    ')' | ']' | '>' if depth > 0 => depth -= 1,
                    '{' | '=' | ';' if depth == 0 => return Header { start, end: row },
                    _ => {}
                },
            }
            prev = if prev == '\\' && c == '\\' { '\0' } else { c };
        }
    }
    Header { start, end: line }
}

fn utf16_to_byte(text: &str, col: u32) -> usize {
    let mut units = 0;
    for (ix, c) in text.char_indices() {
        if units >= col as usize {
            return ix;
        }
        units += c.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_chain_runs_from_the_method_out_to_its_class() {
        let text = "@Deprecated\npublic class A\n        extends B {\n    int f;\n\n    void run(int a,\n             int b) {\n        go();\n    }\n}\n";
        assert_eq!(chain(Lang::Java, text, 7), vec![Header { start: 5, end: 6 }, Header { start: 0, end: 2 }]);
        assert_eq!(chain(Lang::Java, text, 3), vec![Header { start: 0, end: 2 }]);
    }

    #[test]
    fn kotlin_headers_stop_at_the_body() {
        let text = "class Repo(\n    val dao: Dao,\n) : Base() {\n    @Composable\n    fun load(): List<Int> {\n        return dao.all()\n    }\n}\n";
        assert_eq!(chain(Lang::Kotlin, text, 5), vec![Header { start: 3, end: 4 }, Header { start: 0, end: 2 }]);
    }

    #[test]
    fn picks_the_innermost_declaration_out_of_view_then_the_next_one_out() {
        let chain = [Header { start: 40, end: 40 }, Header { start: 20, end: 20 }, Header { start: 0, end: 1 }];
        let visible = |line: u32| line >= 30;
        assert_eq!(pick(&chain, None, visible), Some(chain[1]));
        assert_eq!(pick(&chain, Some(20), visible), Some(chain[2]));
        assert_eq!(pick(&chain, Some(0), visible), None);
        assert_eq!(pick(&chain, None, |_| true), None);
        assert_eq!(pick(&chain, None, |_| false), Some(chain[0]));
    }
}
