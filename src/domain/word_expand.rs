//! Cyclic Expand Word (IntelliJ's `HippieWordCompletionHandler`): the
//! half-typed word before the caret is replaced, press by press, with the
//! file's words that start with it.

use crate::domain::completion::match_score;

/// IntelliJ's `isWordPart`, without the `-` and `*` its lexer tokens keep
/// apart in code.
fn is_word_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The words of `text` as byte ranges (IntelliJ's `processWords`: runs of
/// word characters with a letter or digit).
fn words(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        loop {
            let (start, _) = *chars.peek()?;
            if !is_word_part(chars.peek()?.1) {
                chars.next();
                continue;
            }
            let mut end = start;
            while let Some(&(i, c)) = chars.peek().filter(|(_, c)| is_word_part(*c)) {
                end = i + c.len_utf8();
                chars.next();
            }
            if text[start..end].chars().any(|c| c.is_alphanumeric()) {
                return Some((start, end));
            }
        }
    })
}

/// Where the word being expanded starts, and its part before `offset`
/// (IntelliJ's `computeData`); empty when the caret is not after a word.
pub fn prefix_at(text: &str, offset: usize) -> (usize, &str) {
    let start = text[..offset].char_indices().rev().take_while(|(_, c)| is_word_part(*c)).last().map_or(offset, |(i, _)| i);
    (start, &text[start..offset])
}

/// The words that can replace `prefix` (IntelliJ's `computeVariants`), as
/// (word, offset): those before the caret, each at its occurrence nearest
/// the caret, in file order, then those after it, each at its first. A
/// word holding a caret (the one being expanded) is left out, and so are
/// words no longer than the prefix or not starting with it (camel humps
/// count, as in completion).
pub fn variants(text: &str, carets: &[usize], primary: usize, prefix: &str) -> Vec<(String, usize)> {
    let mut before: Vec<(String, usize)> = Vec::new();
    let mut after: Vec<(String, usize)> = Vec::new();
    let prefix_len = prefix.chars().count();
    for (start, end) in words(text) {
        if carets.iter().any(|&c| start <= c && c <= end) {
            continue;
        }
        let word = &text[start..end];
        if word.chars().count() <= prefix_len || match_score(prefix, word).is_none() {
            continue;
        }
        let list = if end > primary { &mut after } else { &mut before };
        list.push((word.to_owned(), start));
    }
    let mut seen = std::collections::HashSet::new();
    let mut nearest: Vec<(String, usize)> = before.into_iter().rev().filter(|(w, _)| seen.insert(w.clone())).collect();
    nearest.reverse();
    seen.clear();
    nearest.extend(after.into_iter().filter(|(w, _)| seen.insert(w.clone())));
    nearest
}

/// The next word to put in (IntelliJ's `computeNextVariant`, without the
/// other open files), as an index into `variants`; `None` puts the prefix
/// back. `last` is the word put in by the previous press and whether it
/// came from after the word being expanded, which starts at `start`.
/// Forward (Alt+/) begins with the nearest word before and goes up the
/// file; backward (Alt+Shift+/) begins with the nearest after and goes down.
pub fn next(variants: &[(String, usize)], last: Option<(&str, bool)>, start: usize, forward: bool) -> Option<usize> {
    if variants.is_empty() {
        return None;
    }
    let Some((word, was_after)) = last else {
        return Some(if forward {
            variants.iter().rposition(|(_, at)| *at < start).unwrap_or(0)
        } else {
            variants.iter().position(|(_, at)| *at > start).unwrap_or(0)
        });
    };
    let found = variants.iter().position(|(w, at)| w == word && (*at > start) == was_after);
    match (found, forward) {
        (Some(0), true) => None,
        (Some(ix), true) => Some(ix - 1),
        (None, true) => Some(variants.len() - 1),
        (Some(ix), false) => (ix + 1 < variants.len()).then_some(ix + 1),
        (None, false) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[(String, usize)]) -> Vec<&str> {
        v.iter().map(|(w, _)| w.as_str()).collect()
    }

    #[test]
    fn finds_the_prefix_before_the_caret() {
        assert_eq!(prefix_at("val textView = te", 17), (15, "te"));
        assert_eq!(prefix_at("foo(bar", 4), (4, ""));
        assert_eq!(prefix_at("héllo", 3), (0, "hé"));
    }

    #[test]
    fn lists_words_before_nearest_first_then_after() {
        let text = "textA textB textA te textC textB";
        let caret = 20;
        let v = variants(text, &[caret], caret, "te");
        // Before: textB, then textA at its nearer place; after: textC, textB.
        assert_eq!(names(&v), ["textB", "textA", "textC", "textB"]);
        assert_eq!(v[1].1, 12);
        // Camel humps and the caret's own word.
        let v = variants("getTextView gtv gTV", &[19], 19, "gTV");
        assert_eq!(names(&v), ["getTextView"]);
    }

    #[test]
    fn cycles_as_intellij() {
        let text = "alpha1 alpha2 al alpha3 alpha4";
        let start = 14;
        let v = variants(text, &[16], 16, "al");
        assert_eq!(names(&v), ["alpha1", "alpha2", "alpha3", "alpha4"]);
        // Forward: nearest before, then up the file, then the prefix again.
        assert_eq!(next(&v, None, start, true), Some(1));
        assert_eq!(next(&v, Some(("alpha2", false)), start, true), Some(0));
        assert_eq!(next(&v, Some(("alpha1", false)), start, true), None);
        // Backward: nearest after, then down the file.
        assert_eq!(next(&v, None, start, false), Some(2));
        assert_eq!(next(&v, Some(("alpha3", true)), start, false), Some(3));
        assert_eq!(next(&v, Some(("alpha4", true)), start, false), None);
        assert_eq!(next(&[], None, start, true), None);
    }
}
