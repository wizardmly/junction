//! The clipboard history behind Paste from History…, as IntelliJ's
//! `CopyPasteManagerWithHistory` keeps it: the newest copy first, a copy of
//! text already in the history moved to the top rather than repeated, at
//! most [`MAX_ITEMS`] entries and about [`MAX_BYTES`] of text.

/// IntelliJ's `clipboard.history.max.items`.
pub const MAX_ITEMS: usize = 100;
/// IntelliJ's `clipboard.history.max.memory` (the newest entry stays even
/// when it alone is larger).
pub const MAX_BYTES: usize = 10_000_000;

/// IntelliJ's `ContentChooser.RETURN_SYMBOL`, shown for line breaks.
pub const RETURN_SYMBOL: char = '⏎';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardHistory {
    items: Vec<String>,
}

impl ClipboardHistory {
    /// Newest first.
    pub fn items(&self) -> &[String] {
        &self.items
    }

    /// A copy: `text` goes on top, leaving its older place. Empty text is
    /// not kept.
    pub fn record(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.items.first().is_some_and(|top| top == text) {
            return;
        }
        if let Some(ix) = self.items.iter().position(|item| item == text) {
            let item = self.items.remove(ix);
            self.items.insert(0, item);
            return;
        }
        self.items.insert(0, text.to_owned());
        self.trim();
    }

    /// The system clipboard when the history is shown (IntelliJ's
    /// `getAllContents`): text copied elsewhere since the last copy here
    /// goes on top.
    pub fn sync(&mut self, clipboard: Option<&str>) {
        if let Some(text) = clipboard.filter(|t| !t.is_empty() && self.items.first().map(String::as_str) != Some(*t)) {
            self.record(text);
        }
    }

    pub fn remove(&mut self, ix: usize) {
        if ix < self.items.len() {
            self.items.remove(ix);
        }
    }

    fn trim(&mut self) {
        self.items.truncate(MAX_ITEMS);
        let mut total = 0;
        let keep = self
            .items
            .iter()
            .position(|item| {
                total += item.len();
                total > MAX_BYTES
            })
            .map_or(self.items.len(), |ix| ix.max(1));
        self.items.truncate(keep);
    }
}

/// A history row's text (IntelliJ's `ContentChooser.Item.getShortText`):
/// the first `max_chars` characters with "..." when there are more, each
/// line break shown as [`RETURN_SYMBOL`].
pub fn short_text(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut taken = 0;
    while let Some(c) = chars.next() {
        if taken == max_chars {
            out.push_str("...");
            break;
        }
        taken += 1;
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(RETURN_SYMBOL);
            }
            '\n' => out.push(RETURN_SYMBOL),
            c => out.push(c),
        }
    }
    out
}

/// The rows matching what was typed (case-insensitive, anywhere in the
/// row's text), as indices into `items`.
pub fn filter(items: &[String], query: &str, max_chars: usize) -> Vec<usize> {
    let query = query.to_lowercase();
    (0..items.len()).filter(|&ix| query.is_empty() || short_text(&items[ix], max_chars).to_lowercase().contains(&query)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_copy_on_top_without_repeats() {
        let mut history = ClipboardHistory::default();
        for text in ["a", "b", "c", "", "a"] {
            history.record(text);
        }
        assert_eq!(history.items(), ["a", "c", "b"]);
        history.sync(Some("a"));
        history.sync(None);
        assert_eq!(history.items(), ["a", "c", "b"]);
        history.sync(Some("from elsewhere"));
        assert_eq!(history.items(), ["from elsewhere", "a", "c", "b"]);
        history.remove(1);
        history.remove(9);
        assert_eq!(history.items(), ["from elsewhere", "c", "b"]);
    }

    #[test]
    fn drops_the_oldest_past_the_limits() {
        let mut history = ClipboardHistory::default();
        for i in 0..MAX_ITEMS + 5 {
            history.record(&i.to_string());
        }
        assert_eq!(history.items().len(), MAX_ITEMS);
        assert_eq!(history.items()[0], (MAX_ITEMS + 4).to_string());
        history.record(&"x".repeat(MAX_BYTES - 10));
        assert_eq!(history.items().len(), 4, "the big one and what fits after it");
        history.record(&"y".repeat(MAX_BYTES + 1));
        assert_eq!(history.items().len(), 1, "the newest stays even when too big");
    }

    #[test]
    fn shows_rows_on_one_line() {
        assert_eq!(short_text("fun f() {\n    g()\r\n}\r", 80), "fun f() {⏎    g()⏎}⏎");
        assert_eq!(short_text("abcdef", 4), "abcd...");
        assert_eq!(short_text("abcd", 4), "abcd");
        let items = vec!["Hello\nWorld".to_owned(), "other".to_owned()];
        assert_eq!(filter(&items, "o⏎w", 80), [0]);
        assert_eq!(filter(&items, "", 80), [0, 1]);
        assert_eq!(filter(&items, "OTH", 80), [1]);
    }
}
