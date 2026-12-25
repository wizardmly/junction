//! IntelliJ's "Highlight usages of element at caret" (Settings › Editor ›
//! General › Highlight on Caret Movement, on by default): a moment after
//! the caret stops on an identifier, its occurrences in the file get a
//! background, writes (declarations, assignments) in another color than
//! reads. Typing clears them; of comments and strings only what a doc
//! comment refers to something by counts.
//!
//! Also Highlight Usages in File (Ctrl+Shift+F7, ⇧⌘F7 on macOS): the same
//! occurrences in IntelliJ's search-result colors, kept while the caret
//! moves and the text is edited (they move with it); F3 / Shift+F3 go
//! from one to the next, Esc (or Ctrl+Shift+F7 on one of them again)
//! removes them.

use std::ops::Range;

use gpui_kit::component::input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle};
use gpui_kit::{Context, Hsla, Task, Window};

use super::FileEditor;
use crate::index::lang::Lang;
use crate::index::nav;
use crate::index::service::CodeIndex;
use crate::index::store::ProjectIndex;

const DELAY: std::time::Duration = std::time::Duration::from_millis(250);
/// Bigger files aren't scanned on every caret move.
const MAX_TEXT: usize = 2 << 20;
/// More occurrences of a member than this are shown by name, without
/// resolving each (about 0.1ms each: 143 in Signal's 7600-line
/// MessageTable.kt take 15ms).
const MAX_RESOLVED: usize = 1000;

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
    /// Highlight Usages in File's: kept until Esc, through edits.
    pinned: bool,
    /// The highlighted usages' lines, each with whether it's a write, for
    /// the error stripe.
    pub(super) lines: Vec<(u32, bool)>,
}

/// The occurrences of the identifier at `caret`, each with whether it's a
/// write; empty when the caret isn't on an identifier in code.
pub fn usages_at(text: &str, lang: Lang, caret: usize) -> Vec<(Range<usize>, bool)> {
    let Some((word, at)) = crate::index::nav::name_at(lang, text, caret) else { return Vec::new() };
    if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit() || c == '$') || KEYWORDS.contains(&word.as_str()) {
        return Vec::new();
    }
    let mut found = crate::index::nav::occurrence_ranges(text, lang, &word);
    for (range, code) in found.iter_mut().filter(|(_, code)| !code) {
        *code = crate::index::doc_references::is_at(lang, text, range.start);
    }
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

/// Of the textual occurrences `found`, those that are the symbol at the
/// caret, in Java and Kotlin: a parameter's or local's uses in its scope,
/// else what [`SameSymbol`] counts as its (not another class's member or a
/// local of the same name). The textual ones when that can't be told.
fn same_symbol(index: &ProjectIndex, path: &str, lang: Lang, text: &str, caret: usize, found: Vec<(Range<usize>, bool)>) -> Vec<(Range<usize>, bool)> {
    if !matches!(lang, Lang::Java | Lang::Kotlin) || found.len() < 2 {
        return found;
    }
    let Some((word, at)) = nav::name_at(lang, text, caret) else { return found };
    // `f(key = …)`: the callee's parameter, named only here.
    if matches!(crate::index::special::classify(lang, text, caret), Some(crate::index::special::Special::NamedArg { .. })) {
        return found.into_iter().filter(|(r, _)| *r == at).collect();
    }
    // One parse, however many there are: a name common as a parameter
    // (`threadId` 410 times in Signal's MessageTable.kt) is mostly locals.
    if let Some(local) = crate::index::locals::resolve(lang, text, caret).filter(|l| !l.member) {
        let ours: std::collections::HashSet<usize> = std::iter::once(local.decl).chain(local.uses_and_docs(lang, text)).collect();
        return found.into_iter().filter(|(r, _)| ours.contains(&r.start)).collect();
    }
    if found.len() > MAX_RESOLVED {
        return found;
    }
    let (line, col) = nav::position(text, at.start);
    let declared_here = index.file(path).is_some_and(|e| e.symbols.iter().any(|s| s.name == word && s.line == line && s.col == col));
    let declaration = if declared_here {
        (path.to_owned(), line)
    } else {
        match nav::definitions(index, path, lang, text, at.start).into_iter().next() {
            Some(t) => (t.path, t.line),
            None if crate::index::doc_references::is_at(lang, text, at.start) => return Vec::new(),
            None => return found,
        }
    };
    // A private member: used only in its class (IntelliJ's use scope).
    let mut found = found;
    if declaration.0 == path {
        let lines: Vec<&str> = text.lines().collect();
        let private = lines.get(declaration.1 as usize).is_some_and(|l| nav::declared_private(l, &word));
        if let Some((from, to)) = index.file(path).filter(|_| private).and_then(|e| nav::private_lines(lang, &e.symbols, &lines, declaration.1, &word)) {
            found.retain(|(r, _)| (from..=to).contains(&nav::position(text, r.start).0));
        }
    }
    let Some(mut same) = nav::SameSymbol::new(index, &declaration.0, declaration.1, &word) else { return found };
    found.into_iter().filter(|(r, _)| same.other_at(path, text, r.start).is_none()).collect()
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
        if usages.pinned {
            if edited {
                self.follow_pinned_edit(key.0, cx);
            }
            return;
        }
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

    /// Highlight Usages in File's highlighting outlives an edit, as
    /// IntelliJ's (`addRangeHighlight` with `hideByTextChange` off): the
    /// ranges as the editor moved them, a usage typed away dropped.
    fn follow_pinned_edit(&mut self, len: usize, cx: &mut Context<Self>) {
        let ranges: Vec<Range<usize>> = match &self.caret_usages.shown {
            Some(shown) => shown.get_ranges(cx).into_iter().filter(|r| !r.is_empty()).collect(),
            None => Vec::new(),
        };
        if ranges.is_empty() {
            self.caret_usages.pinned = false;
            self.clear_caret_usages(cx);
            return;
        }
        let text = self.state.read(cx).value().to_string();
        let lang = CodeIndex::lang_of(&self.path, &text);
        let (mut line, mut at) = (0u32, 0usize);
        self.caret_usages.lines = ranges
            .iter()
            .map(|r| {
                line += text[at..r.start].matches('\n').count() as u32;
                at = r.start;
                (line, lang.is_some_and(|lang| is_write(&text, lang, r)))
            })
            .collect();
        self.caret_usages.ranges = ranges;
        self.caret_usages.text_len = len;
    }

    fn clear_caret_usages(&mut self, cx: &mut Context<Self>) {
        self.caret_usages.ranges.clear();
        self.caret_usages.lines.clear();
        if let Some(shown) = &self.caret_usages.shown {
            shown.clear(cx);
        }
    }

    fn show_caret_usages(&mut self, cx: &mut Context<Self>) {
        if self.caret_usages.pinned || !crate::settings::Settings::get(cx).diff.highlight_usages_at_caret {
            return;
        }
        let Some(find) = self.find_usages_at_caret(cx) else { return };
        self.caret_usages.task = Some(cx.spawn(async move |this, cx| {
            let (len, found) = find.await;
            this.update(cx, |this, cx| {
                if !this.caret_usages.pinned {
                    this.paint_usages(len, found, false, cx);
                }
            })
            .ok();
        }));
    }

    /// The usages at the caret, found off the UI thread: the text's length
    /// they were found in, and each with whether it's a write.
    pub(super) fn find_usages_at_caret(&self, cx: &mut Context<Self>) -> Option<Task<(usize, Vec<(Range<usize>, bool)>)>> {
        let (text, caret) = {
            let state = self.state.read(cx);
            (state.value().to_string(), state.cursor())
        };
        let lang = CodeIndex::lang_of(&self.path, &text)?;
        if text.len() > MAX_TEXT {
            return None;
        }
        let index = self.code_index.as_ref().map(|i| i.read(cx).index.clone());
        let path = self.path.clone();
        Some(cx.background_executor().spawn(async move {
            let found = usages_at(&text, lang, caret);
            let found = match index.as_ref().and_then(|i| i.read().ok()) {
                Some(index) => same_symbol(&index, &path, lang, &text, caret, found),
                None => found,
            };
            (text.len(), found)
        }))
    }

    /// Paints `found` (in a text of length `len`); how many.
    fn paint_usages(&mut self, len: usize, found: Vec<(Range<usize>, bool)>, search: bool, cx: &mut Context<Self>) -> usize {
        // Typed meanwhile: stale.
        let lines = {
            let text = self.state.read(cx).value();
            if text.len() != len {
                return 0;
            }
            // One pass over the text: the ranges are in order.
            let (mut line, mut at) = (0u32, 0usize);
            found
                .iter()
                .map(|(r, w)| {
                    line += text[at..r.start].matches('\n').count() as u32;
                    at = r.start;
                    (line, *w)
                })
                .collect()
        };
        self.caret_usages.lines = lines;
        let count = found.len();
        let (read, write) = colors(search, cx);
        let decorations: Vec<RangeDecoration> = found
            .iter()
            .map(|(r, w)| RangeDecoration::new(r.clone()).with_style(RangeDecorationStyle::Fill).with_color(if *w { write } else { read }))
            .collect();
        self.caret_usages.ranges = found.into_iter().map(|(r, _)| r).collect();
        self.caret_usages.text_len = len;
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
        self.usages_in_file = None;
        let Some(find) = self.find_usages_at_caret(cx) else { return };
        self.caret_usages.task = Some(cx.spawn_in(window, async move |this, cx| {
            let (len, found) = find.await;
            this.update_in(cx, |this, window, cx| {
                if this.paint_usages(len, found, true, cx) == 0 {
                    this.caret_usages.pinned = false;
                    Self::hint("Highlight Usages in File", "No usages found", window, cx);
                } else {
                    this.caret_usages.pinned = true;
                }
            })
            .ok();
        }));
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

    #[test]
    fn same_name_other_symbols_are_left_out() {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("junction-caret-usages-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("ex")).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let text = "package ex\n\nclass Vm(private val id: String) {\n    private val selected = id\n    fun use(selected: Int) = selected + 1\n    fun read() = selected\n}\n\ndata class State(val selected: String)\n";
        std::fs::write(dir.join("ex/Vm.kt"), text).unwrap();
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        let lines = |caret: usize| -> Vec<u32> {
            let found = same_symbol(&index, "ex/Vm.kt", Lang::Kotlin, text, caret, usages_at(text, Lang::Kotlin, caret));
            found.iter().map(|(r, _)| nav::position(text, r.start).0).collect()
        };
        let member = text.find("= selected\n").unwrap() + 3;
        assert_eq!(lines(member), [3, 5]);
        let parameter = text.find("selected: Int").unwrap();
        assert_eq!(lines(parameter), [4, 4]);
        // A private member isn't highlighted outside its class, where an
        // unresolved receiver's `.selected` can't be it.
        let text = "package ex\n\nclass Vm {\n    private val selected = 1\n    fun read() = selected\n}\n\nfun other(x: Unknown) = x.selected\n";
        std::fs::write(dir.join("ex/Vm.kt"), text).unwrap();
        index.update(&|_, _| {});
        let found = same_symbol(&index, "ex/Vm.kt", Lang::Kotlin, text, text.find("selected =").unwrap(), usages_at(text, Lang::Kotlin, text.find("selected =").unwrap()));
        assert_eq!(found.iter().map(|(r, _)| nav::position(text, r.start).0).collect::<Vec<_>>(), [3, 4]);
        // What a doc comment refers to is highlighted with it.
        let text = "package ex\n\n/** [selected] of [Vm]: selected, [gone].\n * @param size [selected] */\nclass Vm(size: Int) {\n    val selected = size\n}\n";
        std::fs::write(dir.join("ex/Vm.kt"), text).unwrap();
        index.update(&|_, _| {});
        let lines = |word: &str| -> Vec<u32> {
            let caret = text.find(word).unwrap();
            same_symbol(&index, "ex/Vm.kt", Lang::Kotlin, text, caret, usages_at(text, Lang::Kotlin, caret)).iter().map(|(r, _)| nav::position(text, r.start).0).collect()
        };
        assert_eq!(lines("selected ="), [2, 3, 5]);
        assert_eq!(lines("selected]"), [2, 3, 5]);
        assert_eq!(lines("size [sel"), [3, 4, 5]);
        assert_eq!(lines("Vm]"), [2, 4]);
        assert_eq!(lines("selected, "), [0u32; 0]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
