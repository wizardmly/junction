//! What has a color of its own in a Javadoc comment, after `_JavaDocLexer`
//! and `HtmlLexer`.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// `@param`.
    Tag,
    /// The name after it.
    Value,
    /// A class or a member in a `{@link …}`.
    Reference,
    /// `<p>`, `&lt;`.
    Markup,
}

pub(super) fn parts(text: &str) -> Vec<(Range<usize>, Part)> {
    let mut doc = Doc { text, at: "/**".len(), end: text.strip_suffix("*/").map_or(text.len(), str::len), out: Vec::new() };
    // `/***`.
    doc.at += doc.run(|c| c == '*');
    let mut line_start = true;
    // How many `{` are open in the text of a `{@code …}`.
    let mut literal: Option<usize> = None;
    while doc.at < doc.end {
        if doc.rest().starts_with(['\n', '\r']) {
            doc.at += doc.run(char::is_whitespace);
            doc.at += doc.run(|c| c == '*');
            line_start = true;
            continue;
        }
        let blank = doc.run(|c| c.is_whitespace() && !matches!(c, '\n' | '\r'));
        if blank > 0 {
            doc.at += blank;
            continue;
        }
        // Even in a `{@code …}`.
        if line_start && doc.rest().starts_with('@') {
            doc.tag(false);
            line_start = false;
            continue;
        }
        line_start = false;
        if literal.is_none() && doc.rest().starts_with("{@") {
            doc.at += 1;
            literal = doc.tag(true).then_some(0);
            continue;
        }
        let first = doc.rest().chars().next().unwrap_or(' ');
        match (first, &mut literal) {
            ('{', Some(open)) => *open += 1,
            ('}', Some(0)) => literal = None,
            ('}', Some(open)) => *open -= 1,
            ('<' | '&', _) => {
                let markup = doc.markup();
                if markup > 0 {
                    doc.found(markup, Part::Markup);
                    continue;
                }
            }
            _ => {}
        }
        doc.at += first.len_utf8();
    }
    doc.out
}

struct Doc<'a> {
    text: &'a str,
    at: usize,
    end: usize,
    out: Vec<(Range<usize>, Part)>,
}

impl<'a> Doc<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at.min(self.end)..self.end]
    }

    fn run(&self, of: impl Fn(char) -> bool) -> usize {
        self.rest().find(|c| !of(c)).unwrap_or(self.rest().len())
    }

    fn found(&mut self, length: usize, part: Part) {
        if length > 0 {
            self.out.push((self.at..self.at + length, part));
            self.at += length;
        }
    }

    /// `@name` and what it is about; whether plain text follows, up to the
    /// `}`.
    fn tag(&mut self, inline: bool) -> bool {
        let length = self.run(|c| !c.is_whitespace() && !(inline && c == '}'));
        let name = &self.rest()[..length];
        self.found(length, Part::Tag);
        let blank = self.run(char::is_whitespace);
        match name {
            "@code" | "@literal" | "@snippet" => return inline,
            _ if self.rest()[..blank].contains('\n') => {}
            "@param" => {
                self.at += blank;
                let value = if self.rest().starts_with('<') { self.run(|c| c != '>' && !c.is_whitespace()) + 1 } else { self.run(is_name) };
                self.found(value.min(self.rest().len()), Part::Value);
            }
            "@see" | "@link" | "@linkplain" | "@throws" | "@exception" | "@value" => {
                self.at += blank;
                self.reference();
            }
            _ => {}
        }
        false
    }

    /// `a.B#c(int, D)`.
    fn reference(&mut self) {
        self.found(self.run(is_name), Part::Reference);
        if !self.rest().starts_with('#') {
            return;
        }
        self.at += 1;
        self.found(self.run(is_name), Part::Reference);
        if !self.rest().starts_with('(') {
            return;
        }
        self.at += 1;
        loop {
            self.found(self.run(is_name), Part::Reference);
            let between = self.run(|c| matches!(c, ' ' | ',' | '[' | ']' | '.'));
            if between == 0 {
                return;
            }
            self.at += between;
        }
    }

    /// The length of the HTML tag or entity that is next.
    fn markup(&self) -> usize {
        let rest = self.rest();
        let line = &rest[..rest.find(['\n', '\r']).unwrap_or(rest.len())];
        if let Some(entity) = line.strip_prefix('&') {
            let name = entity.find(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).unwrap_or(entity.len());
            return if name > 0 && entity[name..].starts_with(';') { name + 2 } else { 0 };
        }
        let tag = &line[1..];
        if !tag.strip_prefix('/').unwrap_or(tag).starts_with(|c: char| c.is_ascii_alphabetic()) {
            return 0;
        }
        line.find('>').map_or(line.len(), |n| n + 1)
    }
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '.')
}
