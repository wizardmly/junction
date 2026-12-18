//! Find Word at Caret (IntelliJ's `FindUtil.findWordAtCaret`): the
//! selection, or the identifier at the caret, searched for case-sensitively
//! from the caret down or up.

use std::ops::Range;

/// IntelliJ's `Character.isJavaIdentifierPart`, near enough.
fn is_identifier_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// What is searched for (IntelliJ's `getWordAtCaret`): the selection, else
/// the identifier characters around the caret.
pub fn word_at_caret(text: &str, selection: Range<usize>, caret: usize) -> Option<Range<usize>> {
    if !selection.is_empty() {
        return Some(selection);
    }
    let start = text[..caret].char_indices().rev().take_while(|(_, c)| is_identifier_part(*c)).last().map_or(caret, |(i, _)| i);
    let end = text[caret..].char_indices().find(|(_, c)| !is_identifier_part(*c)).map_or(text.len(), |(i, _)| caret + i);
    (start < end).then_some(start..end)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    At(Range<usize>),
    /// Not past the caret; `wraps` when it is there from the other end.
    NotFound { wraps: bool },
}

/// The next `word` down from `from` (a match starting there or later), or
/// up from it (a match ending there or before), exactly as typed.
pub fn find(text: &str, word: &str, from: usize, forward: bool) -> Found {
    let hit = if forward {
        text.get(from..).and_then(|rest| rest.find(word)).map(|i| from + i)
    } else {
        text.get(..from).and_then(|head| head.rfind(word))
    };
    match hit {
        Some(start) => Found::At(start..start + word.len()),
        None => Found::NotFound { wraps: text.contains(word) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_identifier_or_the_selection() {
        let text = "val my_name$1 = name";
        assert_eq!(word_at_caret(text, 6..6, 6), Some(4..13));
        assert_eq!(word_at_caret(text, 13..13, 13), Some(4..13));
        assert_eq!(word_at_caret(text, 14..14, 14), None);
        assert_eq!(word_at_caret(text, 0..3, 3), Some(0..3));
    }

    #[test]
    fn finds_down_and_up_from_the_caret() {
        let text = "foo Foo foo xfoo";
        // From inside the first `foo`: the next starts after the caret.
        assert_eq!(find(text, "foo", 1, true), Found::At(8..11));
        assert_eq!(find(text, "foo", 11, true), Found::At(13..16));
        assert_eq!(find(text, "foo", 16, true), Found::NotFound { wraps: true });
        assert_eq!(find(text, "foo", 8, false), Found::At(0..3));
        assert_eq!(find(text, "foo", 2, false), Found::NotFound { wraps: true });
        assert_eq!(find(text, "bar", 0, true), Found::NotFound { wraps: false });
    }
}
