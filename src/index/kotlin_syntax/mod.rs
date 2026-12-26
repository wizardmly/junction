//! Kotlin's syntax errors, where and as IntelliJ shows them: its parser
//! (`compiler/psi/parser` of JetBrains/kotlin, Apache 2.0) followed step by
//! step, but for the tree it builds. See [`super::java_syntax`]. And the
//! colors its highlighter gives what it needn't resolve ([`colors`]).

mod colors;
mod declarations;
mod expressions;
mod kdoc;
mod keywords;
mod lexer;
mod names;
mod types;

use std::ops::Range;

use colors::Style;
pub use colors::{COMPOSABLE, colors, file_colors, script_colors};
use lexer::{T, Token};
use names::Note;
pub use keywords::{declares, keywords};
pub use names::{Reference, Used, in_type, is_composable_type, references};

/// An error over `range`, empty where something is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub range: Range<usize>,
    pub message: &'static str,
}

/// The errors in a Kotlin file, a `.kts` one with `script`, in order. None
/// when they aren't known: for code nested too deep.
pub fn syntax_errors(text: &str, script: bool) -> Option<Vec<SyntaxError>> {
    parse(text, if script { CodeKind::Script } else { CodeKind::File }).errors
}

/// The names in the KDoc comment `text` that refer to something, with their
/// brackets: each whether a `@param` is about it, and that it is whole.
pub fn doc_names(text: &str) -> Vec<(Range<usize>, bool, bool)> {
    let parts = kdoc::parts(text);
    let is_param = |i: usize| i.checked_sub(1).map(|i| &parts[i]).is_some_and(|(tag, part)| *part == kdoc::Part::Tag && text[tag.clone()].eq_ignore_ascii_case("@param") && text[tag.end..parts[i].0.start].trim().is_empty());
    let links = parts.iter().enumerate().filter(|(_, (link, part))| *part == kdoc::Part::Link && !text[link.clone()].contains('`'));
    links.map(|(i, (link, _))| (link.clone(), is_param(i), true)).collect()
}

/// Whether the unfinished KDoc comment `text` ends in a tag's name
/// (`Some(None)`) or a link: where that starts, and whether a `@param` is
/// about it.
pub fn doc_end(text: &str) -> Option<Option<(usize, bool)>> {
    let last = |written: String| {
        let (range, part) = kdoc::parts(&written).into_iter().find(|(range, _)| range.contains(&text.len()))?;
        if part == kdoc::Part::Tag {
            return Some(None);
        }
        let param = doc_names(&written).into_iter().find(|(link, _, _)| *link == range)?.1;
        Some(Some((range.start, param)))
    };
    last(format!("{text}x */")).or_else(|| last(format!("{text}x] */")))
}

struct Parsed {
    tokens: Vec<Token>,
    /// The tokens' types, soft keywords among them.
    kinds: Vec<T>,
    /// Names and other tokens with a color of their own.
    styled: Vec<(Range<usize>, Style)>,
    /// What there is to know about names, by the parsed pieces.
    notes: Vec<Vec<(usize, Note)>>,
    errors: Option<Vec<SyntaxError>>,
}

fn parse(text: &str, kind: CodeKind) -> Parsed {
    let tokens = lexer::tokens(text);
    let mut kinds: Vec<T> = tokens.iter().map(|t| t.kind).collect();
    let (mut out, mut styled, mut notes) = (Vec::new(), Vec::new(), Vec::new());
    let mut steps = 0;
    // A script's are of its class.
    let inside = Inside { class: matches!(kind, CodeKind::Script), ..Inside::default() };
    let mut code = vec![Code { tokens: 0..tokens.len(), kind, inside }];
    // The blocks of code and lambdas on their own: what's wrong in one stays
    // in it.
    while let Some(Code { tokens: range, kind, inside }) = code.pop() {
        for at in range.clone() {
            kinds[at] = tokens[at].kind;
        }
        steps += range.len() / 8;
        let mut parser = Parser::new(text, &tokens, &mut kinds, range, steps, inside);
        match kind {
            CodeKind::File => parser.file(),
            CodeKind::Script => parser.script(),
            CodeKind::Block => parser.block_now(),
            CodeKind::Lambda => parser.function_literal(false, false),
        }
        if parser.gave_up {
            return Parsed { tokens, kinds, styled, notes, errors: None };
        }
        parser.finish(&mut out, &mut code);
        steps = parser.steps;
        styled.append(&mut parser.styled);
        notes.push(parser.notes());
    }
    for doc in tokens.iter().filter(|t| t.kind == T::DocComment) {
        for (link, _) in kdoc::parts(&text[doc.start..doc.end]).into_iter().filter(|(_, part)| *part == kdoc::Part::Link) {
            let link = doc.start + link.start..doc.start + link.end;
            if let Some((at, message)) = kdoc::link_error(&text[link.clone()]) {
                let at = link.start + at;
                out.push(SyntaxError { range: at..at, message });
            }
        }
    }
    out.sort_by_key(|e| (e.range.start, e.range.end));
    out.dedup();
    Parsed { tokens, kinds, styled, notes, errors: Some(out) }
}

/// Code nested deeper isn't looked at.
const DEPTH: usize = 1000;
/// Nor code that takes going back and trying again more often than this for
/// each token.
const TRIES: usize = 100;

struct Code {
    tokens: Range<usize>,
    kind: CodeKind,
    inside: Inside,
}

/// What names mean something of their own there.
#[derive(Clone, Copy, Default)]
struct Inside {
    /// `field`.
    accessor: bool,
    /// It is a `var`'s.
    mutable: bool,
    /// `it`.
    lambda: bool,
    /// Declarations are a class's, not the file's.
    class: bool,
}

#[derive(Clone, Copy)]
enum CodeKind {
    File,
    Script,
    Block,
    Lambda,
}

/// Tokens of these types.
#[derive(Clone, Copy)]
struct Set([u64; 3]);

const fn set(kinds: &[T]) -> Set {
    let (mut bits, mut i) = ([0; 3], 0);
    while i < kinds.len() {
        let kind = kinds[i] as usize;
        bits[kind / 64] |= 1 << (kind % 64);
        i += 1;
    }
    Set(bits)
}

impl Set {
    const NONE: Set = set(&[]);

    const fn or(self, other: Set) -> Set {
        Set([self.0[0] | other.0[0], self.0[1] | other.0[1], self.0[2] | other.0[2]])
    }

    const fn minus(self, other: Set) -> Set {
        Set([self.0[0] & !other.0[0], self.0[1] & !other.0[1], self.0[2] & !other.0[2]])
    }

    fn has(self, kind: T) -> bool {
        self.0[kind as usize / 64] & (1 << (kind as usize % 64)) != 0
    }

    fn has_next(self, kind: Option<T>) -> bool {
        kind.is_some_and(|kind| self.has(kind))
    }
}

/// What the parser came by, in order. Where an error with nothing in it is
/// shown depends on the one before it, as in IntelliJ's `PsiBuilderImpl`.
struct Item {
    /// The next token there.
    at: usize,
    what: What,
    edge: Edge,
}

#[derive(Clone, Copy)]
enum What {
    /// A node starts here.
    Start,
    /// It turned out to be none.
    Dropped,
    /// One ends here.
    Done,
    /// Something is missing here.
    Missing(&'static str),
    /// What is from this item on doesn't belong there.
    Wrong(usize, &'static str),
    /// The end of code to parse on its own, from this item on.
    Code(usize, CodeKind, Inside),
    /// Something about the next token, a name; nothing to IntelliJ.
    Note(Note),
}

/// Which of the white space and comments around it a node takes in.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    None,
    /// None of it, right after what is before.
    Previous,
    /// The comments above it.
    Comments,
    /// Only a doc comment.
    DocComment,
    /// The comments after it on its last line.
    Trailing,
}

struct Parser<'a> {
    text: &'a str,
    tokens: &'a [Token],
    /// The tokens' types as they are taken by now.
    kinds: &'a mut [T],
    range: Range<usize>,
    /// The next token, never white space or a comment.
    at: usize,
    /// Where what is being parsed ends for now, `range.end` at most.
    stop: usize,
    items: Vec<Item>,
    /// By the tokens, but for a called name, which comes after its arguments.
    styled: Vec<(Range<usize>, Style)>,
    inside: Inside,
    /// Whether a new line counts, by what the code is in.
    newlines: Vec<bool>,
    /// Whether `?.`, `?:` and `!!` are one token each.
    join: Vec<bool>,
    /// In a `by …` of a class's supertypes, how deep `newlines` was at its
    /// start: a `{` there is the class's body.
    by: Option<usize>,
    depth: usize,
    /// How many tokens were gone past.
    steps: usize,
    gave_up: bool,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, tokens: &'a [Token], kinds: &'a mut [T], range: Range<usize>, steps: usize, inside: Inside) -> Self {
        let (at, stop) = (range.start, range.end);
        let mut parser = Parser {
            text, tokens, kinds, range, at, stop, items: Vec::new(), styled: Vec::new(), inside,
            newlines: vec![true], join: vec![true], by: None,
            depth: 0, steps, gave_up: false,
        };
        parser.skip_blank();
        parser
    }

    fn skip_blank(&mut self) {
        while self.at < self.range.end && self.kinds[self.at].is_blank() {
            self.at += 1;
        }
    }

    fn eof(&self) -> bool {
        self.at >= self.stop
    }

    /// The type `n` tokens on, white space and comments counted.
    fn raw(&self, n: isize) -> Option<T> {
        let at = self.at.checked_add_signed(n)?;
        self.range.contains(&at).then(|| self.kinds[at])
    }

    fn joined(&self, kind: T, next: isize) -> T {
        match (kind, kind == T::Quest || kind == T::Excl) {
            (_, false) => kind,
            _ => match (kind, self.raw(next)) {
                (T::Quest, Some(T::Dot)) => T::SafeAccess,
                (T::Quest, Some(T::Colon)) => T::Elvis,
                (T::Excl, Some(T::Excl)) => T::ExclExcl,
                _ => kind,
            },
        }
    }

    fn joins(&self) -> bool {
        self.join.last() == Some(&true)
    }

    /// The next token's type.
    fn kind(&self) -> Option<T> {
        if self.eof() {
            return None;
        }
        let kind = self.kinds[self.at];
        Some(if self.joins() { self.joined(kind, 1) } else { kind })
    }

    /// The type of the token `n` after the next one.
    fn ahead(&self, n: usize) -> Option<T> {
        if self.eof() {
            return None;
        }
        let truncated = self.stop < self.range.end;
        let joins = self.joins() && !truncated;
        let two = joins && matches!(self.kind(), Some(T::SafeAccess | T::Elvis | T::ExclExcl));
        let mut at = self.at;
        for _ in 0..n + usize::from(two) {
            at += 1;
            while at < self.range.end && self.kinds[at].is_blank() {
                at += 1;
            }
        }
        let kind = *self.kinds.get(at).filter(|_| at < self.stop)?;
        Some(if joins && !two { self.joined(kind, 2) } else { kind })
    }

    fn word(&self) -> &'a str {
        self.tokens.get(self.at).filter(|_| !self.eof()).map_or("", |t| &self.text[t.start..t.end])
    }

    /// Whether the next token is on a new line, where one counts.
    fn newline(&self) -> bool {
        self.newlines.last() == Some(&true)
            && (self.at >= self.range.end || (self.at > self.range.start && self.tokens[self.at].newline))
    }

    fn line_end(&self) -> bool {
        self.eof() || self.kind() == Some(T::Semicolon) || self.newline()
    }

    /// Whether the next token is a `kind`. A soft keyword is taken for one
    /// then, or for a name.
    fn at(&mut self, kind: T) -> bool {
        let found = self.kind();
        if found == Some(kind) {
            return true;
        }
        if kind == T::LineEnd {
            return self.line_end();
        }
        let Some(found) = found else { return false };
        let same = (found == T::Ident && kind.is_soft() && self.tokens[self.at].soft == kind)
            || (kind == T::Ident && found.is_soft());
        if same {
            self.kinds[self.at] = kind;
        }
        same
    }

    fn at_set(&mut self, set: Set) -> bool {
        let found = self.kind();
        if set.has_next(found) || (set.has(T::LineEnd) && self.line_end()) {
            return true;
        }
        let Some(found) = found else { return false };
        let soft = self.tokens[self.at].soft;
        if found == T::Ident && soft != T::Ident && set.has(soft) {
            self.kinds[self.at] = soft;
            return true;
        }
        if found.is_soft() && set.has(T::Ident) {
            self.kinds[self.at] = T::Ident;
            return true;
        }
        false
    }

    fn advance(&mut self) {
        if self.at >= self.range.end {
            return;
        }
        let two = matches!(self.kind(), Some(T::SafeAccess | T::Elvis | T::ExclExcl));
        self.at += 1 + usize::from(two);
        self.skip_blank();
        self.steps += 1;
        if self.steps > self.tokens.len().saturating_mul(TRIES) + 10_000 {
            self.give_up();
        }
    }

    /// Nothing is left to parse, then.
    fn give_up(&mut self) {
        self.gave_up = true;
        self.at = self.range.end;
    }

    /// Goes past the next token if it is a `kind`.
    fn eat(&mut self, kind: T) -> bool {
        let found = self.at(kind);
        if found {
            self.advance();
        }
        found
    }

    fn eat_or_backtick(&mut self, kind: T) -> bool {
        let found = self.eat(kind);
        if !found && kind == T::Ident && self.word() == "`" {
            self.advance();
        }
        found
    }

    fn expect(&mut self, kind: T, message: &'static str) -> bool {
        let found = self.eat_or_backtick(kind);
        if !found {
            self.missing(message);
        }
        found
    }

    /// What is there instead of a `kind` is gone past, unless it is one of
    /// `recovery`.
    fn expect_or(&mut self, kind: T, message: &'static str, recovery: Set) -> bool {
        let found = self.eat_or_backtick(kind);
        if !found {
            self.missing_or_wrong(message, recovery);
        }
        found
    }

    fn missing_or_wrong(&mut self, message: &'static str, recovery: Set) {
        let kind = self.kind();
        if recovery.has_next(kind)
            || matches!(kind, Some(T::LBrace | T::RBrace))
            || (recovery.has(T::LineEnd) && self.line_end())
        {
            self.missing(message);
        } else {
            self.wrong(message, 1);
        }
    }

    /// The next `n` tokens don't belong there.
    fn wrong(&mut self, message: &'static str, n: usize) {
        let mark = self.mark();
        for _ in 0..n {
            self.advance();
        }
        self.wrong_from(mark, message);
    }

    /// Everything up to one of `end` doesn't.
    fn wrong_until(&mut self, message: &'static str, end: Set) {
        let mark = self.mark();
        self.skip_until(end);
        self.wrong_from(mark, message);
    }

    fn skip_until(&mut self, end: Set) {
        while !self.eof() && !end.has_next(self.kind()) && !(end.has(T::LineEnd) && self.line_end()) {
            self.advance();
        }
    }

    fn missing(&mut self, message: &'static str) {
        let last = self.items.iter().rev().find(|item| !matches!(item.what, What::Dropped | What::Note(_)));
        if last.is_some_and(|last| last.at == self.at && matches!(last.what, What::Missing(_))) {
            return;
        }
        self.push(What::Missing(message));
    }

    fn push(&mut self, what: What) {
        self.items.push(Item { at: self.at, what, edge: Edge::None });
    }

    /// A node starts here.
    fn mark(&mut self) -> usize {
        self.push(What::Start);
        self.items.len() - 1
    }

    fn done(&mut self) {
        self.push(What::Done);
    }

    /// The declaration from `mark` on ends here.
    fn declared(&mut self, mark: usize, above: Edge) {
        self.done();
        if let Some(last) = self.items.last_mut() {
            last.edge = Edge::Trailing;
        }
        self.items[mark].edge = above;
    }

    fn wrong_from(&mut self, mark: usize, message: &'static str) {
        self.left_bound(mark);
        self.push(What::Wrong(mark, message));
    }

    fn done_left_bound(&mut self, mark: usize) {
        self.left_bound(mark);
        self.done();
    }

    /// A node of this type is right after what is before when there is nothing
    /// in it.
    fn left_bound(&mut self, mark: usize) {
        if self.items[mark].at == self.at {
            self.items[mark].edge = Edge::Previous;
        }
    }

    fn drop(&mut self, mark: usize) {
        self.items[mark].what = What::Dropped;
    }

    fn done_if(&mut self, mark: usize, node: bool) {
        if node { self.done() } else { self.drop(mark) }
    }

    fn wrong_if(&mut self, mark: usize, wrong: bool, message: &'static str) {
        if wrong { self.wrong_from(mark, message) } else { self.drop(mark) }
    }

    fn back_to(&mut self, mark: usize) {
        if !self.gave_up {
            self.at = self.items[mark].at;
        }
        self.unstyle(self.items[mark].at);
        self.items.truncate(mark);
    }

    fn unstyle(&mut self, from: usize) {
        while self.styled.last().is_some_and(|(tokens, _)| tokens.start >= from) {
            self.styled.pop();
        }
    }

    /// What there is to know about the name that comes next, if one does.
    fn note(&mut self, note: Note) {
        if self.kind().is_some_and(|kind| kind == T::Ident || kind.is_soft()) {
            self.push(What::Note(note));
        }
    }

    /// What was declared since the token `start` is known up to here.
    fn scope_ends(&mut self, start: usize) {
        self.push(What::Note(Note::ScopeEnd(start)));
    }

    fn notes(&self) -> Vec<(usize, Note)> {
        self.items.iter().filter_map(|item| if let What::Note(note) = item.what { Some((item.at, note)) } else { None }).collect()
    }

    /// The next `n` tokens have this color.
    fn style(&mut self, n: usize, style: Style) {
        if !self.eof() {
            self.styled.push((self.at..(self.at + n).min(self.range.end), style));
        }
    }

    /// The name that comes next, if one does.
    fn style_name(&mut self, style: Style) {
        if self.at(T::Ident) {
            self.style(1, style);
        }
    }

    /// What was parsed since the token `from`.
    fn style_from(&mut self, from: usize, style: Style) {
        let mut end = self.at;
        while end > from && self.kinds[end - 1].is_blank() {
            end -= 1;
        }
        if end > from {
            self.styled.push((from..end, style));
        }
    }

    /// From `mark` to the `}` of the `{` at `open` is parsed on its own.
    fn code(&mut self, mark: usize, open: usize, kind: CodeKind) {
        if !self.gave_up {
            let after = self.tokens[open].after;
            self.at = if after == 0 { self.range.end } else { after.min(self.range.end) };
            self.skip_blank();
        }
        self.unstyle(self.items[mark].at);
        self.items.truncate(mark + 1);
        self.push(What::Code(mark, kind, self.inside));
    }

    fn in_newlines<R>(&mut self, count: bool, parse: impl FnOnce(&mut Self) -> R) -> R {
        self.newlines.push(count);
        let result = parse(self);
        self.newlines.pop();
        result
    }

    /// Whether to go one level deeper; undone with `self.depth -= 1`.
    fn deeper(&mut self) -> bool {
        self.depth += 1;
        if self.depth > DEPTH {
            self.give_up();
        }
        !self.gave_up
    }

    /// The type of the token before the next one.
    fn last(&self) -> Option<T> {
        self.kinds[self.range.start..self.at].iter().rev().copied().find(|kind| !kind.is_blank())
    }

    /// Adds the errors to `out` and what is still to be parsed to `code`.
    fn finish(&self, out: &mut Vec<SyntaxError>, code: &mut Vec<Code>) {
        // Where the items are once white space is taken in or left out.
        let mut places = vec![0; self.items.len()];
        let (mut previous, mut last_missing) = (self.range.start, None);
        let place = |at: usize| match self.tokens.get(at).filter(|_| at < self.range.end) {
            Some(token) => token.start,
            None => self.tokens[self.range.clone()].last().map_or(0, |t| t.end),
        };
        for (i, item) in self.items.iter().enumerate() {
            if matches!(item.what, What::Dropped | What::Note(_)) {
                continue;
            }
            let end = item.at.max(previous);
            let mut start = end;
            while start > previous && self.kinds[start - 1].is_blank() {
                start -= 1;
            }
            let at = match (item.what, item.edge) {
                // The file's own start.
                (What::Start, _) if i == 0 => self.range.start,
                (What::Start, Edge::None) => end,
                (_, edge) => start + self.taken_in(start..end, edge),
            };
            (places[i], previous) = (at, at);
            match item.what {
                What::Missing(message) if last_missing != Some(at) => {
                    last_missing = Some(at);
                    out.push(SyntaxError { range: place(at)..place(at), message });
                }
                What::Wrong(from, message) => out.push(SyntaxError { range: place(places[from])..place(at), message }),
                What::Code(from, kind, inside) => {
                    // The end of a string without a `"` isn't there without
                    // the new line after it.
                    let cut = at > 0 && self.tokens[at - 1].kind == T::Dangling;
                    code.push(Code { tokens: places[from]..at - usize::from(cut), kind, inside });
                }
                _ => {}
            }
        }
    }

    /// How many of the white space and comments in `blank` come before the
    /// edge.
    fn taken_in(&self, blank: Range<usize>, edge: Edge) -> usize {
        let kinds = &self.kinds[blank.clone()];
        let lines = |i: usize| {
            let token = &self.tokens[blank.start + i];
            self.text[token.start..token.end].matches('\n').count()
        };
        let doc = || kinds.iter().rposition(|kind| *kind == T::DocComment);
        match edge {
            Edge::None | Edge::Previous => 0,
            Edge::DocComment => doc().unwrap_or(kinds.len()),
            Edge::Comments => doc().unwrap_or_else(|| {
                let mut from = kinds.len();
                for i in (0..kinds.len()).rev() {
                    if kinds[i] == T::WhiteSpace {
                        if lines(i) > 1 {
                            break;
                        }
                    } else if i == 0 || (kinds[i - 1] == T::WhiteSpace && lines(i - 1) > 0) {
                        from = i;
                    }
                }
                from
            }),
            Edge::Trailing => {
                let mut to = 0;
                for (i, kind) in kinds.iter().enumerate() {
                    match kind {
                        T::WhiteSpace if lines(i) == 0 => {}
                        T::LineComment | T::BlockComment => to = i + 1,
                        _ => break,
                    }
                }
                to
            }
        }
    }
}

#[cfg(test)]
mod tests;
