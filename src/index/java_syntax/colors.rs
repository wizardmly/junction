//! The colors IntelliJ gives Java: its lexer's (`JavaFileHighlighter`,
//! `StringLiteralLexer`) and those of the names (see [`super::names`]).

use std::ops::Range;

use super::javadoc::{self, Part};
use super::lexer::{T, Token};
use super::names::{KEYWORD, Style};
use super::parse;

/// The colored parts of `text`, by where they start; one inside another is
/// over it.
pub fn colors(text: &str) -> Vec<(Range<usize>, Style)> {
    let (tokens, styled) = parse(text).0.named();
    let mut out = Vec::with_capacity(tokens.len() / 2);
    let mut end = 0;
    for token in &tokens {
        comments(text, end..token.start, &mut out);
        end = token.end;
        lexical(text, token, &mut out);
    }
    comments(text, end..text.len(), &mut out);
    out.extend(styled.into_iter().map(|(part, style)| (tokens[part.start].start..tokens[part.end - 1].end, style)));
    out.sort_by_key(|(range, _)| (range.start, std::cmp::Reverse(range.end)));
    out
}

fn lexical(text: &str, token: &Token, out: &mut Vec<(Range<usize>, Style)>) {
    let range = token.start..token.end;
    match token.kind {
        T::Var | T::When => out.push((range, KEYWORD)),
        T::Int => out.push((range, "number")),
        T::Literal | T::Str => match text.as_bytes()[token.start] {
            b'"' | b'\'' => {
                out.push((range.clone(), "string"));
                escapes(text, range, out);
            }
            b'0'..=b'9' | b'.' => out.push((range, "number")),
            _ => out.push((range, KEYWORD)),
        },
        kind if kind.is_keyword() => out.push((range, KEYWORD)),
        _ => {}
    }
}

/// The escapes of a string, a character or a text block that mean something.
fn escapes(text: &str, literal: Range<usize>, out: &mut Vec<(Range<usize>, Style)>) {
    let b = &text.as_bytes()[..literal.end];
    let block = text[literal.clone()].starts_with("\"\"\"");
    let mut at = literal.start;
    while at < b.len() {
        if b[at] != b'\\' {
            at += 1;
            continue;
        }
        let length = match b.get(at + 1) {
            Some(b'b' | b't' | b'n' | b'f' | b'r' | b's' | b'"' | b'\'' | b'\\') => 2,
            Some(b'\n') if block => 2,
            Some(first @ b'0'..=b'7') => {
                let most = if *first <= b'3' { 3 } else { 2 };
                1 + b[at + 1..].iter().take(most).take_while(|c| matches!(c, b'0'..=b'7')).count()
            }
            Some(b'u') => {
                let letters = b[at + 1..].iter().take_while(|c| **c == b'u').count();
                let digits = b[at + 1 + letters..].iter().take(4).take_while(|c| c.is_ascii_hexdigit()).count();
                if digits == 4 { 1 + letters + 4 } else { 0 }
            }
            _ => 0,
        };
        if length > 0 {
            out.push((at..at + length, "string.escape"));
        }
        // Not into the character after the `\`.
        at += length.max(1);
        while !text.is_char_boundary(at) {
            at += 1;
        }
    }
}

/// The comments between two tokens.
fn comments(text: &str, gap: Range<usize>, out: &mut Vec<(Range<usize>, Style)>) {
    let mut at = gap.start;
    while at < gap.end {
        let rest = &text[at..gap.end];
        let length = if rest.starts_with("/*") {
            rest[2..].find("*/").map_or(rest.len(), |n| n + 4)
        } else if rest.starts_with("//") || rest.starts_with('#') {
            rest.find(['\n', '\r']).unwrap_or(rest.len())
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let comment = at..at + length;
        if length > 4 && rest.starts_with("/**") {
            out.push((comment.clone(), "comment.doc"));
            out.extend(javadoc::parts(&text[comment]).into_iter().map(|(part, what)| {
                let style = match what {
                    Part::Tag => "comment.doc.tag",
                    Part::Value => "comment.doc.link",
                    Part::Reference => "comment.doc.reference",
                    Part::Markup => "comment.doc.markup",
                };
                (at + part.start..at + part.end, style)
            }));
        } else {
            out.push((comment, "comment"));
        }
        at += length;
    }
}
