//! IntelliJ's "Highlight usages of element at caret" (Settings › Editor ›
//! General › Highlight on Caret Movement, on by default): a moment after
//! the caret stops on an identifier, its occurrences in the file get a
//! background, writes (declarations, assignments) in another color than
//! reads. Typing clears them; comments and strings don't count.
//!
//! Also Highlight Usages in File (Ctrl+Shift+F7, ⇧⌘F7 on macOS): the same
//! occurrences in IntelliJ's search-result colors, kept while the caret
//! moves; F3 / Shift+F3 go from one to the next, Esc (or Ctrl+Shift+F7 on
//! one of them again) removes them, as does typing.

use std::ops::Range;

use gpui_kit::component::input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle};
use gpui_kit::{Context, Hsla, Task, Window};

use super::FileEditor;
use crate::index::lang::Lang;
use crate::index::service::CodeIndex;

const DELAY: std::time::Duration = std::time::Duration::from_millis(250);
/// Bigger files aren't scanned on every caret move.
const MAX_TEXT: usize = 2 << 20;

/// Words that are never a symbol, in the languages the index knows.
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "continue", "def", "default", "do", "double", "else",
    "enum", "extends", "false", "final", "finally", "float", "fn", "for", "fun", "func", "if", "impl", "implements", "import", "in", "instanceof", "int", "interface",
    "is", "let", "long", "match", "mod", "mut", "new", "nil", "null", "object", "override", "package", "private", "protected", "pub", "public", "return", "self",
    "short", "static", "struct", "super", "switch", "this", "throw", "throws", "trait", "true", "try", "type", "typealias", "use", "val", "var", "void", "when",
    "where", "while", "with", "yield",
];

/// Declaration keywords: the name right after one is written, not read.
const DECLARES: &[&str] = &[
    "val", "var", "let", "const", "fun", "fn", "func", "def", "class", "interface", "object", "struct", "enum", "trait", "typealias", "type", "mod", "static",
];

#[derive(Default)]
pub(crate) struct CaretUsages {
    key: (usize, usize),
    task: Option<Task<()>>,
    shown: Option<RangeDecorationCollection>,
    /// The highlighted ranges, while the text they were found in is unchanged.
    ranges: Vec<Range<usize>>,
    text_len: usize,
    /// Highlight Usages in File's: kept until Esc or an edit.
    pinned: bool,
}

/// The occurrences of the identifier at `caret`, each with whether it's a
/// write; empty when the caret isn't on an identifier in code.
pub fn usages_at(text: &str, lang: Lang, caret: usize) -> Vec<(Range<usize>, bool)> {
    let Some((word, at)) = crate::index::nav::word_at(text, caret) else { return Vec::new() };
    if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit() || c == '$') || KEYWORDS.contains(&word.as_str()) {
        return Vec::new();
    }
    let found = crate::index::nav::occurrence_ranges(text, lang, &word);
    // Not on a word in a comment or string.
    if !found.iter().any(|(r, code)| *code && *r == at) {
        return Vec::new();
    }
    found.into_iter().filter(|(_, code)| *code).map(|(r, _)| { let write = is_write(text, lang, &r); (r, write) }).collect()
}

/// A declaration or the target of an assignment.
fn is_write(text: &str, lang: Lang, range: &Range<usize>) -> bool {
    let after = text[range.end..].trim_start_matches([' ', '\t']);
    // `name: Type`, a parameter or property where types follow the name.
    let typed = matches!(lang, Lang::Kotlin | Lang::Swift | Lang::Rust | Lang::TypeScript | Lang::Tsx | Lang::Python);
    let assigned = match after.as_bytes() {
        [b':', b':', ..] => false,
        [b':', ..] => typed,
        [b'=', b'=' | b'>', ..] => false,
        [b'=', ..] => true,
        [b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^', b'=', ..] => true,
        [b'+', b'+', ..] | [b'-', b'-', ..] => true,
        _ => false,
    };
    if assigned {
        return true;
    }
    let before = text[..range.start].trim_end_matches([' ', '\t']);
    if before.ends_with("++") || before.ends_with("--") {
        return true;
    }
    let previous = before.rsplit(|c: char| !crate::index::nav::is_word_char(c)).next().unwrap_or("");
    DECLARES.contains(&previous)
}

impl FileEditor {
    /// Called on every change of the editor state: reschedules the
    /// highlight when the caret or the text moved.
    pub(super) fn follow_caret_usages(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let key = (state.value().len(), state.cursor());
        let usages = &mut self.caret_usages;
        if usages.key == key {
            return;
        }
        usages.key = key;
        let edited = usages.text_len != key.0;
        if usages.pinned && !edited {
            return;
        }
        usages.pinned = false;
        // Still on one of the highlighted names: nothing changes.
        if !edited && usages.ranges.iter().any(|r| r.start <= key.1 && key.1 <= r.end) {
            return;
        }
        if edited || !usages.ranges.is_empty() {
            self.clear_caret_usages(cx);
        }
        self.caret_usages.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAY).await;
            this.update(cx, |this, cx| this.show_caret_usages(cx)).ok();
        }));
    }

    fn clear_caret_usages(&mut self, cx: &mut Context<Self>) {
        self.caret_usages.ranges.clear();
        if let Some(shown) = &self.caret_usages.shown {
            shown.clear(cx);
        }
    }

    fn show_caret_usages(&mut self, cx: &mut Context<Self>) {
        if self.caret_usages.pinned {
            return;
        }
        self.paint_usages(false, cx);
    }

    /// Finds and paints the usages at the caret; how many.
    fn paint_usages(&mut self, search: bool, cx: &mut Context<Self>) -> usize {
        let (text, caret) = {
            let state = self.state.read(cx);
            (state.value().to_string(), state.cursor())
        };
        let Some(lang) = CodeIndex::lang_of(&self.path, &text) else { return 0 };
        if text.len() > MAX_TEXT {
            return 0;
        }
        let found = usages_at(&text, lang, caret);
        let count = found.len();
        let (read, write) = colors(search, cx);
        let decorations: Vec<RangeDecoration> = found
            .iter()
            .map(|(r, w)| RangeDecoration::new(r.clone()).with_style(RangeDecorationStyle::Fill).with_color(if *w { write } else { read }))
            .collect();
        self.caret_usages.ranges = found.into_iter().map(|(r, _)| r).collect();
        self.caret_usages.text_len = text.len();
        match &self.caret_usages.shown {
            Some(shown) => shown.set(decorations, cx),
            None => self.caret_usages.shown = Some(self.state.update(cx, |e, cx| e.create_range_decorations_collection(decorations, cx))),
        }
        count
    }

    /// Highlight Usages in File (Ctrl+Shift+F7); again on one of them
    /// removes them.
    pub(crate) fn highlight_usages_in_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let caret = self.state.read(cx).cursor();
        if self.caret_usages.pinned && self.caret_usages.ranges.iter().any(|r| r.start <= caret && caret <= r.end) {
            self.clear_pinned_usages(cx);
            return;
        }
        self.caret_usages.task = None;
        if self.paint_usages(true, cx) == 0 {
            self.caret_usages.pinned = false;
            Self::hint("Highlight Usages in File", "No usages found", window, cx);
            return;
        }
        self.caret_usages.pinned = true;
    }

    /// Esc: removes Highlight Usages in File's highlighting; whether there was any.
    pub(super) fn clear_pinned_usages(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.caret_usages.pinned {
            return false;
        }
        self.caret_usages.pinned = false;
        self.clear_caret_usages(cx);
        true
    }

    /// F3 / Shift+F3 while usages are highlighted: the caret to the next /
    /// previous one, round the end; whether it moved.
    pub(super) fn step_pinned_usages(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let usages = &self.caret_usages;
        if !usages.pinned || usages.ranges.is_empty() {
            return false;
        }
        let caret = self.state.read(cx).cursor();
        let next = if forward {
            usages.ranges.iter().find(|r| r.start > caret).or(usages.ranges.first())
        } else {
            usages.ranges.iter().rev().find(|r| r.end < caret).or(usages.ranges.last())
        };
        let Some(next) = next.cloned() else { return false };
        // The usage stays selected, as IntelliJ shows it.
        self.state.update(cx, |s, cx| s.set_selected_range(next.clone(), cx));
        // The caret move must not count as leaving the highlighting.
        self.caret_usages.key = (self.caret_usages.text_len, self.state.read(cx).cursor());
        true
    }
}

/// IntelliJ's IDENTIFIER_UNDER_CARET / WRITE_IDENTIFIER_UNDER_CARET
/// backgrounds in its Dark and Light schemes.
/// With `search`, SEARCH_RESULT / WRITE_SEARCH_RESULT, Highlight Usages
/// in File's.
fn colors(search: bool, cx: &gpui_kit::App) -> (Hsla, Hsla) {
    use crate::theme::ActivePalette as _;
    let rgb = |hex: u32| -> Hsla { gpui_kit::rgb(hex).into() };
    match (search, cx.palette().dark) {
        (false, true) => (rgb(0x373b39), rgb(0x402f33)),
        (false, false) => (rgb(0xedebfc), rgb(0xfce8f4)),
        (true, true) => (rgb(0x2d543f), rgb(0x66313f)),
        (true, false) => (rgb(0xccccff), rgb(0xffcdff)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(text: &str, caret: &str) -> Vec<(String, bool)> {
        let at = text.find(caret).unwrap() + 1;
        usages_at(text, Lang::Kotlin, at).into_iter().map(|(r, w)| (format!("{}@{}", &text[r.clone()], r.start), w)).collect()
    }

    #[test]
    fn reads_and_writes_of_the_name_at_the_caret() {
        let text = "fun f(count: Int) {\n    var count = 0\n    count += 1\n    println(count) // count\n    val s = \"count\"\n    if (count == 2) count++\n    Int::count\n}\n";
        let got = marks(text, "(count)");
        assert_eq!(got.iter().map(|(_, w)| *w).collect::<Vec<_>>(), [true, true, true, false, false, true, false], "{got:?}");
    }

    #[test]
    fn nothing_on_keywords_comments_or_numbers() {
        let text = "val x = 1 // x here\nfun g() = x\n";
        assert!(usages_at(text, Lang::Kotlin, 1).is_empty(), "keyword");
        assert!(usages_at(text, Lang::Kotlin, text.find("x here").unwrap()).is_empty(), "comment");
        assert!(usages_at(text, Lang::Kotlin, text.find('1').unwrap()).is_empty(), "number");
        assert_eq!(usages_at(text, Lang::Kotlin, text.find("x =").unwrap()).len(), 2);
    }
}
