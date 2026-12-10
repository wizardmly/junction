//! Edit › Fill Paragraph in a plain text file, as IntelliJ's
//! `ParagraphFillHandler` and `LineWrappingUtil.doWrapLongLinesIfNecessary`:
//! the lines around the caret up to a blank line each way are glued into
//! one, words joined by a space, then broken at the last space before the
//! right margin. Wrapped lines keep the paragraph's indentation, as Enter
//! does in plain text.

use super::line_edit::{Edited, line_end, line_start};

const TAB: usize = 4;

/// How many columns `text` takes, tabs to the next stop.
fn width(text: &str) -> usize {
    text.chars().fold(0, |col, c| if c == '\t' { (col / TAB + 1) * TAB } else { col + 1 })
}

fn blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// The paragraph at `caret` refilled to `margin` columns, with the caret at
/// its start, or `None` on a blank line or when nothing changes.
pub fn fill_paragraph(text: &str, caret: usize, margin: usize) -> Option<Edited> {
    let lines: Vec<&str> = text.split('\n').collect();
    let row = text[..caret].matches('\n').count();
    if blank(lines[row]) {
        return None;
    }
    let first = (0..row).rev().find(|&r| blank(lines[r])).map_or(0, |r| r + 1);
    let last = (row + 1..lines.len()).find(|&r| blank(lines[r])).map_or(lines.len() - 1, |r| r - 1);
    let first_start = line_start(text, offset_of(&lines, first));
    let indent: String = lines[first].chars().take_while(|c| c.is_whitespace()).collect();
    let start = first_start + indent.len();
    let end = line_end(text, offset_of(&lines, last));

    let words = lines[first..=last].iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    let mut filled = Vec::new();
    let mut line = format!("{indent}{words}");
    while width(&line) > margin {
        // The last space whose left part fits, with something but blanks
        // before it.
        let fits = line
            .char_indices()
            .filter(|&(i, c)| c == ' ' && i > 0 && width(&line[..i]) <= margin && !blank(&line[..i]))
            .map(|(i, _)| i)
            .last();
        let Some(at) = fits else { break };
        let left = line[..at].trim_end();
        // No point when the indentation is as long as what stays.
        if indent.len() >= left.len() {
            break;
        }
        filled.push(left.to_owned());
        line = format!("{indent}{}", line[at..].trim_start());
    }
    filled.push(line);
    let new = filled.join("\n");
    if text[first_start..end] == new {
        return None;
    }
    let mut out = String::with_capacity(text.len() + new.len());
    out.push_str(&text[..first_start]);
    out.push_str(&new);
    out.push_str(&text[end..]);
    Some(Edited { text: out, selection: start..start })
}

/// The offset where line `row` starts.
fn offset_of(lines: &[&str], row: usize) -> usize {
    lines[..row].iter().map(|l| l.len() + 1).sum()
}

#[cfg(test)]
mod tests {
    use super::fill_paragraph;

    fn fill(text: &str, caret: usize, margin: usize) -> Option<String> {
        fill_paragraph(text, caret, margin).map(|e| e.text)
    }

    #[test]
    fn glues_the_paragraph_and_wraps_it_at_the_margin() {
        let text = "Title\n\none two\nthree four five six\nseven\n\nlast\n";
        let caret = text.find("four").unwrap();
        assert_eq!(fill(text, caret, 14).as_deref(), Some("Title\n\none two three\nfour five six\nseven\n\nlast\n"));
        let edited = fill_paragraph(text, caret, 14).unwrap();
        assert_eq!(edited.selection, 7..7);
        // A wide margin: one line.
        assert_eq!(fill(text, caret, 120).as_deref(), Some("Title\n\none two three four five six seven\n\nlast\n"));
    }

    #[test]
    fn keeps_the_indentation_and_long_words() {
        let text = "  alpha beta\n  gamma delta\n";
        assert_eq!(fill(text, 3, 30).as_deref(), Some("  alpha beta gamma delta\n"));
        assert_eq!(fill(text, 3, 18).as_deref(), Some("  alpha beta gamma\n  delta\n"));
        // No space before the margin: the line stays long, as IntelliJ's
        // wrap strategy finds no place at or before it.
        assert_eq!(fill("abcdefghij klm\n", 0, 5), None);
        assert_eq!(fill("ab cdefghij klm\n", 0, 5).as_deref(), Some("ab\ncdefghij klm\n"));
        assert_eq!(fill("abcdefghij\n", 0, 5), None);
    }

    #[test]
    fn does_nothing_on_a_blank_line_or_a_filled_paragraph() {
        assert_eq!(fill("a\n\nb\n", 2, 80), None);
        assert_eq!(fill("a b\n", 0, 80), None);
    }
}
