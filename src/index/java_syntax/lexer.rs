//! Java's tokens, as IntelliJ's lexer (`JavaLexer`) splits them: without
//! white space and comments, and with every `>` on its own.

/// A token's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub(super) enum T {
    Ident, Int, Str,
    /// Any other literal: `1L`, `'a'`, `true`, a text block.
    Literal,
    /// What no Java token starts with.
    Bad,
    // Words that are keywords where the parser says so.
    Var, Sealed, When,
    // Modifiers.
    Public, Protected, Private, Static, Abstract, Final, Native, Synchronized, Strictfp, Transient, Volatile, Default,
    // Primitive types.
    Boolean, Byte, Char, Double, Float, IntType, Long, Short, Void,
    // The other keywords.
    Assert, Break, Case, Catch, Class, Const, Continue, Do, Else, Enum, Extends, Finally, For, Goto, If, Implements, Import,
    Instanceof, Interface, New, Package, Return, Super, Switch, This, Throw, Throws, Try, While,
    LParen, RParen, LBrace, RBrace, LBracket, RBracket, Semicolon, Comma, Dot, Ellipsis, At, DoubleColon, Colon, Arrow,
    Eq, EqEq, Ne, OrOr, AndAnd, PlusPlus, MinusMinus, Lt, Le, LtLt, LtLtEq, Gt, And, AndEq, Or, OrEq, Xor, XorEq,
    Plus, PlusEq, Minus, MinusEq, Star, StarEq, Slash, SlashEq, Percent, PercentEq, Not, Tilde, Quest,
    // Several `Gt` tokens that are one operator.
    Ge, GtGt, GtGtEq, GtGtGt, GtGtGtEq,
}

impl T {
    pub fn is_modifier(self) -> bool {
        use T::*;
        matches!(self, Public | Protected | Private | Static | Abstract | Final | Native | Synchronized | Strictfp | Transient | Volatile | Default | Sealed)
    }

    pub fn is_primitive(self) -> bool {
        use T::*;
        matches!(self, Boolean | Byte | Char | Double | Float | IntType | Long | Short | Void)
    }

    /// `class`, `interface`, `enum`.
    pub fn is_class(self) -> bool {
        matches!(self, T::Class | T::Interface | T::Enum)
    }

    pub fn is_keyword(self) -> bool {
        use T::*;
        self.is_modifier() && self != Sealed
            || self.is_primitive()
            || self.is_class()
            || matches!(
                self,
                Assert | Break | Case | Catch | Const | Continue | Do | Else | Extends | Finally | For | Goto | If | Implements | Import | Instanceof | New | Package | Return | Super | Switch
                    | This | Throw | Throws | Try | While
            )
    }

    pub fn is_literal(self) -> bool {
        matches!(self, T::Int | T::Str | T::Literal)
    }
}

fn keyword(word: &str) -> T {
    use T::*;
    match word {
        "true" | "false" | "null" => Literal,
        "public" => Public,
        "protected" => Protected,
        "private" => Private,
        "static" => Static,
        "abstract" => Abstract,
        "final" => Final,
        "native" => Native,
        "synchronized" => Synchronized,
        "strictfp" => Strictfp,
        "transient" => Transient,
        "volatile" => Volatile,
        "default" => Default,
        "boolean" => Boolean,
        "byte" => Byte,
        "char" => Char,
        "double" => Double,
        "float" => Float,
        "int" => IntType,
        "long" => Long,
        "short" => Short,
        "void" => Void,
        "assert" => Assert,
        "break" => Break,
        "case" => Case,
        "catch" => Catch,
        "class" => Class,
        "const" => Const,
        "continue" => Continue,
        "do" => Do,
        "else" => Else,
        "enum" => Enum,
        "extends" => Extends,
        "finally" => Finally,
        "for" => For,
        "goto" => Goto,
        "if" => If,
        "implements" => Implements,
        "import" => Import,
        "instanceof" => Instanceof,
        "interface" => Interface,
        "new" => New,
        "package" => Package,
        "return" => Return,
        "super" => Super,
        "switch" => Switch,
        "this" => This,
        "throw" => Throw,
        "throws" => Throws,
        "try" => Try,
        "while" => While,
        _ => Ident,
    }
}

/// The operators, longer ones before those they start with.
const OPERATORS: &[(&str, T)] = &[
    ("<<=", T::LtLtEq),
    ("...", T::Ellipsis),
    ("==", T::EqEq),
    ("!=", T::Ne),
    ("||", T::OrOr),
    ("&&", T::AndAnd),
    ("++", T::PlusPlus),
    ("--", T::MinusMinus),
    ("<=", T::Le),
    ("<<", T::LtLt),
    ("&=", T::AndEq),
    ("|=", T::OrEq),
    ("^=", T::XorEq),
    ("+=", T::PlusEq),
    ("-=", T::MinusEq),
    ("*=", T::StarEq),
    ("/=", T::SlashEq),
    ("%=", T::PercentEq),
    ("->", T::Arrow),
    ("::", T::DoubleColon),
    ("(", T::LParen),
    (")", T::RParen),
    ("{", T::LBrace),
    ("}", T::RBrace),
    ("[", T::LBracket),
    ("]", T::RBracket),
    (";", T::Semicolon),
    (",", T::Comma),
    (".", T::Dot),
    ("@", T::At),
    (":", T::Colon),
    ("=", T::Eq),
    ("<", T::Lt),
    (">", T::Gt),
    ("&", T::And),
    ("|", T::Or),
    ("^", T::Xor),
    ("+", T::Plus),
    ("-", T::Minus),
    ("*", T::Star),
    ("/", T::Slash),
    ("%", T::Percent),
    ("!", T::Not),
    ("~", T::Tilde),
    ("?", T::Quest),
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Token {
    pub kind: T,
    pub start: usize,
    pub end: usize,
}

/// A literal or a comment that isn't closed.
pub(super) struct Unclosed {
    pub start: usize,
    pub end: usize,
    pub message: &'static str,
}

pub(super) fn tokens(text: &str) -> (Vec<Token>, Vec<Unclosed>) {
    let b = text.as_bytes();
    let (mut out, mut unclosed) = (Vec::with_capacity(b.len() / 5), Vec::new());
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let kind = match b[i] {
            b' ' | b'\t' | b'\n' | b'\r' | 0x0c => {
                i += 1;
                continue;
            }
            // Allowed at the end of the file.
            0x1a if i + 1 == b.len() => break,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = line_end(b, i);
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = match text[i + 2..].find("*/") {
                    Some(n) => i + 2 + n + 2,
                    None => {
                        unclosed.push(Unclosed { start, end: b.len(), message: "Unclosed comment" });
                        b.len()
                    }
                };
                continue;
            }
            b'#' if i == 0 && b.get(1) == Some(&b'!') => {
                i = line_end(b, i);
                continue;
            }
            b'"' if text[i..].starts_with("\"\"\"") => {
                let end = literal_end(b, i + 3, b"\"\"\"");
                if end.is_none() {
                    unclosed.push(Unclosed { start, end: b.len(), message: "Unclosed text block" });
                }
                i = end.unwrap_or(b.len());
                T::Literal
            }
            quote @ (b'"' | b'\'') => {
                let end = literal_end(b, i + 1, &b[i..i + 1]);
                i = end.unwrap_or_else(|| line_end(b, i));
                if end.is_none() {
                    let message = if quote == b'"' { "Line end not allowed in string literals" } else { "Unclosed character literal" };
                    unclosed.push(Unclosed { start, end: i, message });
                }
                if quote == b'"' { T::Str } else { T::Literal }
            }
            c if c.is_ascii_digit() || c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit) => {
                let (end, int) = number(b, i);
                i = end;
                if int { T::Int } else { T::Literal }
            }
            c if c.is_ascii_alphabetic() || matches!(c, b'_' | b'$') || c >= 0x80 => {
                let word = text[i..].find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$'))).map_or(b.len(), |n| i + n);
                if word == i {
                    i += text[i..].chars().next().map_or(1, char::len_utf8);
                    T::Bad
                } else {
                    i = word;
                    keyword(&text[start..word])
                }
            }
            _ => match OPERATORS.iter().find(|(op, _)| b[i..].starts_with(op.as_bytes())) {
                Some((op, kind)) => {
                    i += op.len();
                    *kind
                }
                None => {
                    i += 1;
                    T::Bad
                }
            },
        };
        out.push(Token { kind, start, end: i });
    }
    (out, unclosed)
}

fn line_end(b: &[u8], from: usize) -> usize {
    b[from..].iter().position(|c| matches!(c, b'\n' | b'\r')).map_or(b.len(), |n| from + n)
}

/// Past the closing quotes. A string or a character ends with its line.
fn literal_end(b: &[u8], from: usize, quotes: &[u8]) -> Option<usize> {
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'\n' | b'\r' if quotes.len() == 1 => return None,
            _ if b[i..].starts_with(quotes) => return Some(i + quotes.len()),
            _ => {}
        }
        i += 1;
    }
    None
}

/// The number's end, and whether it is an `int`.
fn number(b: &[u8], start: usize) -> (usize, bool) {
    let mut i = start;
    let run = |mut i: usize, hex: bool| {
        while b.get(i).is_some_and(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() } || *c == b'_') {
            i += 1;
        }
        i
    };
    let exponent = |i: usize, letters: [u8; 2]| {
        if !b.get(i).is_some_and(|c| letters.contains(c)) {
            return None;
        }
        Some(run(i + 1 + b.get(i + 1).is_some_and(|c| matches!(c, b'+' | b'-')) as usize, false))
    };
    let mut int = true;
    let prefix = b.get(i + 1).filter(|_| b[i] == b'0').map(u8::to_ascii_lowercase);
    match prefix {
        Some(b'x') => {
            i = run(i + 2, true);
            // Only with an exponent is it a floating point number.
            let fraction = if b.get(i) == Some(&b'.') { run(i + 1, true) } else { i };
            if let Some(end) = exponent(fraction, [b'p', b'P']) {
                (i, int) = (end, false);
            }
        }
        Some(b'b') => i = run(i + 2, false),
        _ => {
            i = run(i, false);
            if b.get(i) == Some(&b'.') {
                (i, int) = (run(i + 1, false), false);
            }
            if let Some(end) = exponent(i, [b'e', b'E']) {
                (i, int) = (end, false);
            }
        }
    }
    let floating = !int || !matches!(prefix, Some(b'x' | b'b'));
    match b.get(i).map(u8::to_ascii_lowercase) {
        Some(b'l') if int => (i + 1, false),
        Some(b'f' | b'd') if floating => (i + 1, false),
        _ => (i, int),
    }
}
