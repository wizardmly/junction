//! What the names in a file refer to, as far as the file itself tells: the
//! parser notes the variables, parameters and type parameters it comes by,
//! where they stop being known, and the names in expressions and types.
//! What isn't one of those takes the project's declarations
//! ([`super::super::kotlin_reference_colors`]).

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::colors::{BOLD, CALL, FUNCTION};
use super::lexer::{T, Token};
use super::{CodeKind, Parsed, parse};

/// How a name is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Used {
    /// `a`, called or not.
    Name,
    /// `….a`.
    Member,
    /// `… a …`.
    Infix,
    /// `…::a`.
    Reference,
    /// The first name of a type.
    Type,
    /// The names after it.
    TypeMember,
    Import,
}

/// A name that something outside its own scopes declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub range: Range<usize>,
    pub used: Used,
    pub called: bool,
}

/// About the next token, a name, or about what was noted up to there.
#[derive(Clone, Copy, Debug)]
pub(super) enum Note {
    Local { mutable: bool },
    Parameter,
    /// A parameter of a class that is a property, too.
    Property,
    TypeParameter,
    Import,
    Use(Used),
    /// The function from this token on is a local one.
    LocalFunction(usize),
    /// The variables since this token are known from here on only.
    LocalsFrom(usize),
    /// What was declared since this token is known up to here.
    ScopeEnd(usize),
    /// So it is, at the end of a function or accessor.
    Function(usize),
    /// The parameters since this token that are properties are only that from
    /// here on.
    ClassHeader(usize),
    /// And of a class, whose parameters its functions don't know.
    Class(usize),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Declared {
    Local { mutable: bool },
    Parameter,
    ClassParameter,
    Property,
    TypeParameter,
    Function,
    /// A variable whose value is a composable function, where it is called.
    Composable,
}

struct Declaration {
    /// Its token.
    name: usize,
    what: Declared,
    scope: Range<usize>,
}

/// What a file's names are: the tokens of those declared in a scope around
/// them, and the rest.
pub(super) struct Names {
    pub known: HashMap<usize, Declared>,
    pub references: Vec<(usize, Used, bool)>,
}

/// The names in a Kotlin file, a `.kts` one with `script`, that take the
/// project's declarations to be told, in order.
pub fn references(text: &str, script: bool) -> Vec<Reference> {
    let parsed = parse(text, if script { CodeKind::Script } else { CodeKind::File });
    let names = names(text, &parsed);
    let reference = |(token, used, called): (usize, Used, bool)| {
        let token = &parsed.tokens[token];
        Reference { range: token.start..token.end, used, called }
    };
    names.references.into_iter().map(reference).collect()
}

/// Whether the name typed from `start` to `end` is a type's: in `val a: Lis`.
pub fn in_type(text: &str, script: bool, start: usize, end: usize) -> bool {
    // The whole file is parsed to answer: not where no type can start.
    if !type_may_start(&text[..start]) {
        return false;
    }
    // A declaration's name, unless what follows makes it a receiver.
    let declares = text[..start].trim_end().rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next();
    if matches!(declares, Some("val" | "var" | "fun")) && !text[end..].starts_with(['.', '?', '<']) {
        return false;
    }
    // No type parameter's name, nor a keyword.
    let named = format!("{}{}Rulezzz{}", &text[..start], &text[start..end], &text[end..]);
    references(&named, script).iter().any(|r| r.range.start == start && r.used == Used::Type)
}

/// Whether `code` ends inside a call's or a value parameter list's
/// parentheses, where no type follows a `,`. False when that takes more than
/// the brackets to tell.
fn in_value_parentheses(code: &str) -> bool {
    let mut depth = 0usize;
    for (at, c) in code.char_indices().rev() {
        match c {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '(' => return !type_may_start(&code[..at]),
            '[' | '{' => return false,
            // Type arguments, or a string or a comment with brackets in it.
            '<' | '"' | '\'' => return false,
            '/' if code[..at].ends_with(['/', '*']) => return false,
            _ => {}
        }
    }
    false
}

/// Whether what's before a name leaves it room to be a type's: not after a
/// brace, a `;` or a word (a statement starts there), unless that word is
/// one a type follows, or an annotation's.
fn type_may_start(before: &str) -> bool {
    let code = before.trim_end();
    let Some(last) = code.chars().next_back() else { return true };
    // A comment's last word says nothing.
    if code.rsplit('\n').next().is_some_and(|line| line.contains("//")) && before[code.len()..].contains('\n') {
        return true;
    }
    if matches!(last, '{' | '}' | ';') {
        return false;
    }
    let named = |c: char| c.is_alphanumeric() || c == '_';
    if !named(last) {
        return match last {
            // Only a type alias writes a type after `=`.
            '=' => code.rsplit(['{', '}', ';']).next().is_some_and(|statement| statement.contains("typealias")),
            '+' | '-' | '*' | '%' | '!' | '^' | '"' | '\'' => false,
            // `*/` ends a comment.
            '/' => code.ends_with("*/"),
            '[' => code.ends_with("@["),
            '|' => !code.ends_with("||"),
            '&' => !code.ends_with("&&"),
            // A function type's `(`, not a call's or a declaration's.
            '(' => type_may_start(&code[..code.len() - 1]),
            // A new statement on the next line.
            ')' | ']' => !before[code.len()..].contains('\n'),
            ',' => !in_value_parentheses(code),
            _ => true,
        };
    }
    let word = &code[code.trim_end_matches(named).len()..];
    let annotated = code.trim_end_matches(|c| named(c) || c == '.' || c == ':').ends_with('@');
    annotated || matches!(word, "as" | "is" | "fun" | "val" | "var" | "in" | "out" | "where" | "suspend")
}

pub(super) fn names(text: &str, parsed: &Parsed) -> Names {
    let Parsed { tokens, styled, notes, .. } = parsed;
    let word = |token: usize| text[tokens[token].start..tokens[token].end].trim_matches('`');
    let of_style = |wanted: &str| -> HashSet<usize> {
        styled.iter().filter(|(_, style)| *style == wanted).map(|(range, _)| range.start).collect()
    };
    let (called, bold, functions) = (of_style(CALL), of_style(BOLD), of_style(FUNCTION));
    let ends = block_ends(tokens);

    let (mut declarations, mut bodies, mut uses) = (Vec::<Declaration>::new(), Vec::new(), Vec::new());
    for notes in notes {
        let first = declarations.len();
        for &(at, note) in notes {
            let mut declare = |name: usize, what| {
                declarations.push(Declaration { name, what, scope: name..ends.get(name).copied().unwrap_or(tokens.len()) });
            };
            match note {
                Note::Local { mutable } => declare(at, Declared::Local { mutable }),
                Note::Parameter => declare(at, Declared::Parameter),
                Note::Property => declare(at, Declared::Property),
                Note::ClassHeader(start) => {
                    for property in since(&mut declarations[first..], start) {
                        if property.what == Declared::Property {
                            property.scope.end = property.scope.end.min(at);
                        }
                    }
                }
                Note::TypeParameter => declare(at, Declared::TypeParameter),
                Note::LocalFunction(start) => {
                    if let Some(name) = (start..at).find(|token| functions.contains(token)) {
                        declare(name, Declared::Function);
                    }
                }
                Note::Import => uses.push((at, Used::Import)),
                // A selector is an expression's first name, too.
                Note::Use(_) if uses.last().is_some_and(|(last, _)| *last == at) => {}
                Note::Use(used) => uses.push((at, used)),
                Note::LocalsFrom(start) => {
                    for local in since(&mut declarations[first..], start) {
                        if matches!(local.what, Declared::Local { .. }) && local.scope.end > at {
                            local.scope.start = at;
                        }
                    }
                }
                Note::ScopeEnd(start) | Note::Function(start) | Note::Class(start) => {
                    for declaration in since(&mut declarations[first..], start) {
                        if declaration.scope.end < at {
                            continue;
                        }
                        declaration.scope.end = at;
                        if matches!(note, Note::Class(_)) && declaration.what == Declared::Parameter {
                            declaration.what = Declared::ClassParameter;
                        }
                    }
                    if matches!(note, Note::Function(_)) {
                        bodies.push(start..at);
                    }
                }
            }
        }
    }
    uses.sort_by_key(|(token, _)| *token);

    let mut by_name = HashMap::<&str, Vec<&Declaration>>::new();
    for declaration in &declarations {
        by_name.entry(word(declaration.name)).or_default().push(declaration);
    }
    let find = |token: usize, used: Used| {
        let known = by_name.get(word(token))?.iter().filter(|d| d.scope.contains(&token) && d.name != token);
        let fits = known.filter(|d| match (used, d.what) {
            (Used::Name, Declared::ClassParameter) => {
                !bodies.iter().any(|body| body.start > d.name && body.contains(&token))
            }
            (Used::Name, _) => true,
            // `scope.content()`: a function with a receiver, in a variable.
            (Used::Member, Declared::Local { .. } | Declared::Parameter) => called.contains(&token) && takes_receiver(&text[tokens[d.name].end..]),
            (Used::Reference, what) => what == Declared::Function,
            (Used::Type, what) => what == Declared::TypeParameter,
            _ => false,
        });
        let found = fits.max_by_key(|d| d.name)?;
        let variable = matches!(found.what, Declared::Local { .. } | Declared::Parameter | Declared::ClassParameter | Declared::Property);
        let composable = variable && called.contains(&token) && is_composable_type(&text[tokens[found.name].end..]);
        Some(if composable { Declared::Composable } else { found.what })
    };
    let (mut known, mut references) = (HashMap::new(), Vec::new());
    for (token, used) in uses {
        if let Some(what) = find(token, used) {
            known.insert(token, what);
        } else if !(used == Used::Name && bold.contains(&token)) {
            references.push((token, used, called.contains(&token)));
        }
    }
    Names { known, references }
}

/// Whether a variable's type, after its name, is a composable function's:
/// `: @Composable () -> Unit`, `: (@Composable () -> Unit)?`.
pub fn is_composable_type(after_name: &str) -> bool {
    let Some(ty) = after_name.trim_start().strip_prefix(':') else { return false };
    ty.trim_start().trim_start_matches('(').trim_start().starts_with("@Composable")
}

/// Whether that type is a function's with a receiver: `: Scope.() -> Unit`.
fn takes_receiver(after_name: &str) -> bool {
    static TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*:[\s(]*(?:@[\w.]+\s+)*(?:suspend\s+)?[\w.<>?*]+\.\(").unwrap());
    TYPE.is_match(after_name)
}

/// Those whose name comes after the token `start`; one after another, but
/// for a local function's.
fn since(declarations: &mut [Declaration], start: usize) -> impl Iterator<Item = &mut Declaration> {
    declarations.iter_mut().rev().take_while(move |d| d.name >= start)
}

/// For each token, the one that closes the block it is in.
fn block_ends(tokens: &[Token]) -> Vec<usize> {
    let mut ends = vec![tokens.len(); tokens.len()];
    let mut open = vec![tokens.len()];
    for (at, token) in tokens.iter().enumerate().rev() {
        match token.kind {
            T::RBrace => {
                ends[at] = at;
                open.push(at);
                continue;
            }
            T::LBrace if open.len() > 1 => {
                open.pop();
            }
            _ => {}
        }
        ends[at] = *open.last().unwrap_or(&tokens.len());
    }
    ends
}
