//! Find Usages in File (IntelliJ's `FindUsagesInFile`, Ctrl+F7): which of a
//! symbol's usages in the file F3 / Shift+F3 go to next
//! (`FindUsagesManager.findSiblingUsage`).

use std::ops::Range;

/// Where the search goes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Ctrl+F7, or F3 after "press F3 to search from the top": the first.
    Start,
    /// Shift+F3 after "…from the bottom": the last.
    End,
    /// F3: the first starting after the caret.
    AfterCaret(usize),
    /// Shift+F3: the last starting before the caret.
    BeforeCaret(usize),
}

/// The usage to go to among `usages` (in order), or `None` past the last
/// (first) one.
pub fn sibling(usages: &[Range<usize>], from: From) -> Option<Range<usize>> {
    match from {
        From::Start => usages.first(),
        From::End => usages.last(),
        From::AfterCaret(caret) => usages.iter().find(|r| r.start > caret),
        From::BeforeCaret(caret) => usages.iter().rev().find(|r| r.start < caret),
    }
    .cloned()
}

/// The usages without the declaration starting at `declaration`.
pub fn without_declaration(usages: Vec<Range<usize>>, declaration: Option<usize>) -> Vec<Range<usize>> {
    usages.into_iter().filter(|r| Some(r.start) != declaration).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_to_the_usage_after_or_before_the_caret() {
        let usages = [3..5, 10..12, 20..22];
        assert_eq!(sibling(&usages, From::Start), Some(3..5));
        assert_eq!(sibling(&usages, From::End), Some(20..22));
        // On a usage (its selection's end), F3 goes past it.
        assert_eq!(sibling(&usages, From::AfterCaret(5)), Some(10..12));
        assert_eq!(sibling(&usages, From::AfterCaret(3)), Some(10..12));
        assert_eq!(sibling(&usages, From::AfterCaret(20)), None);
        assert_eq!(sibling(&usages, From::BeforeCaret(10)), Some(3..5));
        assert_eq!(sibling(&usages, From::BeforeCaret(3)), None);
        assert_eq!(sibling(&[], From::Start), None);
    }

    #[test]
    fn leaves_out_the_declaration() {
        assert_eq!(without_declaration(vec![3..5, 10..12], Some(3)), vec![10..12]);
        assert_eq!(without_declaration(vec![3..5, 10..12], None), vec![3..5, 10..12]);
    }
}
