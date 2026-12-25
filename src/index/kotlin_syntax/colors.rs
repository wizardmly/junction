//! The colors of Kotlin code that don't take knowing what a name refers to:
//! IntelliJ's `KotlinHighlighter` and the visitors it runs before resolving
//! (`BeforeResolveHighlightingVisitor`, `DeclarationHighlightingVisitor` …).
//! Called and accessed names are told apart by how they are written.

use std::ops::Range;

use super::lexer::T;
use super::names::{Declared, names};
use super::{CodeKind, Parsed, SyntaxError, kdoc, parse};

/// The theme's name of a color.
pub type Style = &'static str;

pub const BOLD: Style = "emphasis.strong";
pub const ANNOTATION: Style = "attribute";
pub const ARGUMENT: Style = "argument";
/// A called name. It has the text's color until what it refers to is known.
pub const CALL: Style = "function.call";
/// A call of a `@Composable` function.
pub const COMPOSABLE: Style = "function.composable";
pub const FUNCTION: Style = "function";
pub const LABEL: Style = "label.name";
pub const MUTABLE: Style = "variable.mutable";
pub const PROPERTY: Style = "property";
pub const ACCESS: Style = "property.access";
/// Of an object: a top-level property, an enum's entry.
pub const STATIC: Style = "constant";
pub const TYPE_PARAMETER: Style = "type.parameter";

/// The colored parts of a `.kt`; see [`colors`].
pub fn file_colors(text: &str) -> Vec<(Range<usize>, Style)> {
    colors_of(text, parse(text, CodeKind::File))
}

/// The colored parts of a `.kts`.
pub fn script_colors(text: &str) -> Vec<(Range<usize>, Style)> {
    colors_of(text, parse(text, CodeKind::Script))
}

/// The colored parts of `text`, by where they start; one inside another is
/// over it. Previews know the language, not the file's name, so whether it
/// is a script shows from the code: a `.kt` has a package or nothing but
/// declarations.
pub fn colors(text: &str) -> Vec<(Range<usize>, Style)> {
    let parsed = parse(text, CodeKind::File);
    let packaged = parsed.kinds.iter().find(|kind| !kind.is_blank()) == Some(&T::Package);
    let not_a_file = |e: &SyntaxError| e.message == "Expecting a top level declaration";
    if !packaged && parsed.errors.as_ref().is_some_and(|errors| errors.iter().any(not_a_file)) {
        let script = parse(text, CodeKind::Script);
        let count = |parsed: &Parsed| parsed.errors.as_ref().map_or(usize::MAX, Vec::len);
        if count(&script) < count(&parsed) {
            return colors_of(text, script);
        }
    }
    colors_of(text, parsed)
}

fn colors_of(text: &str, parsed: Parsed) -> Vec<(Range<usize>, Style)> {
    let known = names(text, &parsed).known;
    let Parsed { tokens, kinds, styled, .. } = parsed;

    let mut out = Vec::with_capacity(tokens.len() / 2);
    for (token, kind) in tokens.iter().zip(&kinds) {
        let range = token.start..token.end;
        let Some(style) = lexical(*kind) else { continue };
        out.push((range.clone(), style));
        if *kind == T::DocComment {
            let parts = kdoc::parts(&text[range.clone()]);
            out.extend(parts.into_iter().map(|(part, kind)| {
                let style = if kind == kdoc::Part::Tag { "comment.doc.tag" } else { "comment.doc.link" };
                (range.start + part.start..range.start + part.end, style)
            }));
        }
    }
    let styled = styled.into_iter().filter(|(_, style)| *style != CALL);
    out.extend(styled.map(|(part, style)| (tokens[part.start].start..tokens[part.end - 1].end, style)));
    out.extend(known.iter().filter_map(|(token, what)| {
        let style = match what {
            Declared::Local { mutable: true } => MUTABLE,
            Declared::Composable => COMPOSABLE,
            Declared::TypeParameter => TYPE_PARAMETER,
            _ => return None,
        };
        Some((tokens[*token].start..tokens[*token].end, style))
    }));
    out.sort_by_key(|(range, _)| (range.start, std::cmp::Reverse(range.end)));
    out
}

fn lexical(kind: T) -> Option<Style> {
    Some(match kind {
        T::LineComment | T::BlockComment | T::Shebang => "comment",
        T::DocComment => "comment.doc",
        T::Integer | T::Float => "number",
        T::OpenQuote | T::ClosingQuote | T::StringPart | T::Character => "string",
        T::Escape | T::Prefix | T::ShortTemplate | T::LongTemplate | T::LongTemplateEnd => "string.escape",
        T::NotIn | T::NotIs | T::AsSafe => "keyword",
        kind if kind.is_hard() || kind.is_soft() => "keyword",
        _ => return None,
    })
}
