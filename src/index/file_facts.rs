//! What is asked about a file's text for each of its names, kept while the
//! questions are about the same text: coloring a file resolves thousands.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use super::lang::Lang;
use super::nav;
use crate::domain::imports::Header;

/// What is remembered while a [`Keeping`] is there.
struct Kept {
    /// The text's address and length.
    text: (*const u8, usize),
    files: HashMap<String, Option<String>>,
    /// The bracket around the end of a line, by the line's end and the
    /// bracket.
    around: HashMap<(usize, char), Option<usize>>,
    brackets: OnceCell<Rc<Brackets>>,
    /// A copy of the text: its own declarations are read from other copies
    /// of it.
    copy: Box<str>,
    words: OnceCell<Words>,
    /// Whether it writes a binding class's name at all.
    names_binding: OnceCell<bool>,
    /// The view binding each name of the text is declared as.
    bindings: HashMap<String, Option<String>>,
    hash: OnceCell<u64>,
    /// Whether the text has each of these in it.
    has: HashMap<Box<str>, bool>,
    facts: Vec<Rc<FileFacts>>,
}

impl Kept {
    /// Whether `text` is the very text kept, not a copy or a part of it.
    fn is(&self, text: &str) -> bool {
        self.text == (text.as_ptr(), text.len())
    }
}

/// Where each word of a text starts.
struct Words(HashMap<Box<str>, Rc<[usize]>>);

impl Words {
    fn of(text: &str) -> Words {
        let mut found: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut start = None;
        for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
            match (nav::is_word_char(c), start) {
                (true, None) => start = Some(i),
                (false, Some(from)) => {
                    found.entry(&text[from..i]).or_default().push(from);
                    start = None;
                }
                _ => {}
            }
        }
        Words(found.into_iter().map(|(word, starts)| (word.into(), starts.into())).collect())
    }
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// While it is there, the files read on this thread, and what is found out
/// about types in the text, are remembered.
pub(super) struct Keeping<'a>(#[allow(dead_code)] super::kotlin_types::Keeping<'a>);

pub(super) fn keep(text: &str) -> Keeping<'_> {
    KEPT.set(Some(Kept { text: (text.as_ptr(), text.len()), files: HashMap::new(), around: HashMap::new(), brackets: OnceCell::new(), copy: text.into(), words: OnceCell::new(), names_binding: OnceCell::new(), bindings: HashMap::new(), hash: OnceCell::new(), has: HashMap::new(), facts: Vec::new() }));
    Keeping(super::kotlin_types::keep(text))
}

impl Drop for Keeping<'_> {
    fn drop(&mut self) {
        KEPT.set(None);
    }
}

/// The text of the file at `path`, which `read` reads.
pub(super) fn read(path: &str, read: impl FnOnce() -> Option<String>) -> Option<String> {
    if let Some(known) = KEPT.with_borrow(|kept| kept.as_ref()?.files.get(path).cloned()) {
        return known;
    }
    let text = read();
    KEPT.with_borrow_mut(|kept| {
        if let Some(kept) = kept {
            kept.files.insert(path.to_owned(), text.clone());
        }
    });
    text
}

/// What `find` tells about `text` naming a binding class: asked once while
/// the text is kept, for every name of it asks.
pub(super) fn names_binding(text: &str, find: impl FnOnce() -> bool) -> bool {
    KEPT.with_borrow(|kept| match kept.as_ref().filter(|kept| kept.text == (text.as_ptr(), text.len())) {
        Some(kept) => *kept.names_binding.get_or_init(find),
        None => find(),
    })
}

/// [`super::store::text_hash`] of `text`, worked out once for the kept one.
pub(super) fn hash(text: &str) -> u64 {
    KEPT.with_borrow(|kept| match kept.as_ref().filter(|kept| kept.is(text)) {
        Some(kept) => *kept.hash.get_or_init(|| super::store::text_hash(text)),
        None => super::store::text_hash(text),
    })
}

/// `text.contains(needle)`, looked for once in the kept text: it is asked
/// for every name, and a big file takes long to go through each time.
pub(super) fn contains(text: &str, needle: &str) -> bool {
    KEPT.with_borrow_mut(|kept| match kept.as_mut().filter(|kept| kept.is(text)) {
        Some(kept) => match kept.has.get(needle) {
            Some(has) => *has,
            None => {
                let has = text.contains(needle);
                kept.has.insert(needle.into(), has);
                has
            }
        },
        None => text.contains(needle),
    })
}

/// The view binding `name` is declared as in `text`, which `find` looks
/// for: once, while the text is kept.
pub(super) fn binding(text: &str, name: &str, find: impl FnOnce() -> Option<String>) -> Option<String> {
    let here = |kept: &Kept| kept.text == (text.as_ptr(), text.len());
    if let Some(known) = KEPT.with_borrow(|kept| kept.as_ref().filter(|kept| here(kept))?.bindings.get(name).cloned()) {
        return known;
    }
    let found = find();
    KEPT.with_borrow_mut(|kept| {
        if let Some(kept) = kept.as_mut().filter(|kept| here(kept)) {
            kept.bindings.insert(name.to_owned(), found.clone());
        }
    });
    found
}

/// How many trees a [`KeepingTrees`] holds before starting over.
const TREES: usize = 256;

thread_local! {
    static KEPT_TREES: RefCell<Option<HashMap<(Lang, usize, u64), tree_sitter::Tree>>> = const { RefCell::new(None) };
}

/// While it is there, the trees parsed on this thread are remembered: one
/// Find Usages asks about the same declarations' files for every use.
pub(super) struct KeepingTrees;

pub(super) fn keep_trees() -> KeepingTrees {
    KEPT_TREES.set(Some(HashMap::new()));
    KeepingTrees
}

impl Drop for KeepingTrees {
    fn drop(&mut self) {
        KEPT_TREES.set(None);
    }
}

/// The tree of `text`, which `parse` makes: once, while trees are kept.
pub(super) fn tree(lang: Lang, text: &str, parse: impl FnOnce() -> Option<tree_sitter::Tree>) -> Option<tree_sitter::Tree> {
    if KEPT_TREES.with_borrow(Option::is_none) {
        return parse();
    }
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(text, &mut hasher);
    let key = (lang, text.len(), std::hash::Hasher::finish(&hasher));
    if let Some(tree) = KEPT_TREES.with_borrow(|trees| trees.as_ref()?.get(&key).cloned()) {
        return Some(tree);
    }
    let tree = parse()?;
    KEPT_TREES.with_borrow_mut(|trees| {
        if let Some(trees) = trees {
            if trees.len() >= TREES {
                trees.clear();
            }
            trees.insert(key, tree.clone());
        }
    });
    Some(tree)
}

/// Whether `text` is the one kept, or how it starts.
fn is_kept(kept: &Kept, text: &str) -> bool {
    kept.text.0 == text.as_ptr() && text.len() <= kept.text.1
}

/// The `open` bracket around the line's end at `line_end` of `text`, if it
/// was asked for before.
pub(super) fn known_around(text: &str, line_end: usize, open: char) -> Option<Option<usize>> {
    KEPT.with_borrow(|kept| kept.as_ref().filter(|kept| is_kept(kept, text))?.around.get(&(line_end, open)).copied())
}

/// It is `found` for each of these.
pub(super) fn remember_around(text: &str, line_ends: &[usize], open: char, found: Option<usize>) {
    KEPT.with_borrow_mut(|kept| {
        if let Some(kept) = kept.as_mut().filter(|kept| is_kept(kept, text)) {
            kept.around.extend(line_ends.iter().map(|end| ((*end, open), found)));
        }
    });
}

/// Where `name` stands as a whole word in `text`, when it is one word and
/// the text is the kept one or a copy of it: its words are found once for
/// all the names. Other files are asked about too few to be worth it.
pub(super) fn words(text: &str, name: &str) -> Option<Rc<[usize]>> {
    if name.is_empty() || !name.chars().all(nav::is_word_char) {
        return None;
    }
    KEPT.with_borrow(|kept| {
        let kept = kept.as_ref().filter(|kept| kept.is(text) || *kept.copy == *text)?;
        let words = kept.words.get_or_init(|| Words::of(text));
        Some(words.0.get(name).cloned().unwrap_or_else(|| Rc::from([])))
    })
}

/// The kept text's brackets, when `text` is it.
pub(super) fn brackets(text: &str) -> Option<Rc<Brackets>> {
    KEPT.with_borrow(|kept| kept.as_ref().filter(|kept| kept.text == (text.as_ptr(), text.len())).map(|kept| kept.brackets.get_or_init(|| Rc::new(Brackets::of(text))).clone()))
}

/// Which brackets are open where in a text.
pub(super) struct Brackets {
    /// The code between strings and comments.
    code: Vec<Range<usize>>,
    /// Each bracket that was opened, and the one around it.
    opened: Vec<(usize, Option<usize>)>,
    /// The innermost of them after each bracket in the text.
    after: Vec<(usize, Option<usize>)>,
}

impl Brackets {
    fn of(text: &str) -> Self {
        let mut found = Brackets { code: Vec::new(), opened: Vec::new(), after: Vec::new() };
        let mut open: Option<usize> = None;
        for (i, c, _) in super::kotlin_signature::code(text, 0..text.len()) {
            match found.code.last_mut().filter(|range| range.end == i) {
                Some(range) => range.end = i + c.len_utf8(),
                None => found.code.push(i..i + c.len_utf8()),
            }
            let is_brace = |at: usize| text[at..].starts_with('{');
            match c {
                '(' | '[' | '{' => {
                    found.opened.push((i, open));
                    open = Some(found.opened.len() - 1);
                }
                ')' | ']' => {
                    if let Some((_, around)) = open.map(|o| found.opened[o]).filter(|(at, _)| !is_brace(*at)) {
                        open = around;
                    }
                }
                // An unclosed parenthesis ends with the block it is in.
                '}' => {
                    if let Some(brace) = std::iter::successors(open, |o| found.opened[*o].1).find(|o| is_brace(found.opened[*o].0)) {
                        open = found.opened[brace].1;
                    }
                }
                _ => continue,
            }
            found.after.push((i, open));
        }
        found
    }

    /// The brackets open at `at`, outermost first; None in a string or a
    /// comment.
    pub fn open_at(&self, at: usize) -> Option<Vec<usize>> {
        let code = self.code.partition_point(|range| range.end <= at);
        self.code.get(code).filter(|range| range.start <= at)?;
        let innermost = self.after[..self.after.partition_point(|(i, _)| *i < at)].last().and_then(|(_, open)| *open);
        let mut open: Vec<usize> = std::iter::successors(innermost, |o| self.opened[*o].1).map(|o| self.opened[o].0).collect();
        open.reverse();
        Some(open)
    }
}

pub(super) struct FileFacts {
    lang: Lang,
    text: String,
    hints: OnceCell<Vec<String>>,
    prose: OnceCell<Vec<Range<usize>>>,
    words: OnceCell<HashSet<Box<str>>>,
    header: OnceCell<Header>,
    scopes: OnceCell<nav::ImportedPackages>,
}

/// Those of `text`, on this thread.
pub(super) fn of(lang: Lang, text: &str) -> Rc<FileFacts> {
    thread_local! {
        static LAST: RefCell<Option<Rc<FileFacts>>> = const { RefCell::new(None) };
    }
    // The kept text's are had without comparing the two.
    let kept = KEPT.with_borrow(|kept| kept.as_ref().filter(|kept| kept.is(text))?.facts.iter().find(|facts| facts.lang == lang).cloned());
    if let Some(facts) = kept {
        return facts;
    }
    let facts = LAST.with(|last| {
        let mut last = last.borrow_mut();
        if let Some(facts) = last.as_ref().filter(|facts| facts.lang == lang && facts.text == text) {
            return facts.clone();
        }
        let facts = Rc::new(FileFacts { lang, text: text.to_owned(), hints: OnceCell::new(), prose: OnceCell::new(), words: OnceCell::new(), header: OnceCell::new(), scopes: OnceCell::new() });
        *last = Some(facts.clone());
        facts
    });
    KEPT.with_borrow_mut(|kept| {
        if let Some(kept) = kept.as_mut().filter(|kept| kept.is(text)) {
            kept.facts.push(facts.clone());
        }
    });
    facts
}

impl FileFacts {
    /// [`nav::import_hints`].
    pub fn hints(&self) -> &[String] {
        self.hints.get_or_init(|| nav::import_hints(self.lang, &self.text))
    }

    /// The comments and strings around the code.
    pub fn prose(&self) -> &[Range<usize>] {
        self.prose.get_or_init(|| nav::comments_and_strings(&self.text, self.lang))
    }

    /// The package and the imports.
    pub fn header(&self) -> &Header {
        self.header.get_or_init(|| crate::domain::imports::header(&self.text))
    }

    pub fn scopes(&self) -> &nav::ImportedPackages {
        self.scopes.get_or_init(|| nav::ImportedPackages::of(&self.text))
    }

    /// Whether `word` is somewhere in the text, as a whole word.
    pub fn mentions(&self, word: &str) -> bool {
        self.words.get_or_init(|| self.text.split(|c| !nav::is_word_char(c)).filter(|w| !w.is_empty()).map(Into::into).collect()).contains(word)
    }
}

#[cfg(test)]
mod kept_text_tests {
    use super::*;

    #[test]
    fn what_is_asked_of_the_kept_text_is_its_own() {
        let first = String::from("package a\nfun f() = x is Y\n");
        {
            let _keeping = keep(&first);
            assert!(contains(&first, " is ") && contains(&first, " is "));
            assert!(!contains(&first[..10], " is "), "a part isn't the text");
            assert_eq!(hash(&first), super::super::store::text_hash(&first));
            assert_eq!(of(Lang::Kotlin, &first).header().package, "a");
            assert!(Rc::ptr_eq(&of(Lang::Kotlin, &first), &of(Lang::Kotlin, &first)));
        }
        let second = String::from("package b\nfun g() = 1\n");
        let _keeping = keep(&second);
        assert!(!contains(&second, " is "));
        assert_eq!(hash(&second), super::super::store::text_hash(&second));
        assert_eq!(of(Lang::Kotlin, &second).header().package, "b");
    }
}
