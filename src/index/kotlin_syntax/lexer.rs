//! Kotlin's tokens, as `Kotlin.flex` makes them: white space and comments
//! too, and a string in its parts.

use std::sync::LazyLock;

use regex::Regex;

/// A token's type. The soft keywords (from `File` on) come out as `Ident`:
/// the parser takes them for one where it looks for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum T {
    WhiteSpace, LineComment, BlockComment, DocComment, Shebang,
    Bad, Ident, FieldIdent, Integer, Float, Character,
    /// `$$` before a string.
    Prefix,
    OpenQuote, ClosingQuote, StringPart, Escape, ShortTemplate, LongTemplate, LongTemplateEnd,
    /// Where a string that isn't closed ends, without a width.
    Dangling,
    LBracket, RBracket, LBrace, RBrace, LPar, RPar, Dot, PlusPlus, MinusMinus, Mul, Plus, Minus, Excl, Div, Perc,
    Lt, Gt, LtEq, GtEq, EqEqEq, ExclEqEqEq, EqEq, ExclEq, ExclExcl, AndAnd, And, OrOr, SafeAccess, Elvis, Quest,
    ColonColon, Colon, Semicolon, DoubleSemicolon, Range, RangeUntil, Eq, MulEq, DivEq, PercEq, PlusEq, MinusEq,
    NotIn, NotIs, AsSafe, Comma, Hash, At, Reserved, Arrow, DoubleArrow,
    Package, As, TypeAlias, Class, Interface, This, Super, Val, Var, Fun, For, Null, True, False, Is, In, Throw,
    Return, Break, Continue, Object, If, Else, While, Do, Try, When, TypeOf,
    /// Not a token: a set with it has every token on a new line, `;` and
    /// the end.
    LineEnd,
    File, Import, Where, By, Get, Set, Contract, Catch, Finally, Dynamic, Constructor, Init, Field, Property,
    Receiver, Param, SetParam, Delegate, Context, All,
    Abstract, Enum, Open, Inner, Override, Private, Public, Internal, Protected, Out, Final, Vararg, Reified,
    Companion, Sealed, LateInit, Data, Value, Inline, NoInline, TailRec, External, Annotation, CrossInline, Const,
    Operator, Infix, Suspend, Expect, Actual,
}

impl T {
    pub fn is_soft(self) -> bool {
        self as u8 >= T::File as u8
    }

    pub fn is_hard(self) -> bool {
        (T::Package as u8..T::LineEnd as u8).contains(&(self as u8))
    }

    pub fn is_blank(self) -> bool {
        self as u8 <= T::Shebang as u8
    }
}

pub struct Token {
    pub kind: T,
    /// The soft keyword it reads as, `Ident` for none.
    pub soft: T,
    /// Whether a line ends in the white space before it.
    pub newline: bool,
    pub start: usize,
    pub end: usize,
    /// Of a `{`, the token after its `}`; 0 without one.
    pub after: usize,
}

/// What the lexer is in.
enum State {
    /// A `${…}`, with how many `{` are open in it.
    Template(usize),
    /// A string, raw or not, with how many `$` start a template.
    Text(bool, usize),
    /// After a "`" on its own.
    Backtick,
}

pub fn tokens(text: &str) -> Vec<Token> {
    let mut lexer = Lexer { text, bytes: text.as_bytes(), at: 0, tokens: Vec::with_capacity(text.len() / 4), states: Vec::new() };
    while lexer.at < text.len() {
        match lexer.states.last() {
            Some(State::Text(raw, dollars)) => lexer.string_part(*raw, *dollars),
            _ => lexer.token(),
        }
    }
    let mut tokens = lexer.tokens;
    let (mut newline, mut open) = (false, Vec::new());
    for at in 0..tokens.len() {
        let token = &mut tokens[at];
        match token.kind {
            T::WhiteSpace => newline |= text[token.start..token.end].contains('\n'),
            kind if kind.is_blank() => {}
            kind => {
                token.newline = std::mem::take(&mut newline);
                match kind {
                    T::LBrace => open.push(at),
                    T::RBrace => if let Some(open) = open.pop() { tokens[open].after = at + 1 },
                    _ => {}
                }
            }
        }
    }
    tokens
}

struct Lexer<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    tokens: Vec<Token>,
    states: Vec<State>,
}

impl Lexer<'_> {
    fn push(&mut self, kind: T, len: usize) {
        let (start, end) = (self.at, self.at + len);
        let soft = if kind == T::Ident { soft_keyword(&self.text[start..end]) } else { T::Ident };
        self.tokens.push(Token { kind, soft, newline: false, start, end, after: 0 });
        self.at = end;
    }

    fn byte(&self, n: usize) -> u8 {
        self.bytes.get(self.at + n).copied().unwrap_or(0)
    }

    /// How many bytes from `n` on are like that.
    fn run(&self, n: usize, like: impl Fn(u8) -> bool) -> usize {
        self.bytes[(self.at + n).min(self.bytes.len())..].iter().take_while(|b| like(**b)).count()
    }

    /// The length of the name `n` bytes on, 0 for none.
    fn name(&self, n: usize) -> usize {
        let rest = &self.text[(self.at + n).min(self.text.len())..];
        if let Some(quoted) = rest.strip_prefix('`') {
            return match quoted.find(['`', '\n']) {
                Some(end) if end > 0 && quoted.as_bytes()[end] == b'`' => end + 2,
                _ => 0,
            };
        }
        if !rest.starts_with(|c: char| c == '_' || letter(c)) {
            return 0;
        }
        rest.find(|c: char| !is_name_part(c)).unwrap_or(rest.len())
    }

    fn token(&mut self) {
        let (b, next) = (self.byte(0), self.byte(1));
        match b {
            b' ' | b'\n' | b'\t' | b'\x0c' | b'\r' => {
                self.push(T::WhiteSpace, self.run(0, |b| matches!(b, b' ' | b'\n' | b'\t' | b'\x0c' | b'\r')));
            }
            b'/' if next == b'/' => self.push(T::LineComment, self.run(0, |b| b != b'\n')),
            b'/' if next == b'*' => self.comment(),
            b'#' if next == b'!' && self.at == 0 => self.push(T::Shebang, self.run(0, |b| b != b'\n')),
            b'0'..=b'9' => self.number(),
            b'.' if next.is_ascii_digit() => self.number(),
            b'\'' => self.character(),
            b'"' => self.open_string(1),
            b'$' => {
                let dollars = self.run(0, |b| b == b'$');
                let name = if dollars == 1 { self.name(1) } else { 0 };
                if self.byte(dollars) == b'"' {
                    self.push(T::Prefix, dollars);
                    self.open_string(dollars);
                } else if name > 0 {
                    self.push(T::FieldIdent, 1 + name);
                } else {
                    self.push(T::Bad, 1);
                }
            }
            b'{' => {
                if let Some(State::Template(open)) = self.states.last_mut() {
                    *open += 1;
                }
                self.push(T::LBrace, 1);
            }
            b'}' => match self.states.last_mut() {
                Some(State::Template(0)) => {
                    self.states.pop();
                    self.push(T::LongTemplateEnd, 1);
                }
                state => {
                    if let Some(State::Template(open)) = state {
                        *open -= 1;
                    }
                    self.push(T::RBrace, 1);
                }
            },
            _ => self.name_or_symbol(),
        }
    }

    fn name_or_symbol(&mut self) {
        let len = self.name(0);
        if len > 0 {
            let kind = hard_keyword(&self.text[self.at..self.at + len]);
            return match kind {
                Some(T::As) if self.byte(2) == b'?' => self.push(T::AsSafe, 3),
                kind => self.push(kind.unwrap_or(T::Ident), len),
            };
        }
        let rest = &self.text[self.at..];
        // `!in` and `!is`, but not `!inside`.
        let word_ends = !rest.chars().nth(3).is_some_and(is_name_part);
        let symbol = SYMBOLS.iter().find(|(symbol, kind)| {
            rest.starts_with(symbol) && (word_ends || !matches!(kind, T::NotIn | T::NotIs))
        });
        match symbol {
            Some((symbol, kind)) => self.push(*kind, symbol.len()),
            None => {
                if rest.starts_with('`') {
                    self.states.push(State::Backtick);
                }
                self.push(T::Bad, rest.chars().next().map_or(1, char::len_utf8));
            }
        }
    }

    /// `/* … */`, others in it too.
    fn comment(&mut self) {
        let rest = &self.bytes[self.at..];
        let doc = rest.starts_with(b"/**") && !rest.starts_with(b"/**/");
        let (mut at, mut depth) = (if doc { 3 } else { 2 }, 1);
        while at < rest.len() && depth > 0 {
            match &rest[at..(at + 2).min(rest.len())] {
                b"/*" => (at, depth) = (at + 2, depth + 1),
                b"*/" => (at, depth) = (at + 2, depth - 1),
                _ => at += 1,
            }
        }
        self.push(if doc { T::DocComment } else { T::BlockComment }, at);
    }

    fn number(&mut self) {
        let digit = |b: u8| b.is_ascii_digit() || b == b'_';
        let suffix = |at: usize| {
            let unsigned = at + usize::from(matches!(self.byte(at), b'u' | b'U'));
            unsigned + usize::from(matches!(self.byte(unsigned), b'l' | b'L'))
        };
        if self.byte(0) == b'0' && matches!(self.byte(1), b'x' | b'X') {
            return self.push(T::Integer, suffix(2 + self.run(2, |b| b.is_ascii_hexdigit() || b == b'_')));
        }
        if self.byte(0) == b'0' && matches!(self.byte(1), b'b' | b'B') {
            return self.push(T::Integer, suffix(2 + self.run(2, digit)));
        }
        let whole = self.run(0, digit);
        let mut end = whole;
        if self.byte(end) == b'.' && self.byte(end + 1).is_ascii_digit() {
            end += 1 + self.run(end + 1, digit);
        }
        if matches!(self.byte(end), b'e' | b'E') {
            end += 1 + usize::from(matches!(self.byte(end + 1), b'+' | b'-'));
            end += self.run(end, digit);
        }
        if matches!(self.byte(end), b'f' | b'F') {
            end += 1;
        }
        if end > whole { self.push(T::Float, end) } else { self.push(T::Integer, suffix(whole)) }
    }

    /// `'…'`, to the line's end when it isn't closed.
    fn character(&mut self) {
        let mut at = 1;
        loop {
            match self.byte(at) {
                0 if self.at + at >= self.bytes.len() => break,
                b'\n' => break,
                b'\'' => {
                    at += 1;
                    break;
                }
                b'\\' if matches!(self.byte(at + 1), 0 | b'\n') => {
                    at += 1;
                    break;
                }
                b'\\' => at += 1 + self.char_len(at + 1),
                _ => at += 1,
            }
        }
        self.push(T::Character, at);
    }

    fn char_len(&self, n: usize) -> usize {
        self.text[self.at + n..].chars().next().map_or(0, char::len_utf8)
    }

    fn open_string(&mut self, dollars: usize) {
        let raw = self.bytes[self.at..].starts_with(b"\"\"\"");
        self.states.push(State::Text(raw, dollars));
        self.push(T::OpenQuote, if raw { 3 } else { 1 });
    }

    fn string_part(&mut self, raw: bool, dollars: usize) {
        match self.byte(0) {
            b'"' => {
                let quotes = self.run(0, |b| b == b'"');
                match (raw, quotes) {
                    (false, _) => {
                        self.states.pop();
                        self.push(T::ClosingQuote, 1);
                    }
                    (true, 3) => {
                        self.states.pop();
                        self.push(T::ClosingQuote, 3);
                    }
                    // The last three close it.
                    (true, more) => self.push(T::StringPart, if more > 3 { more - 3 } else { more }),
                }
            }
            b'\n' if !raw => {
                self.states.pop();
                self.push(T::Dangling, 0);
            }
            b'\\' if !raw => match self.byte(1) {
                0 | b'\n' => self.push(T::Bad, 1),
                b'u' if self.run(2, |b| b.is_ascii_hexdigit()) >= 4 => self.push(T::Escape, 6),
                _ => self.push(T::Escape, 1 + self.char_len(1)),
            },
            b'$' => {
                let found = self.run(0, |b| b == b'$');
                let (long, name) = (self.byte(found) == b'{', self.name(found));
                if found != dollars || !(long || name > 0) {
                    // Those before the template's own are text.
                    let text = if found > dollars && (long || name > 0) { found - dollars } else { found };
                    self.push(T::StringPart, text);
                } else if long {
                    self.push(T::LongTemplate, found + 1);
                    self.states.push(State::Template(0));
                } else {
                    self.push(T::ShortTemplate, found);
                    let this = &self.text[self.at..self.at + name] == "this";
                    self.push(if this { T::This } else { T::Ident }, name);
                }
            }
            b'\n' | b'\\' => self.push(T::StringPart, 1),
            _ => {
                let special = |b: u8| matches!(b, b'"' | b'$' | b'\n' | b'\\');
                self.push(T::StringPart, self.run(0, |b| !special(b)));
            }
        }
    }
}

fn is_name_part(c: char) -> bool {
    c == '_' || c.is_ascii_digit() || letter(c) || !c.is_ascii() && c.is_numeric() && one_of(c, &DIGIT)
}

/// Longer ones first.
const SYMBOLS: &[(&str, T)] = &[
    ("...", T::Reserved), ("===", T::EqEqEq), ("!==", T::ExclEqEqEq), ("!in", T::NotIn), ("!is", T::NotIs),
    ("..<", T::RangeUntil), ("++", T::PlusPlus), ("--", T::MinusMinus), ("<=", T::LtEq), (">=", T::GtEq),
    ("==", T::EqEq), ("!=", T::ExclEq), ("&&", T::AndAnd), ("||", T::OrOr), ("*=", T::MulEq), ("/=", T::DivEq),
    ("%=", T::PercEq), ("+=", T::PlusEq), ("-=", T::MinusEq), ("->", T::Arrow), ("=>", T::DoubleArrow),
    ("..", T::Range), ("::", T::ColonColon), (";;", T::DoubleSemicolon), ("&", T::And), ("[", T::LBracket),
    ("]", T::RBracket), ("(", T::LPar), (")", T::RPar), (".", T::Dot), ("*", T::Mul), ("+", T::Plus),
    ("-", T::Minus), ("!", T::Excl), ("/", T::Div), ("%", T::Perc), ("<", T::Lt), (">", T::Gt), ("?", T::Quest),
    (":", T::Colon), (";", T::Semicolon), ("=", T::Eq), (",", T::Comma), ("#", T::Hash), ("@", T::At),
];

pub fn hard_keyword(word: &str) -> Option<T> {
    Some(match word {
        "package" => T::Package,
        "as" => T::As,
        "typealias" => T::TypeAlias,
        "class" => T::Class,
        "interface" => T::Interface,
        "this" => T::This,
        "super" => T::Super,
        "val" => T::Val,
        "var" => T::Var,
        "fun" => T::Fun,
        "for" => T::For,
        "null" => T::Null,
        "true" => T::True,
        "false" => T::False,
        "is" => T::Is,
        "in" => T::In,
        "throw" => T::Throw,
        "return" => T::Return,
        "break" => T::Break,
        "continue" => T::Continue,
        "object" => T::Object,
        "if" => T::If,
        "else" => T::Else,
        "while" => T::While,
        "do" => T::Do,
        "try" => T::Try,
        "when" => T::When,
        "typeof" => T::TypeOf,
        _ => return None,
    })
}

fn soft_keyword(word: &str) -> T {
    match word {
        "file" => T::File,
        "import" => T::Import,
        "where" => T::Where,
        "by" => T::By,
        "get" => T::Get,
        "set" => T::Set,
        "contract" => T::Contract,
        "catch" => T::Catch,
        "finally" => T::Finally,
        "dynamic" => T::Dynamic,
        "constructor" => T::Constructor,
        "init" => T::Init,
        "field" => T::Field,
        "property" => T::Property,
        "receiver" => T::Receiver,
        "param" => T::Param,
        "setparam" => T::SetParam,
        "delegate" => T::Delegate,
        "context" => T::Context,
        "all" => T::All,
        "abstract" => T::Abstract,
        "enum" => T::Enum,
        "open" => T::Open,
        "inner" => T::Inner,
        "override" => T::Override,
        "private" => T::Private,
        "public" => T::Public,
        "internal" => T::Internal,
        "protected" => T::Protected,
        "out" => T::Out,
        "final" => T::Final,
        "vararg" => T::Vararg,
        "reified" => T::Reified,
        "companion" => T::Companion,
        "sealed" => T::Sealed,
        "lateinit" => T::LateInit,
        "data" => T::Data,
        "value" => T::Value,
        "inline" => T::Inline,
        "noinline" => T::NoInline,
        "tailrec" => T::TailRec,
        "external" => T::External,
        "annotation" => T::Annotation,
        "crossinline" => T::CrossInline,
        "const" => T::Const,
        "operator" => T::Operator,
        "infix" => T::Infix,
        "suspend" => T::Suspend,
        "expect" => T::Expect,
        "actual" => T::Actual,
        _ => T::Ident,
    }
}

static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{L}$").unwrap());
static DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Nd}$").unwrap());

/// Not a vowel sign of an Indian script and the like, which `is_alphabetic`
/// also takes for one.
fn letter(c: char) -> bool {
    c.is_ascii_alphabetic() || !c.is_ascii() && c.is_alphabetic() && one_of(c, &LETTER)
}

fn one_of(c: char, of: &Regex) -> bool {
    of.is_match(c.encode_utf8(&mut [0; 4]))
}
