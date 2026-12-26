//! Java's syntax errors, where and as IntelliJ shows them: its parser
//! (`java/java-syntax`, Apache 2.0) followed step by step, but for the tree
//! it builds. A tree-sitter tree can't tell them: what its recovery makes
//! of an unfinished line is often an error on the class's first one.

mod declarations;
mod expressions;
mod colors;
mod javadoc;
mod keywords;
mod lexer;
mod names;
mod references;
mod statements;

use std::collections::HashMap;
use std::ops::Range;

pub use colors::colors;
pub use keywords::{keywords, member_start};
pub use names::{Kind, Unsure};
use lexer::{T, Token, Unclosed};
use names::{Names, NamesMark};

/// An error over `range`, empty where something is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub range: Range<usize>,
    pub message: &'static str,
}

/// The names in the Javadoc comment `text` that refer to something: each
/// whether a `@param` is about it, and whether no `A#` is before it.
pub fn doc_names(text: &str) -> Vec<(Range<usize>, bool, bool)> {
    let parts = javadoc::parts(text).into_iter().filter(|(_, part)| matches!(part, javadoc::Part::Value | javadoc::Part::Reference));
    parts.map(|(name, part)| (name.clone(), part == javadoc::Part::Value, !text[..name.start].ends_with('#'))).collect()
}

/// Whether the unfinished Javadoc comment `text` ends in a tag's name
/// (`Some(None)`), what a tag is about or a reference: where that starts,
/// and whether a `@param` is about it.
pub fn doc_end(text: &str) -> Option<Option<(usize, bool)>> {
    let written = format!("{text}x */");
    let (range, part) = javadoc::parts(&written).into_iter().find(|(range, _)| range.contains(&text.len()))?;
    match part {
        javadoc::Part::Tag => Some(None),
        javadoc::Part::Value | javadoc::Part::Reference => Some(Some((range.start, part == javadoc::Part::Value))),
        javadoc::Part::Markup => None,
    }
}

/// The errors in a Java file, in order. None when they aren't known: a
/// `module-info.java`, or code nested too deep.
pub fn syntax_errors(text: &str) -> Option<Vec<SyntaxError>> {
    let (parser, unclosed) = parse(text);
    if parser.gave_up {
        return None;
    }
    let mut out: Vec<SyntaxError> = parser.errors.iter().map(|e| SyntaxError { range: parser.range(e), message: e.message }).collect();
    out.extend(unclosed.into_iter().map(|u| SyntaxError { range: u.start..u.end, message: u.message }));
    out.sort_by_key(|e| (e.range.start, e.range.end));
    out.dedup();
    Some(out)
}

/// The names whose color ([`colors`]) takes the project's other files.
pub fn unsure(text: &str) -> Vec<Unsure> {
    parse(text).0.unsure()
}

fn parse(text: &str) -> (Parser<'_>, Vec<Unclosed>) {
    let (tokens, unclosed) = lexer::tokens(text);
    let (stop, braces) = (tokens.len(), braces(&tokens));
    let mut parser = Parser {
        text,
        tokens,
        braces,
        at: 0,
        stop,
        errors: Vec::new(),
        blocks: Vec::new(),
        greedy: None,
        depth: 0,
        steps: 0,
        gave_up: false,
        names: Names::default(),
        scope_end: stop,
        class_body: 0..stop,
        in_interface: false,
    };
    parser.file();
    // The blocks of code, on their own: what's wrong in one stays in it.
    while let Some(Block { tokens, class_body }) = parser.blocks.pop() {
        (parser.at, parser.stop, parser.greedy) = (tokens.start, tokens.end, None);
        (parser.scope_end, parser.class_body, parser.in_interface) = (tokens.end, class_body, false);
        parser.code_block_deep(true);
    }
    (parser, unclosed)
}

/// Code nested deeper isn't looked at.
const DEPTH: usize = 1000;
/// Nor code that takes going back and trying again more often than this for
/// each token.
const TRIES: usize = 100;

struct Error {
    /// The tokens it covers; none where one is missing before `start`.
    tokens: Range<usize>,
    /// Right before the token, not right after the one before it.
    late: bool,
    message: &'static str,
}

struct Block {
    tokens: Range<usize>,
    /// The body of the class it is in.
    class_body: Range<usize>,
}

struct Parser<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    braces: HashMap<usize, usize>,
    /// The next token.
    at: usize,
    /// Where what is being parsed ends.
    stop: usize,
    errors: Vec<Error>,
    /// The blocks of code still to be parsed.
    blocks: Vec<Block>,
    /// An error before this token is marked right before it, not right after
    /// the one before: an unclosed list or block has the white space, or an
    /// empty element comes after it.
    greedy: Option<usize>,
    depth: usize,
    /// How many tokens were gone past.
    steps: usize,
    gave_up: bool,
    names: Names,
    /// Where the block or class body around the next token ends.
    scope_end: usize,
    class_body: Range<usize>,
    /// Whose fields are static.
    in_interface: bool,
}

/// A place to go back to.
#[derive(Clone, Copy)]
struct Mark {
    at: usize,
    errors: usize,
    blocks: usize,
    greedy: Option<usize>,
    names: NamesMark,
}

impl Parser<'_> {
    /// The next token's type.
    fn next(&self) -> Option<T> {
        self.tokens.get(self.at).filter(|_| self.at < self.stop).map(|t| t.kind)
    }

    fn is(&self, kind: T) -> bool {
        self.next() == Some(kind)
    }

    fn is_any(&self, kinds: &[T]) -> bool {
        self.next().is_some_and(|k| kinds.contains(&k))
    }

    /// The type of the token `n` after the next one, past `stop` too.
    fn ahead(&self, n: usize) -> Option<T> {
        self.tokens.get(self.at + n).map(|t| t.kind)
    }

    fn word(&self) -> &str {
        self.tokens.get(self.at).map_or("", |t| &self.text[t.start..t.end])
    }

    /// Whether the next token is this word, not a keyword everywhere.
    fn is_word(&self, word: &str) -> bool {
        self.is(T::Ident) && self.word() == word
    }

    fn advance(&mut self) {
        self.advance_by(1);
    }

    fn advance_by(&mut self, n: usize) {
        self.at = (self.at + n).min(self.tokens.len());
        self.steps += n;
        if self.steps > self.tokens.len().saturating_mul(TRIES) + 10_000 {
            self.give_up();
        }
    }

    /// Nothing is left to parse, then.
    fn give_up(&mut self) {
        self.gave_up = true;
        self.at = self.tokens.len();
    }

    /// Goes past the next token if it is a `kind`.
    fn eat(&mut self, kind: T) -> bool {
        self.eat_any(&[kind])
    }

    fn eat_any(&mut self, kinds: &[T]) -> bool {
        let found = self.is_any(kinds);
        if found {
            self.advance();
        }
        found
    }

    fn expect(&mut self, kind: T, message: &'static str) -> bool {
        let found = self.eat(kind);
        if !found {
            self.missing(message);
        }
        found
    }

    fn semicolon(&mut self) {
        self.expect(T::Semicolon, "';' expected");
    }

    /// The next token is taken for another type.
    fn remap(&mut self, kind: T) {
        if let Some(token) = self.tokens.get_mut(self.at) {
            token.kind = kind;
        }
    }

    fn mark(&self) -> Mark {
        Mark { at: self.at, errors: self.errors.len(), blocks: self.blocks.len(), greedy: self.greedy, names: self.names.mark() }
    }

    fn back_to(&mut self, mark: Mark) {
        if self.gave_up {
            return;
        }
        self.at = mark.at;
        self.errors.truncate(mark.errors);
        self.blocks.truncate(mark.blocks);
        self.greedy = mark.greedy;
        self.names.back_to(mark.names);
    }

    /// Something isn't there before the next token.
    fn missing(&mut self, message: &'static str) {
        self.wrong(self.at..self.at, message);
    }

    /// These tokens don't belong there.
    fn wrong(&mut self, tokens: Range<usize>, message: &'static str) {
        let late = self.greedy == Some(tokens.start);
        self.errors.push(Error { tokens, late, message });
    }

    /// Whether to go one level deeper; undone with `self.depth -= 1`.
    fn deeper(&mut self) -> bool {
        self.depth += 1;
        if self.depth > DEPTH {
            self.give_up();
        }
        !self.gave_up
    }

    fn range(&self, error: &Error) -> Range<usize> {
        let start = |at: usize| self.tokens.get(at).map_or(self.text.len(), |t| t.start);
        if !error.tokens.is_empty() {
            return start(error.tokens.start)..self.tokens[error.tokens.end - 1].end;
        }
        let at = match error.tokens.start {
            0 => start(0),
            at if error.late => start(at),
            at => self.tokens[at - 1].end,
        };
        at..at
    }

    /// Everything of a `{` up to its `}`, or to the end without one.
    fn balanced(&self, open: usize) -> (Range<usize>, bool) {
        let stop = self.stop.min(self.tokens.len()).max(open);
        match self.braces.get(&open).filter(|close| **close < stop) {
            Some(close) => (open..close + 1, true),
            None => (open..stop, false),
        }
    }
}

/// The `}` of every `{` that has one.
fn braces(tokens: &[Token]) -> HashMap<usize, usize> {
    let (mut open, mut out) = (Vec::new(), HashMap::new());
    for (at, token) in tokens.iter().enumerate() {
        match token.kind {
            T::LBrace => open.push(at),
            T::RBrace => out.extend(open.pop().map(|open| (open, at))),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests;
