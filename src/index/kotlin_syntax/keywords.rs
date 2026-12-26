//! The keywords Kotlin's completion offers where a word is being typed, as
//! IntelliJ picks them (`KeywordCompletion` of its K2 plugin): each is put
//! there and the text before it parsed, to see that the parser takes it for
//! that keyword; then where it is says whether a modifier or a word that
//! needs a loop, a function or a class fits.

use super::lexer::{T, Token, tokens};
use super::{CodeKind, parse};

/// Each with the token it is read as, and what may follow it in one pick.
const KEYWORDS: &[(&str, T, &[&str])] = &[
    ("abstract", T::Abstract, &[]),
    ("annotation", T::Annotation, &["class"]),
    ("as", T::As, &[]),
    ("break", T::Break, &[]),
    ("by", T::By, &[]),
    ("catch", T::Catch, &[]),
    ("class", T::Class, &[]),
    ("companion", T::Companion, &["object"]),
    ("const", T::Const, &["val"]),
    ("constructor", T::Constructor, &[]),
    ("continue", T::Continue, &[]),
    ("crossinline", T::CrossInline, &[]),
    ("data", T::Data, &["class", "object"]),
    ("delegate", T::Delegate, &[]),
    ("do", T::Do, &[]),
    ("else", T::Else, &[]),
    ("enum", T::Enum, &["class"]),
    ("external", T::External, &[]),
    ("false", T::False, &[]),
    ("field", T::Field, &[]),
    ("file", T::File, &[]),
    ("final", T::Final, &[]),
    ("finally", T::Finally, &[]),
    ("for", T::For, &[]),
    ("fun", T::Fun, &[]),
    ("get", T::Get, &[]),
    ("if", T::If, &[]),
    ("import", T::Import, &[]),
    ("in", T::In, &[]),
    ("infix", T::Infix, &[]),
    ("init", T::Init, &[]),
    ("inline", T::Inline, &[]),
    ("inner", T::Inner, &[]),
    ("interface", T::Interface, &[]),
    ("internal", T::Internal, &[]),
    ("is", T::Is, &[]),
    ("lateinit", T::LateInit, &["var"]),
    ("noinline", T::NoInline, &[]),
    ("null", T::Null, &[]),
    ("object", T::Object, &[]),
    ("open", T::Open, &[]),
    ("operator", T::Operator, &[]),
    ("out", T::Out, &[]),
    ("override", T::Override, &[]),
    ("package", T::Package, &[]),
    ("param", T::Param, &[]),
    ("private", T::Private, &[]),
    ("property", T::Property, &[]),
    ("protected", T::Protected, &[]),
    ("public", T::Public, &[]),
    ("receiver", T::Receiver, &[]),
    ("reified", T::Reified, &[]),
    ("return", T::Return, &[]),
    ("sealed", T::Sealed, &["class", "interface", "fun"]),
    ("set", T::Set, &[]),
    ("setparam", T::SetParam, &[]),
    ("super", T::Super, &[]),
    ("suspend", T::Suspend, &["fun"]),
    ("tailrec", T::TailRec, &[]),
    ("this", T::This, &[]),
    ("throw", T::Throw, &[]),
    ("true", T::True, &[]),
    ("try", T::Try, &[]),
    ("typealias", T::TypeAlias, &[]),
    ("val", T::Val, &[]),
    ("value", T::Value, &[]),
    ("var", T::Var, &[]),
    ("vararg", T::Vararg, &[]),
    ("when", T::When, &[]),
    ("where", T::Where, &[]),
    ("while", T::While, &[]),
];

/// What a bracket around the caret is of.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Around {
    /// A class's body; `object`s' and interfaces' too.
    Class { kind: Class, companion: bool },
    /// A function's, an accessor's or a constructor's body.
    Function { extension: bool, accessor: bool },
    /// `for`, `while` or `do`.
    Loop,
    /// A `when`'s branches.
    When,
    /// Any other block.
    Block,
    Lambda,
    /// The parameters of a function or a secondary constructor.
    Parameters,
    /// Those of a primary constructor.
    ClassParameters,
    /// An annotation's arguments.
    Annotation,
    /// Any other parentheses or brackets.
    Other,
    /// A class's or a function's type parameters.
    TypeParameters,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Class {
    Plain,
    Interface,
    Annotation,
    /// `entries`: before the `;` that ends an enum's.
    Enum { entries: bool },
    Object,
    /// `object : Type {}`.
    Literal,
}

/// Whether a declaration starts at `at`, where no value is used: at the top
/// of a file or in a class's body. Only keywords are listed there.
pub fn declares(text: &str, at: usize) -> bool {
    let before = reduced(&text[..at]);
    let lexed = tokens(&before);
    let code: Vec<&Token> = lexed.iter().filter(|t| !t.kind.is_blank()).collect();
    let around = around(&before, &code);
    if !matches!(around.last(), None | Some(Around::Class { .. })) {
        return false;
    }
    let place = Place::of(&before, &code, &around);
    // Nor what an `if` or an `else` of a property's value takes.
    let branch = match code.last().map(|t| t.kind) {
        Some(T::Else) => true,
        Some(T::RPar) => {
            let mut depth = 0usize;
            let open = code.iter().rposition(|t| {
                depth = match t.kind {
                    T::RPar => depth + 1,
                    T::LPar => depth.saturating_sub(1),
                    _ => depth,
                };
                t.kind == T::LPar && depth == 0
            });
            open.is_some_and(|i| i > 0 && code[i - 1].kind == T::If)
        }
        _ => false,
    };
    place.start && !place.use_site && !branch
}

/// The keywords that fit at `at`, where the word `prefix` starts, of those
/// `wanted` says match it.
pub fn keywords(text: &str, script: bool, at: usize, caret: usize, wanted: &dyn Fn(&str) -> bool) -> Vec<&'static str> {
    let kind = if script { CodeKind::Script } else { CodeKind::File };
    let before = reduced(&text[..at]);
    let lexed = tokens(&before);
    let code: Vec<&Token> = lexed.iter().filter(|t| !t.kind.is_blank()).collect();
    let around = around(&before, &code);
    let inner = around.last().copied();
    // An enum's entries are names.
    if matches!(inner, Some(Around::Class { kind: Class::Enum { entries: true }, .. })) {
        return Vec::new();
    }
    // `constructor(): ` calls another.
    if code.len() > 2 && code.last().is_some_and(|t| t.kind == T::Colon) && code[code.len() - 2].kind == T::RPar && matches!(inner, Some(Around::Class { .. })) && head(&code, code.len() - 1).iter().any(|&j| &before[code[j].start..code[j].end] == "constructor") {
        return ["super", "this"].into_iter().filter(|w| wanted(w)).collect();
    }
    let place = Place::of(&before, &code, &around);
    // Before the imports, only what may stand there.
    let after = text[caret..].lines().skip(1).map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//"));
    let header = around.is_empty() && after.is_some_and(|l| l.starts_with("import ")) && before.lines().all(|l| l.trim().is_empty() || ["package ", "import ", "@file:", "//"].iter().any(|h| l.trim_start().starts_with(h)));
    let next = text[caret..].trim_start_matches([' ', '\t']);
    let context = after_imports(&before);
    let mut found = Vec::new();
    for &(word, token, follows) in KEYWORDS {
        if header && !matches!(word, "import" | "package" | "as" | "file") {
            continue;
        }
        if inner == Some(Around::Annotation) && !matches!(word, "if" | "else" | "true" | "false" | "when") {
            continue;
        }
        // A pick of two words, where the second isn't written yet.
        let written: &[&str] = if follows.is_empty() || follows.iter().any(|f| next.starts_with(f)) || word == "suspend" && place.in_type { &[] } else { follows };
        let picks: Vec<&'static str> = match written {
            [] => vec![word],
            _ => written.iter().filter_map(|second| compound(word, second)).collect(),
        };
        let picks: Vec<&'static str> = picks.into_iter().filter(|p| wanted(p)).collect();
        // Nor `sealed` before what can't be.
        if word == "sealed" && INCOMPATIBLE_WITH_SEALED.iter().any(|w| next.strip_prefix(w).is_some_and(|r| r.starts_with(' '))) {
            continue;
        }
        if picks.is_empty() || !fits(word, token, &around, &place) || !parsed(context, word, token, kind) {
            continue;
        }
        found.extend(picks.into_iter().filter(|p| *p != "companion object" || matches!(inner, Some(Around::Class { .. }))));
    }
    found
}

/// What is right before the caret.
struct Place<'a> {
    /// A declaration or a statement may start there.
    start: bool,
    /// A type is written there.
    in_type: bool,
    /// After `@`.
    use_site: bool,
    /// The modifiers already written for what comes.
    modifiers: Vec<&'a str>,
    /// The declaration before is a property.
    after_property: bool,
    /// `when (`.
    subject: bool,
    last: Option<T>,
    /// On the caret's line.
    same_line: bool,
}

impl<'a> Place<'a> {
    fn of(before: &'a str, code: &[&Token], around: &[Around]) -> Place<'a> {
        let word = |t: &Token| &before[t.start..t.end];
        let last = code.last().map(|t| t.kind);
        let same_line = code.last().is_some_and(|t| !before[t.end..].contains('\n'));
        let modifiers: Vec<&str> = code.iter().rev().map(|t| word(t)).take_while(|w| KEYWORDS.iter().any(|(k, ..)| k == w && MODIFIERS.contains(k))).collect();
        let head = &code[..code.len() - modifiers.len()];
        let start = match head.last().map(|t| t.kind) {
            None | Some(T::LBrace | T::RBrace | T::Semicolon | T::Arrow) => true,
            Some(T::LPar | T::Comma) => around.last() == Some(&Around::ClassParameters),
            Some(T::Eq | T::Dot | T::Plus | T::Minus | T::Mul | T::Div | T::AndAnd | T::OrOr | T::Elvis | T::EqEq | T::ExclEq | T::Colon) => false,
            _ => !same_line || head.last().is_some_and(|t| !before[t.end..].is_empty() && matches!(t.kind, T::RPar)),
        };
        // After a `:`, or the `<` of type arguments, which has no space before it.
        let generic = |i: usize| code[i].kind == T::Lt && i > 0 && code[i - 1].kind == T::Ident && code[i - 1].end == code[i].start;
        let in_type = last == Some(T::Colon) && !(code.len() > 1 && word(code[code.len() - 2]) == "file") || around.last() != Some(&Around::TypeParameters) && code.len().checked_sub(1).is_some_and(generic);
        let subject = last == Some(T::LPar) && code.len() > 1 && code[code.len() - 2].kind == T::When;
        let mut depth = 0usize;
        let mut after_property = false;
        for t in code.iter().rev() {
            match t.kind {
                T::RPar | T::RBrace | T::RBracket => depth += 1,
                T::LPar | T::LBrace | T::LBracket if depth > 0 => depth -= 1,
                T::LPar | T::LBrace | T::LBracket => break,
                T::Val | T::Var if depth == 0 => {
                    after_property = true;
                    break;
                }
                T::Fun | T::Class | T::Interface | T::Object if depth == 0 => break,
                _ => {}
            }
        }
        Place { start, in_type, use_site: last == Some(T::At), modifiers, after_property, subject, last, same_line }
    }
}

const INCOMPATIBLE_WITH_SEALED: &[&str] = &["sealed", "annotation", "data", "enum", "open", "inner", "abstract"];

const MODIFIERS: &[&str] = &[
    "abstract", "annotation", "const", "crossinline", "data", "enum", "external", "final", "infix", "inline", "inner", "internal", "lateinit", "noinline", "open",
    "operator", "out", "override", "private", "protected", "public", "reified", "sealed", "suspend", "tailrec", "value", "vararg",
];

fn compound(first: &str, second: &str) -> Option<&'static str> {
    const PAIRS: &[&str] = &["annotation class", "companion object", "const val", "data class", "data object", "enum class", "lateinit var", "sealed class", "sealed interface", "suspend fun"];
    PAIRS.iter().find(|p| p.split_once(' ') == Some((first, second))).copied()
}

/// Whether the parser takes `word`, put after `before`, for its keyword.
fn parsed(before: &str, word: &str, token: T, kind: CodeKind) -> bool {
    let applied: &[&str] = match token {
        T::Suspend => &["suspend () -> Unit>", "suspend X"],
        _ if before.ends_with('@') => &[":X Y.Z"],
        _ => &[" X"],
    };
    applied.iter().any(|applied| {
        let applied = if applied.starts_with(word) { (*applied).to_owned() } else { format!("{word}{applied}") };
        let code = format!("{before}{applied}");
        let found = parse(&code, kind);
        // `!in` and `!is` are one token.
        let Some(index) = found.tokens.iter().position(|t| t.start <= before.len() && before.len() < t.end) else { return false };
        let read = found.kinds[index];
        let is = read == token || matches!((read, token), (T::NotIn, T::In) | (T::NotIs, T::Is));
        // Nothing may be wrong with it, nor right before it.
        let previous = found.tokens[..index].iter().rfind(|t| !t.kind.is_blank()).map_or(before.len(), |t| t.start);
        let end = before.len() + word.len();
        let previous = previous.min(found.tokens[index].start);
        is && found.errors.is_some_and(|errors| !errors.iter().any(|e| e.range.start >= previous && e.range.start < end))
    })
}

/// Whether what is `around` the caret lets `word` mean something there.
fn fits(word: &str, token: T, around: &[Around], place: &Place) -> bool {
    let inner = around.last().copied();
    let top = inner.is_none();
    let class = match inner {
        Some(Around::Class { kind, .. }) => Some(kind),
        _ => None,
    };
    let member = class.is_some();
    let (interface, annotation) = (class == Some(Class::Interface), class == Some(Class::Annotation));
    let object = matches!(class, Some(Class::Object | Class::Literal));
    let primary = inner == Some(Around::ClassParameters);
    let parameters = primary || inner == Some(Around::Parameters);
    let accessor = around.iter().any(|a| matches!(a, Around::Function { accessor: true, .. }));
    // Up to the function or class it is in.
    let own = || around.iter().rev().take_while(|a| !matches!(a, Around::Class { .. } | Around::Function { .. }));
    if place.modifiers.contains(&word) {
        return false;
    }
    if place.in_type && !place.use_site {
        return matches!(token, T::Suspend) || matches!(token, T::In | T::Out) && place.last == Some(T::Lt);
    }
    match token {
        // Use-site targets are written after `@` only.
        T::File | T::Property | T::Receiver | T::Param | T::SetParam => place.use_site,
        T::Field => place.use_site || accessor,
        T::Get | T::Set => place.use_site || place.after_property && (top || member),
        T::Abstract | T::Open | T::Final => (top || member || primary) && !(token == T::Final && interface),
        T::Sealed if place.modifiers.iter().any(|m| INCOMPATIBLE_WITH_SEALED.contains(m)) => false,
        T::Sealed | T::Data | T::Enum | T::Annotation | T::Value | T::External | T::Inline | T::Infix | T::Operator | T::TailRec => top || member,
        T::Suspend => top || member,
        T::LateInit => top || member || primary,
        T::Public => top || member || primary,
        T::Private => top || member && !annotation || primary,
        T::Internal => top || member && !annotation && !interface || primary,
        T::Protected => class == Some(Class::Plain) || matches!(class, Some(Class::Enum { .. })) || primary,
        T::Override => member && !annotation || primary,
        T::Inner => class == Some(Class::Plain) || matches!(class, Some(Class::Enum { .. })),
        T::Const => top || class == Some(Class::Object),
        T::Companion => member && !object,
        T::Init => member,
        T::Constructor => member && !object || top && !place.start,
        T::Vararg | T::NoInline | T::CrossInline => parameters,
        T::Reified => inner == Some(Around::TypeParameters),
        T::Out => inner == Some(Around::TypeParameters) || place.last == Some(T::Lt),
        T::In => {
            let operand = matches!(place.last, Some(T::Ident | T::RPar | T::RBracket | T::Integer | T::ClosingQuote | T::This | T::Excl)) && place.same_line;
            operand || matches!(place.last, Some(T::Lt)) || inner == Some(Around::TypeParameters) || inner == Some(Around::When) && place.start
        }
        T::Val | T::Var => inner != Some(Around::Parameters) && (place.start && !(primary && token == T::Var && place.subject) || place.subject && token == T::Val),
        T::This => around.iter().any(|a| matches!(a, Around::Class { .. } | Around::Function { extension: true, .. } | Around::Lambda)),
        T::Super => around.iter().any(|a| matches!(a, Around::Class { .. })),
        T::Return => around.iter().any(|a| matches!(a, Around::Function { .. })),
        T::Break | T::Continue => own().any(|a| *a == Around::Loop),
        _ => true,
    }
}

/// `before` without what is in its closed blocks, which is nothing to what
/// follows them, and without comments.
fn reduced(before: &str) -> String {
    let mut out = String::with_capacity(before.len().min(8192));
    let mut open = Vec::new();
    for t in tokens(before) {
        let word = &before[t.start..t.end];
        match t.kind {
            T::LineComment | T::BlockComment | T::DocComment => {
                if word.contains('\n') {
                    out.push('\n');
                }
                continue;
            }
            T::RBrace => {
                if let Some(start) = open.pop() {
                    let lines = out[start..].contains('\n');
                    out.truncate(start);
                    if lines {
                        out.push('\n');
                    }
                }
            }
            _ => {}
        }
        out.push_str(word);
        if t.kind == T::LBrace {
            open.push(out.len());
        }
    }
    out
}

/// `before` without its imports once something follows them: they say
/// nothing about the code, and are much of a file to parse for each word.
fn after_imports(before: &str) -> &str {
    let mut at = 0;
    let mut end = 0;
    for line in before.split_inclusive('\n') {
        at += line.len();
        if line.starts_with("import ") {
            end = at;
        }
    }
    if before[end..].trim().is_empty() { before } else { &before[end..] }
}

/// What the brackets still open at the end are of, the outermost first.
fn around(text: &str, code: &[&Token]) -> Vec<Around> {
    let word = |i: usize| &text[code[i].start..code[i].end];
    let mut open: Vec<Around> = Vec::new();
    for (i, t) in code.iter().enumerate() {
        match t.kind {
            T::LBrace => {
                // An enum entry's body.
                let entry = matches!(open.last(), Some(Around::Class { kind: Class::Enum { entries: true }, .. }));
                open.push(if entry { Around::Class { kind: Class::Plain, companion: false } } else { brace(code, &word, i) });
            }
            T::LongTemplate => open.push(Around::Other),
            T::LPar => open.push(parenthesis(code, &word, i)),
            T::LBracket => open.push(Around::Other),
            T::Lt if generic(code, &word, i) => open.push(Around::TypeParameters),
            T::Gt => {
                if open.last() == Some(&Around::TypeParameters) {
                    open.pop();
                }
            }
            T::Semicolon => {
                if let Some(Around::Class { kind: Class::Enum { entries }, .. }) = open.last_mut() {
                    *entries = false;
                }
            }
            T::RBrace | T::RPar | T::RBracket | T::LongTemplateEnd => while open.pop() == Some(Around::TypeParameters) {},
            _ => {}
        }
    }
    // A loop's body without braces.
    let statement = code.iter().enumerate().rev().take_while(|(_, t)| !matches!(t.kind, T::LBrace | T::RBrace | T::Semicolon)).find(|(_, t)| matches!(t.kind, T::For | T::While));
    if statement.is_some_and(|(i, _)| text[code[i].start..].trim_end().lines().count() <= 1) && code.last().is_some_and(|t| t.kind == T::RPar) {
        open.push(Around::Loop);
    }
    open
}

/// Whether the `<` at `i` opens a class's or a function's type parameters.
fn generic<'a>(code: &[&Token], word: &dyn Fn(usize) -> &'a str, i: usize) -> bool {
    i > 0 && (code[i - 1].kind == T::Fun || i > 1 && matches!(code[i - 2].kind, T::Class | T::Interface) && !word(i - 1).is_empty())
}

/// The tokens of the declaration or statement the bracket at `i` ends,
/// backwards, over brackets that are closed.
fn head(code: &[&Token], i: usize) -> Vec<usize> {
    let (mut out, mut depth, mut declared) = (Vec::new(), 0usize, false);
    for j in (0..i).rev() {
        // Before the declaration's keyword: its modifiers.
        if declared && !(code[j].kind == T::Ident || code[j].kind.is_soft()) {
            break;
        }
        match code[j].kind {
            T::RPar | T::RBracket => depth += 1,
            T::LPar | T::LBracket if depth > 0 => depth -= 1,
            T::LPar | T::LBracket | T::LBrace | T::RBrace | T::Semicolon | T::Eq if depth == 0 => break,
            _ if depth == 0 => {
                out.push(j);
                if matches!(code[j].kind, T::Val | T::Var | T::If | T::For | T::While | T::Do | T::When | T::Try | T::Else) {
                    break;
                }
                declared |= matches!(code[j].kind, T::Fun | T::Class | T::Interface);
            }
            _ => {}
        }
    }
    out
}

fn brace<'a>(code: &[&Token], word: &dyn Fn(usize) -> &'a str, i: usize) -> Around {
    let head = head(code, i);
    let has = |kind: T| head.iter().any(|&j| code[j].kind == kind);
    let soft = |name: &str| head.iter().any(|&j| word(j) == name);
    if has(T::Class) || has(T::Interface) || has(T::Object) {
        let object = head.iter().find(|&&j| code[j].kind == T::Object);
        let kind = match object {
            // Without a name, and not a companion.
            Some(&j) if code[j + 1].kind != T::Ident && !(j > 0 && word(j - 1) == "companion") => Class::Literal,
            Some(_) => Class::Object,
            None if soft("annotation") => Class::Annotation,
            None if soft("enum") => Class::Enum { entries: true },
            None if has(T::Interface) => Class::Interface,
            None => Class::Plain,
        };
        return Around::Class { kind, companion: soft("companion") };
    }
    if has(T::Fun) {
        // `fun Type.name()`: a `.` before the parameters.
        let name = head.iter().take_while(|&&j| code[j].kind != T::Fun);
        return Around::Function { extension: name.into_iter().any(|&j| code[j].kind == T::Dot), accessor: false };
    }
    if has(T::For) || has(T::While) || has(T::Do) {
        return Around::Loop;
    }
    if has(T::When) {
        return Around::When;
    }
    if has(T::If) || has(T::Else) || has(T::Try) || soft("catch") || soft("finally") {
        return Around::Block;
    }
    if soft("get") || soft("set") {
        return Around::Function { extension: false, accessor: true };
    }
    if soft("constructor") || soft("init") {
        return Around::Function { extension: false, accessor: false };
    }
    Around::Lambda
}

fn parenthesis<'a>(code: &[&Token], word: &dyn Fn(usize) -> &'a str, i: usize) -> Around {
    let head = head(code, i);
    let annotation = i > 1 && code[i - 1].kind == T::Ident && (code[i - 2].kind == T::At || i > 3 && code[i - 2].kind == T::Colon && code[i - 4].kind == T::At);
    if annotation {
        return Around::Annotation;
    }
    let has = |kind: T| head.iter().any(|&j| code[j].kind == kind);
    let constructor = head.first().is_some_and(|&j| word(j) == "constructor");
    if has(T::Fun) {
        return Around::Parameters;
    }
    if has(T::Class) && !head.iter().any(|&j| code[j].kind == T::Colon) {
        return Around::ClassParameters;
    }
    if constructor {
        return Around::Parameters;
    }
    Around::Other
}

#[cfg(test)]
mod tests {
    /// The keywords at `|`, matching what is written before it; in the
    /// cases of IntelliJ's `completion/testData/keywords`.
    fn at(code: &str) -> Vec<&'static str> {
        let caret = code.find('|').unwrap();
        let text = code.replacen('|', "", 1);
        let start = text[..caret].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len();
        let prefix = &text[start..caret];
        super::keywords(&text, false, start, caret, &|k| k.starts_with(prefix))
    }

    fn sorted(mut words: Vec<&'static str>) -> String {
        words.sort_unstable();
        words.join(", ")
    }

    #[test]
    fn a_block_takes_statements_and_expressions() {
        // No modifiers, nor `this` or `super` outside a class.
        let block = "do, false, for, fun, if, interface, null, object, return, throw, true, try, typealias, val, var, when, while";
        assert_eq!(sorted(at("fun foo() {\n    |\n}")), format!("class, {block}"));
        assert_eq!(sorted(at("fun some() {\n    if (true) {\n        |\n    } else {\n    }\n}")), format!("class, {block}"));
        let after_if = sorted(at("fun foo(p: Int) {\n    if (p > 0) {\n    }\n    |\n}"));
        assert!(after_if.contains("else"), "{after_if}");
        // What is written matches from the start.
        assert_eq!(sorted(at("fun f(): Int {\n    return fi|\n}")), "");
        assert_eq!(sorted(at("fun f() {\n    pr|\n}")), "");
    }

    #[test]
    fn an_expression_takes_no_declarations() {
        let expression = "do, false, for, fun, if, null, object, throw, true, try, when, while";
        assert_eq!(sorted(at("fun foo() = |")), expression);
        assert_eq!(sorted(at("var a : Int = |")), expression);
        assert_eq!(sorted(at("fun foo(p: Int) {\n    x()\n    val edge = a.b(|)\n}")), "do, false, for, fun, if, null, object, return, throw, true, try, when, while");
        assert!(!at("fun test() {\n    val a = 5 + v|\n}").iter().any(|k| *k == "val" || *k == "var"));
        assert_eq!(at("fun test() {\n    when (v|) {\n    }\n}"), ["val"]);
        assert_eq!(sorted(at("fun f(a: String) {\n    a !|\n}")), "in, is");
    }

    #[test]
    fn a_class_body_takes_modifiers_and_members() {
        let body = sorted(at("open class Foo {\n    |\n}"));
        for k in ["abstract", "companion object", "constructor", "data class", "enum class", "fun", "init", "inner", "lateinit var", "override", "private", "protected", "sealed interface", "suspend fun", "val"] {
            assert!(body.split(", ").any(|w| w == k), "{k}: {body}");
        }
        for k in ["if", "return", "for", "import", "vararg", "reified"] {
            assert!(!body.split(", ").any(|w| w == k), "{k}: {body}");
        }
        assert_eq!(sorted(at("open class Foo {\n    p| val foo = 1\n}")), "private, protected, public");
        assert!(at("object Test {\n    con|\n}") == ["const val"]);
        assert!(at("class C {\n    companion object {\n        constr|\n    }\n}").is_empty());
        assert!(at("enum class Test {\n    |\n}").is_empty());
        assert!(!at("annotation class Test {\n    pr|\n}").contains(&"private"));
        assert_eq!(sorted(at("class A(x: Int) {\n    constructor(): |\n}")), "super, this");
    }

    #[test]
    fn the_top_of_a_file_and_types() {
        let top = sorted(at("|"));
        for k in ["class", "data class", "fun", "import", "object", "package", "private", "typealias", "val"] {
            assert!(top.split(", ").any(|w| w == k), "{k}: {top}");
        }
        for k in ["if", "return", "override", "protected", "this"] {
            assert!(!top.split(", ").any(|w| w == k), "{k}: {top}");
        }
        assert_eq!(at("val a : |"), ["suspend"]);
        assert_eq!(at("fun foo(a: |) {}"), ["suspend"]);
        assert_eq!(at("e|class A {\n}"), ["enum", "external"]);
        assert_eq!(at("seal|class A"), ["sealed"]);
        assert_eq!(sorted(at("fun test(|) {\n}")), "crossinline, noinline, vararg");
        assert!(at("class TestSample(|)").contains(&"val"));
        assert_eq!(sorted(at("class Foo<|>")), "in, out, reified");
        assert!(!at("internal in|").contains(&"internal"));
    }

    #[test]
    fn where_a_declaration_starts() {
        let declares = |code: &str| super::declares(&code.replacen('|', "", 1), code.find('|').unwrap());
        for code in ["|", "package a\n\nimport b.C\n\n|", "class A {\n    |\n}", "class A {\n    val a = 1\n    |\n}", "class A {\n    @Inject\n    |\n}", "object O {\n    fun f() {\n    }\n\n    private |\n}"] {
            assert!(declares(code), "{code:?}");
        }
        for code in ["fun f() {\n    |\n}", "val a = |", "val a =\n    |", "class A : |", "class A(\n    |\n)", "@|", "val a = b.c(|)", "val a = if (b) c else\n    |", "val a = if (b)\n    |", "fun |", "class A {\n    val a: |\n}"] {
            assert!(!declares(code), "{code:?}");
        }
    }

    #[test]
    fn loops_and_receivers() {
        assert_eq!(at("fun f() {\n    for (x in y) {\n        bre|\n    }\n}"), ["break"]);
        assert!(at("fun f() {\n    bre|\n}").is_empty());
        assert_eq!(at("fun f() {\n    while (true) cont|\n}"), ["continue"]);
        assert_eq!(at("class A {\n    fun f() {\n        thi|\n    }\n}"), ["this"]);
        assert_eq!(at("fun String.f() {\n    thi|\n}"), ["this"]);
        assert!(at("fun f() {\n    thi|\n}").is_empty());
        assert_eq!(at("class A {\n    var a: Int = 0\n        ge|\n}"), ["get"]);
    }
}
