//! KDoc's tags and links, as `KDoc.flex` and `KDocLinkParser` find them:
//! not in code spans and code blocks.

use std::ops::Range;

use super::lexer::{T, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `@param`, at a line's start.
    Tag,
    /// `[a.b]`, or the name after `@param` and the like.
    Link,
}

/// The tags with a name after them.
const WITH_NAME: &[&str] = &["throws", "exception", "param", "see", "property", "sample"];

#[derive(Clone, Copy, PartialEq)]
enum State {
    LineStart,
    /// After the `*` at a line's start.
    Start,
    /// After a tag that has a name.
    Tag,
    TagText,
    Contents,
    /// Between backticks, as many as `Kdoc::fence`.
    Span,
    /// In a block between ``` lines: its lines' start, after the `*`, and the
    /// rest.
    BlockLineStart,
    BlockStart,
    Block,
    /// A line indented by four.
    Indented,
}

struct Kdoc<'a> {
    text: &'a str,
    at: usize,
    state: State,
    /// Line breaks since there was text.
    breaks: usize,
    after_code: bool,
    fence: (u8, usize),
    parts: Vec<(Range<usize>, Part)>,
}

/// The parts of the comment `text`, a `/** … */`.
pub fn parts(text: &str) -> Vec<(Range<usize>, Part)> {
    let mut kdoc =
        Kdoc { text, at: 3.min(text.len()), state: State::Start, breaks: 0, after_code: false, fence: (0, 0), parts: Vec::new() };
    while kdoc.at < text.len() {
        kdoc.next();
    }
    kdoc.parts
}

/// What is wrong in a link: where in it, and the message.
pub fn link_error(link: &str) -> Option<(usize, &'static str)> {
    // Without the white space, but where it ends an error is before it.
    let found: Vec<_> = tokens(link).into_iter().filter(|t| !t.kind.is_blank()).collect();
    let bracket = found.first().is_some_and(|t| t.kind == T::LBracket);
    let mut at = usize::from(bracket);
    let end = |at: usize| at.checked_sub(1).map_or(0, |last| found[last].end);
    loop {
        if !found.get(at).is_some_and(|t| t.kind == T::Ident || t.kind.is_hard()) {
            return Some((end(at), "Identifier expected"));
        }
        at += 1;
        if found.get(at).is_none_or(|t| t.kind != T::Dot) {
            break;
        }
        at += 1;
    }
    match found.get(at) {
        Some(next) if bracket && next.kind != T::RBracket => Some((end(at), "Closing bracket expected")),
        Some(_) if !bracket => Some((end(at), "Expression expected")),
        _ => None,
    }
}

impl Kdoc<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn run(&self, of: impl Fn(u8) -> bool) -> usize {
        self.rest().bytes().take_while(|b| of(*b)).count()
    }

    fn go(&mut self, length: usize, state: State) {
        let line_start = matches!(state, State::LineStart | State::BlockLineStart);
        self.breaks = if line_start { self.breaks + 1 } else { 0 };
        self.at += length;
        self.state = state;
    }

    fn next(&mut self) {
        use State::*;
        let first = self.rest().as_bytes()[0];
        let any = self.rest().chars().next().map_or(1, char::len_utf8);
        let stars = self.run(|b| b == b'*');
        if stars > 0 && self.rest()[stars..].starts_with('/') {
            self.at += stars + 1;
            return;
        }
        let blank = self.run(|b| matches!(b, b' ' | b'\t' | b'\x0c'));
        let new_line = matches!(first, b'\n' | b'\r');
        match self.state {
            LineStart if blank > 0 => self.at += blank,
            LineStart if stars > 0 => {
                self.at += stars;
                self.state = Start;
            }
            BlockLineStart if blank > 0 => self.at += blank,
            BlockLineStart if stars > 0 => {
                self.at += stars;
                self.state = BlockStart;
            }
            Tag | TagText if new_line => self.go(1, LineStart),
            Tag | TagText if blank > 0 => self.at += blank,
            Tag | TagText => {
                let bracket = self.code_link();
                let found = if bracket > 0 || self.state == TagText { bracket } else { self.qualified(0) };
                if found == 0 {
                    return self.go(any, Contents);
                }
                self.parts.push((self.at..self.at + found, Part::Link));
                self.go(found, if self.state == Tag { TagText } else { Contents });
            }
            Span => {
                let ticks = self.run(|b| b == b'`');
                if new_line {
                    // The next line's `*`.
                    self.at += 1;
                    self.at += self.run(|b| matches!(b, b' ' | b'\t' | b'\x0c'));
                    let stars = self.run(|b| b == b'*');
                    if !self.rest()[stars..].starts_with('/') {
                        self.at += stars;
                    }
                } else if ticks > 0 && self.fence == (b'`', ticks) {
                    self.go(ticks, Contents);
                } else {
                    self.at += ticks.max(any);
                }
            }
            BlockLineStart | BlockStart | Block | Indented => {
                let fence = self.run(|b| b == first);
                if matches!(self.state, BlockLineStart | BlockStart)
                    && self.fence == (first, fence)
                    && self.rest()[fence..].trim_start_matches([' ', '\t', '\x0c']).starts_with('\n')
                {
                    return self.go(fence, Contents);
                }
                match new_line {
                    true => self.go(1, if self.state == Indented { LineStart } else { BlockLineStart }),
                    false if blank > 0 => self.at += blank,
                    false => self.go(any, if self.state == Indented { Indented } else { Block }),
                }
            }
            LineStart | Start | Contents => self.contents(first, any, blank, new_line),
        }
    }

    fn contents(&mut self, first: u8, any: usize, blank: usize, new_line: bool) {
        use State::*;
        if new_line {
            return self.go(1, LineStart);
        }
        let start = self.state == Start;
        if blank > 0 {
            let space = &self.rest().as_bytes()[..blank];
            let deep = blank >= 4 || space[0] == b'\t' || space[blank - 1] == b'\t';
            if start && deep && (self.after_code || self.breaks >= 2) {
                self.state = Indented;
                self.after_code = true;
            } else if !start {
                self.state = Contents;
            }
            self.at += blank;
            return;
        }
        if start && matches!(first, b'`' | b'~') {
            let fence = self.run(|b| b == first);
            let line = self.run(|b| !matches!(b, b'\n' | b'\r'));
            let ends = self.at + line < self.text.len();
            if fence >= 3 && ends && !(first == b'`' && self.rest()[fence..line].contains('`')) {
                self.after_code = true;
                self.fence = (first, fence);
                return self.go(line, BlockLineStart);
            }
        }
        if self.state != LineStart && first == b'`' {
            let ticks = self.run(|b| b == b'`');
            self.fence = (b'`', ticks);
            return self.go(ticks, Span);
        }
        self.after_code = false;
        if start && first == b'@' {
            let name = java_name_length(&self.rest()[1..]);
            if name > 0 {
                let tag = self.rest()[1..=name].to_ascii_lowercase();
                self.parts.push((self.at..self.at + 1 + name, Part::Tag));
                return self.go(1 + name, if WITH_NAME.contains(&tag.as_str()) { Tag } else { TagText });
            }
        }
        if first == b'\\' && self.rest().as_bytes().get(1).is_some_and(|b| b.is_ascii_punctuation()) {
            return self.go(2, Contents);
        }
        let link = self.code_link();
        // `[a](b)` and `[a][b]` are Markdown's.
        if link > 0 && self.rest()[link..].starts_with(|c| c != '(' && c != '[') {
            self.parts.push((self.at..self.at + link, Part::Link));
            return self.go(link, Contents);
        }
        self.go(any, Contents);
    }

    /// The length of the `[a.b]` here.
    fn code_link(&self) -> usize {
        if !self.rest().starts_with('[') {
            return 0;
        }
        let name = self.qualified(1);
        if name > 0 && self.rest()[1 + name..].starts_with(']') { name + 2 } else { 0 }
    }

    /// The length of the name `from` bytes on, maybe with nothing after its
    /// dots.
    fn qualified(&self, from: usize) -> usize {
        let text = &self.rest()[from..];
        let mut length = identifier(text);
        if length == 0 {
            return 0;
        }
        while text[length..].starts_with('.') {
            length += 1;
            length += identifier(&text[length..]);
        }
        length
    }
}

fn identifier(text: &str) -> usize {
    match text.strip_prefix('`') {
        Some(quoted) => match quoted.find(['`', '\n']) {
            Some(end) if end > 0 && quoted.as_bytes()[end] == b'`' => end + 2,
            _ => 0,
        },
        // `$` too.
        None => java_name_length(text),
    }
}

fn java_name_length(text: &str) -> usize {
    text.char_indices()
        .find(|(i, c)| !(*c == '_' || *c == '$' || c.is_alphabetic() || (*i > 0 && c.is_ascii_digit())))
        .map_or(text.len(), |(i, _)| i)
}
