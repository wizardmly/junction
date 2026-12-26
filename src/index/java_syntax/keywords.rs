//! The keywords that can be written at a place, as IntelliJ's Java
//! completion offers them (`KeywordCompletionItemProvider`): what comes
//! before the word is read as brace scopes, open parentheses and the
//! statement being written, which is all an unfinished file has.

use super::lexer::{T, Token, tokens};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Type {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    /// The file, outside every type.
    Top,
    Body(Type),
    Block { looping: bool, lambda: bool },
    Switch { expression: bool },
    /// An array initializer or an annotation's value.
    Array,
}

/// What ended right before the current statement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Closed {
    Other,
    If,
    /// A `try` block, which needs a `catch` or a `finally`.
    Try,
    Catch,
    /// A `try` with resources, which needs neither `catch` nor `finally`.
    Resources,
    Do,
}

struct Frame {
    scope: Scope,
    /// The indices of the `(` and `[` open in this scope.
    open: Vec<usize>,
    /// Where the statement or member being written starts.
    start: usize,
    closed: Closed,
    /// The statement is what a braceless `if` runs.
    conditional: bool,
    /// An enum's constants are over.
    members: bool,
}

impl Frame {
    /// The statement ends with the token at `end`.
    fn close(&mut self, closed: Closed, end: usize) {
        self.closed = if std::mem::take(&mut self.conditional) { Closed::If } else { closed };
        self.start = end + 1;
    }

    fn new(scope: Scope, start: usize) -> Frame {
        Frame { scope, open: Vec::new(), start, closed: Closed::Other, conditional: false, members: false }
    }
}

struct Source<'a> {
    text: &'a str,
    code: Vec<Token>,
}

impl Source<'_> {
    fn word(&self, i: usize) -> &str {
        &self.text[self.code[i].start..self.code[i].end]
    }

    fn kind(&self, i: usize) -> T {
        self.code[i].kind
    }

    /// The `(` of the `)` at `close`.
    fn opening(&self, close: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in (0..=close).rev() {
            match self.kind(i) {
                T::RParen => depth += 1,
                T::LParen => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// `from..to` without its annotations.
    fn plain(&self, from: usize, to: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut i = from;
        while i < to {
            if self.kind(i) != T::At || i + 1 >= to || self.kind(i + 1) == T::Interface {
                out.push(i);
                i += 1;
                continue;
            }
            // `@a.b.Name(…)`.
            i += 2;
            while i + 1 < to && self.kind(i) == T::Dot {
                i += 2;
            }
            if i < to && self.kind(i) == T::LParen {
                let mut depth = 0usize;
                while i < to {
                    match self.kind(i) {
                        T::LParen => depth += 1,
                        T::RParen => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
        out
    }

    /// The type a declaration head declares, where one does.
    fn declares(&self, head: &[usize]) -> Option<Type> {
        head.iter().enumerate().find_map(|(at, &i)| {
            if at > 0 && self.kind(head[at - 1]) == T::Dot {
                return None;
            }
            match self.kind(i) {
                T::Class => Some(Type::Class),
                T::Enum => Some(Type::Enum),
                T::Interface if at > 0 && self.kind(head[at - 1]) == T::At => Some(Type::Annotation),
                T::Interface => Some(Type::Interface),
                T::Ident if self.word(i) == "record" && head.get(at + 1).is_some_and(|&n| self.kind(n) == T::Ident) => Some(Type::Record),
                _ => None,
            }
        })
    }

    /// Whether the `(` at `open` follows `new Name<…>`.
    fn constructs(&self, open: usize) -> bool {
        let mut i = open;
        while i > 0 {
            i -= 1;
            match self.kind(i) {
                T::New => return true,
                T::Ident | T::Dot | T::Lt | T::Gt | T::Comma | T::Quest | T::Extends | T::Super | T::LBracket | T::RBracket | T::At => {}
                _ => return false,
            }
        }
        false
    }

    /// What the `{` at `at` opens, its statement starting at `from`; and
    /// whether the statement goes on after its `}`.
    fn brace(&self, at: usize, from: usize, parent: Scope) -> (Scope, bool) {
        let head = self.plain(from, at);
        let block = Scope::Block { looping: false, lambda: false };
        let last = head.last().copied();
        let previous = last.map(|i| self.kind(i));
        if previous == Some(T::RParen) {
            let open = self.opening(last.unwrap_or_default());
            let before = open.and_then(|o| o.checked_sub(1));
            match before.map(|b| self.kind(b)) {
                Some(T::For | T::While) => return (Scope::Block { looping: true, lambda: false }, false),
                Some(T::Switch) => {
                    let value = before.and_then(|b| b.checked_sub(1)).is_some_and(|i| !matches!(self.kind(i), T::LBrace | T::RBrace | T::Semicolon | T::Colon | T::RParen | T::Else));
                    return (Scope::Switch { expression: value }, value);
                }
                Some(T::If | T::Catch | T::Synchronized | T::Try) => return (block, false),
                _ if open.is_some_and(|o| self.constructs(o)) => return (Scope::Body(Type::Class), true),
                // A record's header is a type's, a method's body is code.
                _ => return (self.declares(&head).map_or(block, Scope::Body), false),
            }
        }
        if let Some(declared) = self.declares(&head) {
            return (Scope::Body(declared), false);
        }
        match previous {
            Some(T::Arrow) => (Scope::Block { looping: false, lambda: true }, !matches!(parent, Scope::Switch { expression: false })),
            Some(T::Eq | T::RBracket) => (Scope::Array, true),
            None | Some(T::LBrace | T::Comma) if parent == Scope::Array => (Scope::Array, true),
            Some(T::Do) => (Scope::Block { looping: true, lambda: false }, false),
            _ if matches!(parent, Scope::Body(Type::Enum)) => (Scope::Body(Type::Class), true),
            _ => (block, false),
        }
    }

    /// The statement or member ending with the block or `;` at `end`.
    fn ended(&self, from: usize, end: usize) -> Closed {
        let head = self.plain(from, end);
        let kinds: Vec<T> = head.iter().map(|&i| self.kind(i)).collect();
        match kinds.first() {
            Some(T::If) => Closed::If,
            Some(T::Else) if kinds.get(1) == Some(&T::If) => Closed::If,
            Some(T::Try) if kinds.get(1) == Some(&T::LParen) => Closed::Resources,
            Some(T::Try) => Closed::Try,
            Some(T::Catch) => Closed::Catch,
            Some(T::Do) => Closed::Do,
            _ => Closed::Other,
        }
    }

    /// The scopes around the end of the code.
    fn scopes(&self) -> Vec<Frame> {
        let mut frames = vec![Frame::new(Scope::Top, 0)];
        // For each open `{`: whether its statement goes on.
        let mut goes_on = Vec::new();
        for i in 0..self.code.len() {
            let Some(frame) = frames.last_mut() else { break };
            match self.kind(i) {
                T::LParen | T::LBracket => frame.open.push(i),
                T::RParen | T::RBracket => {
                    let open = frame.open.pop();
                    // After the header of `if`, `for`, `while`, its statement.
                    if frame.open.is_empty() && matches!(frame.scope, Scope::Block { .. } | Scope::Switch { .. }) {
                        let header = open.and_then(|o| o.checked_sub(1)).map(|b| self.kind(b));
                        // `while (…)` of a `do` ends with its `;`.
                        if matches!(header, Some(T::If | T::For | T::While)) && self.code.get(i + 1).is_none_or(|t| !matches!(t.kind, T::LBrace | T::Semicolon)) {
                            frame.conditional |= header == Some(T::If);
                            frame.start = i + 1;
                            frame.closed = Closed::Other;
                        }
                    }
                }
                T::LBrace => {
                    let (scope, on) = self.brace(i, frame.start, frame.scope);
                    // Inside parentheses (an annotation's `{}`), what holds
                    // them isn't over.
                    goes_on.push(on || !frame.open.is_empty());
                    frames.push(Frame::new(scope, i + 1));
                }
                T::RBrace => {
                    if frames.len() == 1 {
                        continue;
                    }
                    frames.pop();
                    let on = goes_on.pop().unwrap_or_default();
                    let Some(frame) = frames.last_mut() else { break };
                    if !on {
                        // Its head, without what the block held.
                        frame.close(self.ended(frame.start, i), i);
                    }
                }
                T::Semicolon if frame.open.is_empty() => {
                    frame.close(self.ended(frame.start, i), i);
                    frame.members |= frame.scope == Scope::Body(Type::Enum);
                }
                // A label.
                T::Colon if frame.open.is_empty() && matches!(frame.scope, Scope::Block { .. }) && i == frame.start + 1 && self.kind(frame.start) == T::Ident => frame.start = i + 1,
                T::Arrow | T::Colon if frame.open.is_empty() && matches!(frame.scope, Scope::Switch { .. }) => {
                    if matches!(self.kind(frame.start.min(i)), T::Case | T::Default) {
                        frame.start = i + 1;
                    }
                }
                _ => {}
            }
        }
        frames
    }
}

const PRIMITIVES: [&str; 8] = ["boolean", "byte", "char", "double", "float", "int", "long", "short"];
const TYPES: [&str; 4] = ["class", "interface", "enum", "record"];

/// The keywords that fit where the word starting at `at` is written, of
/// those `wanted` says match it.
pub fn keywords(text: &str, at: usize, wanted: &dyn Fn(&str) -> bool) -> Vec<&'static str> {
    let before = &text[..at];
    let source = Source { text: before, code: tokens(before).0 };
    let mut found = place(&source);
    found.retain(|k| wanted(k));
    let mut seen = std::collections::HashSet::new();
    found.retain(|k| seen.insert(*k));
    found
}

/// Whether a member or a type starts at `at`: in a type's body or outside
/// every type, past its annotations and modifiers. No value is written there.
pub fn member_start(text: &str, at: usize) -> bool {
    let before = &text[..at];
    let source = Source { text: before, code: tokens(before).0 };
    let frames = source.scopes();
    let Some(frame) = frames.last() else { return false };
    let names = frame.scope == Scope::Body(Type::Enum) && !frame.members;
    frame.open.is_empty()
        && matches!(frame.scope, Scope::Top | Scope::Body(_))
        && !names
        && source.code.last().is_none_or(|t| !matches!(t.kind, T::At | T::Import | T::Package | T::Dot))
        && source.plain(frame.start, source.code.len()).iter().all(|&i| modifier(&source, i).is_some())
}

fn place(source: &Source) -> Vec<&'static str> {
    let code = &source.code;
    let n = code.len();
    let frames = source.scopes();
    let Some(frame) = frames.last() else { return Vec::new() };
    let last = n.checked_sub(1).map(|i| source.kind(i));
    if last == Some(T::At) {
        return vec!["interface"];
    }
    if last == Some(T::Import) {
        return vec!["static"];
    }
    // `Foo::new`.
    if last == Some(T::DoubleColon) {
        return vec!["new"];
    }
    // `List<? |`.
    if last == Some(T::Quest) && n > 1 && matches!(source.kind(n - 2), T::Lt | T::Comma) {
        return vec!["extends", "super"];
    }
    if let Some(&open) = frame.open.last() {
        return parenthesized(source, frame, open);
    }
    if frame.scope == Scope::Array {
        return expression(source, frame.start);
    }
    let head = source.plain(frame.start, n);
    let modifiers: Vec<&'static str> = head.iter().map_while(|&i| modifier(source, i)).collect();
    let rest = &head[modifiers.len()..];
    match frame.scope {
        Scope::Top if rest.is_empty() => top(source, frame, &modifiers),
        Scope::Body(kind) if rest.is_empty() => {
            if kind == Type::Enum && !frame.members {
                return Vec::new();
            }
            member(&modifiers, kind == Type::Interface || kind == Type::Annotation)
        }
        Scope::Top | Scope::Body(_) => declaration(source, frame, rest),
        _ => statement(source, &frames, &modifiers, rest),
    }
}

fn modifier(source: &Source, i: usize) -> Option<&'static str> {
    let words = ["public", "protected", "private", "static", "abstract", "final", "native", "synchronized", "strictfp", "transient", "volatile", "default", "sealed"];
    let word = source.word(i);
    // `default:` and `synchronized (…)` are statements.
    let next = source.code.get(i + 1).map(|t| t.kind);
    if matches!(next, Some(T::Colon | T::Arrow | T::LParen | T::LBrace)) {
        return None;
    }
    words.into_iter().find(|w| *w == word)
}

/// Before a type of the file.
fn top(source: &Source, frame: &Frame, modifiers: &[&str]) -> Vec<&'static str> {
    let mut found = declarators(modifiers, &["public", "final", "abstract", "sealed", "non-sealed"]);
    found.extend(TYPES);
    if modifiers.is_empty() {
        // Only the package and the imports come before an import.
        let written = source.plain(0, frame.start);
        let header = written.first().is_none_or(|&i| matches!(source.kind(i), T::Import | T::Package))
            && written.windows(2).all(|w| source.kind(w[0]) != T::Semicolon || matches!(source.kind(w[1]), T::Import | T::Package));
        if frame.start == 0 {
            found.push("package");
        }
        if header {
            found.push("import");
        }
    }
    found
}

/// The `offered` modifiers that go with those `written`.
fn declarators(written: &[&str], offered: &[&'static str]) -> Vec<&'static str> {
    const ACCESS: [&str; 3] = ["public", "protected", "private"];
    let clashes = |a: &str, b: &str| {
        a == b
            || ACCESS.contains(&a) && ACCESS.contains(&b)
            || a == "abstract" && matches!(b, "final" | "native" | "synchronized" | "default")
            || a == "final" && matches!(b, "abstract" | "sealed" | "non-sealed" | "volatile")
            || a == "sealed" && b == "non-sealed"
    };
    offered.iter().copied().filter(|o| !written.iter().any(|w| clashes(o, w) || clashes(w, o))).collect()
}

/// At a member's start in a type's body.
fn member(modifiers: &[&str], interface: bool) -> Vec<&'static str> {
    let offered: &[&'static str] = if interface {
        &["public", "private", "static", "final", "abstract", "default", "sealed", "non-sealed"]
    } else {
        &["public", "protected", "private", "static", "final", "abstract", "synchronized", "transient", "volatile", "native", "sealed", "non-sealed"]
    };
    let mut found = declarators(modifiers, offered);
    let method = modifiers.iter().any(|m| matches!(*m, "synchronized" | "native" | "default"));
    let field = modifiers.iter().any(|m| matches!(*m, "transient" | "volatile"));
    if !method && !field {
        found.extend(TYPES);
    }
    found.extend(PRIMITIVES);
    if !field {
        found.push("void");
    }
    found
}

/// How many type argument lists are open at the end: a `<` right after a
/// type's name, a `.` or a modifier opens one, another compares.
fn angles(source: &Source, rest: &[usize]) -> i32 {
    let mut depth = 0;
    for (at, &i) in rest.iter().enumerate() {
        match source.kind(i) {
            T::Lt => {
                let generic = at.checked_sub(1).map(|p| rest[p]).is_none_or(|p| match source.kind(p) {
                    T::Ident => source.word(p).starts_with(char::is_uppercase) && source.code[p].end == source.code[i].start,
                    k => k == T::Dot || k.is_modifier(),
                });
                depth += i32::from(generic || depth > 0);
            }
            T::Gt if depth > 0 => depth -= 1,
            _ => {}
        }
    }
    depth
}

/// Further into a type's or a member's declaration.
fn declaration(source: &Source, frame: &Frame, rest: &[usize]) -> Vec<&'static str> {
    let Some(&end) = rest.last() else { return Vec::new() };
    let last = source.kind(end);
    if last == T::Default || rest.iter().any(|&i| source.kind(i) == T::Eq) {
        return expression(source, rest[0]);
    }
    if angles(source, rest) > 0 {
        return match last {
            T::Ident => vec!["extends"],
            // `Key<byte[]>`.
            T::Lt | T::Comma => PRIMITIVES.to_vec(),
            _ => Vec::new(),
        };
    }
    if let Some(kind) = source.declares(rest) {
        // Past the name.
        let named = rest.len() >= 2 && matches!(last, T::Ident | T::Gt | T::RParen);
        if !named || kind == Type::Record && rest.len() == 2 {
            return Vec::new();
        }
        // Not those of a type parameter's bound.
        let has = |t: T| rest.iter().enumerate().any(|(at, &i)| source.kind(i) == t && angles(source, &rest[..at]) == 0);
        let permits = rest.iter().any(|&i| source.word(i) == "permits");
        let mut found = Vec::new();
        if permits {
            return found;
        }
        if matches!(kind, Type::Class | Type::Interface) {
            if !has(T::Extends) && !has(T::Implements) {
                found.push("extends");
            }
            found.push("permits");
        }
        if matches!(kind, Type::Class | Type::Enum | Type::Record) && !has(T::Implements) {
            found.push("implements");
        }
        return found;
    }
    match frame.scope {
        // After a method's parameters; on the next line, the next member
        // may be starting.
        Scope::Body(kind) if last == T::RParen => {
            let mut found = vec![if kind == Type::Annotation { "default" } else { "throws" }];
            if source.text[source.code[end].end..].contains('\n') {
                found.extend(member(&[], kind == Type::Interface || kind == Type::Annotation));
            }
            found
        }
        // A generic method's `<T>`, then its type.
        Scope::Body(_) if last == T::Gt && rest.first().is_some_and(|&i| source.kind(i) == T::Lt) => {
            let mut found: Vec<&'static str> = PRIMITIVES.to_vec();
            found.push("void");
            found
        }
        _ => Vec::new(),
    }
}

/// Inside the `(` or `[` at `open`.
fn parenthesized(source: &Source, frame: &Frame, open: usize) -> Vec<&'static str> {
    let n = source.code.len();
    let inside = source.plain(open + 1, n);
    let last = inside.last().map(|&i| source.kind(i));
    let empty = inside.is_empty();
    if source.kind(open) == T::LBracket {
        return expression(source, open);
    }
    let before = open.checked_sub(1);
    // An annotation's arguments.
    if before.and_then(|b| b.checked_sub(1)).is_some_and(|i| source.kind(i) == T::At) {
        return vec!["true", "false"];
    }
    match before.map(|b| source.kind(b)) {
        Some(T::For) => {
            let mut depth = 0i32;
            let condition = inside.iter().any(|&i| {
                depth += match source.kind(i) {
                    T::LParen => 1,
                    T::RParen => -1,
                    _ => 0,
                };
                depth == 0 && matches!(source.kind(i), T::Semicolon | T::Colon)
            });
            return match () {
                _ if condition || inside.iter().any(|&i| source.kind(i) == T::Eq) => expression(source, open),
                _ if empty => with_primitives(&["final", "var"]),
                _ if inside.len() == 1 && source.word(inside[0]) == "final" => with_primitives(&["var"]),
                _ => Vec::new(),
            };
        }
        Some(T::Try) => {
            return match last {
                None | Some(T::Semicolon) => with_primitives(&["final", "var"]),
                Some(T::Final) => with_primitives(&["var"]),
                _ => expression(source, open),
            };
        }
        Some(T::Catch) => return if empty { vec!["final"] } else { Vec::new() },
        _ => {}
    }
    // A declaration's parameters: a name after a type in a type's body, or
    // a record's header.
    let declaration = matches!(frame.scope, Scope::Top | Scope::Body(_)) && {
        let head = source.plain(frame.start, open);
        !head.iter().any(|&i| matches!(source.kind(i), T::Eq | T::New)) && before.is_some_and(|b| matches!(source.kind(b), T::Ident | T::Gt))
    };
    if declaration {
        let record = source.declares(&source.plain(frame.start, open)) == Some(Type::Record);
        if angles(source, &inside) > 0 {
            return if matches!(last, Some(T::Lt | T::Comma)) { PRIMITIVES.to_vec() } else { Vec::new() };
        }
        return match last {
            None | Some(T::Comma) if record => PRIMITIVES.to_vec(),
            None | Some(T::Comma) => with_primitives(&["final"]),
            Some(T::Final) => PRIMITIVES.to_vec(),
            _ => Vec::new(),
        };
    }
    expression(source, open)
}

fn with_primitives(first: &[&'static str]) -> Vec<&'static str> {
    first.iter().copied().chain(PRIMITIVES).collect()
}

/// Where a value is being written, what is written of it starting at `from`.
fn expression(source: &Source, from: usize) -> Vec<&'static str> {
    let n = source.code.len();
    let Some(i) = n.checked_sub(1).filter(|&i| i >= from) else { return value() };
    let last = source.kind(i);
    let previous = i.checked_sub(1).map(|p| source.kind(p));
    match last {
        T::LParen => with_primitives(&value()),
        T::New => PRIMITIVES.to_vec(),
        T::Dot => vec!["class", "new", "this"],
        // Nothing but a value that can be negated.
        T::Not | T::Tilde | T::PlusPlus | T::MinusMinus => vec!["this", "super", "new"],
        T::Case => vec!["null"],
        T::Default => value(),
        // A value is done: only a test of what it is.
        T::Ident | T::RParen | T::RBracket | T::This => {
            let typed = last == T::Ident && matches!(previous, Some(T::Ident | T::Gt | T::RBracket | T::Instanceof | T::New | T::Final | T::Var)) || previous == Some(T::Instanceof);
            let cast = last == T::RParen && source.opening(i).is_some_and(|o| casts(source, o, i));
            match () {
                _ if cast => value(),
                _ if typed => Vec::new(),
                _ => vec!["instanceof"],
            }
        }
        T::Literal | T::Int | T::Str => vec!["instanceof"],
        k if k.is_primitive() || k.is_keyword() && !matches!(k, T::Return | T::Throw | T::Else | T::Assert) => Vec::new(),
        _ => value(),
    }
}

/// Whether the parentheses from `open` to `close` hold a type to cast to:
/// not a call's, nor a condition's.
fn casts(source: &Source, open: usize, close: usize) -> bool {
    let before = open.checked_sub(1).map(|b| source.kind(b));
    let called = matches!(before, Some(T::Ident | T::RParen | T::RBracket | T::Gt | T::If | T::While | T::For | T::Switch | T::Catch | T::Synchronized | T::This | T::Super));
    let types = (open + 1..close).all(|i| source.kind(i).is_primitive() || matches!(source.kind(i), T::Ident | T::Dot | T::Lt | T::Gt | T::Comma | T::Quest | T::LBracket | T::RBracket | T::And));
    let named = source.kind(open + 1).is_primitive() || (open + 1..close).any(|i| source.kind(i) == T::Ident && source.word(i).starts_with(char::is_uppercase));
    !called && close > open + 1 && types && named
}

fn value() -> Vec<&'static str> {
    vec!["new", "null", "true", "false", "this", "super", "switch"]
}

/// In a method's, a lambda's or a `switch`'s block.
fn statement(source: &Source, frames: &[Frame], modifiers: &[&str], rest: &[usize]) -> Vec<&'static str> {
    let Some(frame) = frames.last() else { return Vec::new() };
    let n = source.code.len();
    let switching = match frame.scope {
        Scope::Switch { expression } => Some(expression),
        _ => None,
    };
    let kinds: Vec<T> = rest.iter().map(|&i| source.kind(i)).collect();
    if switching.is_some() {
        match kinds.first() {
            Some(T::Case) => return if kinds.len() == 1 { vec!["null"] } else { vec!["when"] },
            Some(T::Default) => return Vec::new(),
            _ => {}
        }
    }
    // A switch's `->`, or `:` of an old one.
    let arrow = switching.is_some() && frame.start > 0 && n >= frame.start && source.kind(frame.start - 1) == T::Arrow;
    if switching.is_some() && rest.is_empty() && modifiers.is_empty() && source.kind(frame.start.saturating_sub(1)) == T::LBrace {
        return vec!["case", "default"];
    }
    // `else |` starts a statement.
    let kinds_after_else = if kinds.first() == Some(&T::Else) { &kinds[1..] } else { &kinds[..] };
    if !kinds_after_else.is_empty() {
        let end = *kinds_after_else.last().unwrap_or(&T::Else);
        if source.declares(rest).is_some() {
            return declaration(source, frame, rest);
        }
        // `List<String> |`, `int[] |`: the variable's name.
        let typed = rest.iter().all(|&i| matches!(source.kind(i), T::Ident | T::Dot | T::Lt | T::Gt | T::Comma | T::Quest | T::Extends | T::Super | T::LBracket | T::RBracket) || source.kind(i).is_primitive());
        if typed && angles(source, rest) == 0 && (end == T::RBracket && kinds.iter().rev().nth(1) == Some(&T::LBracket) || end == T::Gt && kinds.contains(&T::Lt)) {
            return Vec::new();
        }
        return match end {
            T::Return | T::Throw | T::Assert if kinds_after_else.len() == 1 => value(),
            _ if angles(source, rest) > 0 => match end {
                T::Lt | T::Comma => PRIMITIVES.to_vec(),
                _ => Vec::new(),
            },
            // A name at a statement's start may be a variable's type.
            T::Ident if rest.len() == 1 && source.word(rest[0]).starts_with(char::is_uppercase) => Vec::new(),
            _ => expression(source, rest[0]),
        };
    }
    if !modifiers.is_empty() {
        let mut found = if modifiers.contains(&"final") { with_primitives(&["var"]) } else { PRIMITIVES.to_vec() };
        found.extend(TYPES);
        return found;
    }
    if arrow {
        let mut found = vec!["throw", "assert", "while", "do", "for", "if", "try", "new", "null", "true", "false", "this", "super", "switch"];
        if switching == Some(false) {
            found.push("return");
        }
        return found;
    }
    match frame.closed {
        Closed::Try => return vec!["catch", "finally"],
        Closed::Do => return vec!["while"],
        _ => {}
    }
    let mut found = vec!["final", "var", "if", "for", "while", "do", "switch", "try", "return", "throw", "new", "this", "super", "synchronized", "assert", "class", "record", "enum", "interface", "abstract class"];
    found.extend(PRIMITIVES);
    match frame.closed {
        Closed::If => found.push("else"),
        Closed::Resources | Closed::Catch => found.extend(["catch", "finally"]),
        _ => {}
    }
    // What the statement is in, up to the method or the lambda.
    let mut looping = false;
    let mut breaks = false;
    let mut yields = false;
    for f in frames.iter().rev() {
        match f.scope {
            Scope::Block { looping: l, lambda } => {
                looping |= l;
                if lambda {
                    break;
                }
            }
            Scope::Switch { expression: true } => {
                yields = true;
                break;
            }
            Scope::Switch { expression: false } => breaks = true,
            _ => break,
        }
    }
    // A braceless loop's statement.
    looping |= braceless_loop(source, frame);
    if looping {
        found.extend(["break", "continue"]);
    }
    if breaks {
        found.push("break");
    }
    if yields {
        found.push("yield");
    }
    if switching.is_some() && !braceless_loop(source, frame) && !frame.conditional {
        found.extend(["case", "default"]);
    }
    found
}

/// Whether the statement starting at `frame.start` is a `for`'s or a
/// `while`'s, without braces.
fn braceless_loop(source: &Source, frame: &Frame) -> bool {
    frame.start.checked_sub(1).filter(|&i| source.kind(i) == T::RParen).and_then(|i| source.opening(i)).and_then(|o| o.checked_sub(1)).is_some_and(|b| matches!(source.kind(b), T::For | T::While))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keywords at the `|` of `text`.
    fn at(text: &str) -> Vec<&'static str> {
        let caret = text.find('|').unwrap();
        keywords(&text.replacen('|', "", 1), caret, &|_| true)
    }

    /// Those of `words` that are offered.
    fn of<'a>(text: &str, words: &[&'a str]) -> Vec<&'a str> {
        let found = at(text);
        words.iter().copied().filter(|w| found.contains(w)).collect()
    }

    #[test]
    fn a_file_and_a_class_body() {
        assert_eq!(of("|", &["package", "public", "import", "final", "class", "if", "int", "return"]), ["package", "public", "import", "final", "class"]);
        assert_eq!(of("package a;\n|", &["package", "import", "class"]), ["import", "class"]);
        assert_eq!(of("package a;\nclass A {}\n|", &["import", "class", "public"]), ["class", "public"]);
        assert_eq!(of("public |", &["class", "public", "private", "final"]), ["class", "final"]);
        assert_eq!(of("@Deprecated\n|", &["public", "class", "record"]), ["public", "class", "record"]);
        let words = ["public", "private", "static", "final", "class", "void", "int", "if", "return", "new", "default", "extends", "instanceof"];
        assert_eq!(of("class A {\n    |\n}", &words), ["public", "private", "static", "final", "class", "void", "int"]);
        assert_eq!(of("class A {\n    void f() {}\n    |", &words), ["public", "private", "static", "final", "class", "void", "int"]);
        assert_eq!(of("class A {\n    private static |", &words), ["final", "class", "void", "int"]);
        assert_eq!(of("@SuppressWarnings({\"a\"})\nfinal |", &["class", "package"]), ["class"]);
        assert_eq!(of("class B {\n    public abstract |", &["static", "final"]), ["static"]);
        assert_eq!(of("@Deprecated\npackage a;\n|", &["import"]), ["import"]);
        assert_eq!(of("interface A {\n    |", &["default", "static", "protected", "synchronized", "void"]), ["default", "static", "void"]);
        assert_eq!(at("enum E {\n    |"), Vec::<&str>::new());
        assert_eq!(of("enum E {\n    A;\n    |", &["public", "int"]), ["public", "int"]);
        assert_eq!(at("class A {\n    int |"), Vec::<&str>::new());
        assert_eq!(at("class A {\n    String name|"), Vec::<&str>::new());
    }

    #[test]
    fn where_members_start() {
        let starts = |text: &str| {
            let caret = text.find('|').unwrap();
            member_start(&text.replacen('|', "", 1), caret)
        };
        for text in ["class A {\n    |", "class A {\n    void f() {}\n    @Override\n    private |", "class A {\n    Object o = new Object() {\n        |"] {
            assert!(starts(text), "{text}");
        }
        for text in ["class A {\n    int |", "class A {\n    int x = |", "class A {\n    void f() {\n        |", "class A {\n    void f(|", "class A {\n    static {\n        |", "enum E {\n    |", "class A {\n    @|", "import |"] {
            assert!(!starts(text), "{text}");
        }
    }

    #[test]
    fn headers() {
        let words = ["extends", "implements", "permits", "throws", "instanceof", "class"];
        assert_eq!(of("class A |", &words), ["extends", "implements", "permits"]);
        assert_eq!(of("class A<T> |", &words), ["extends", "implements", "permits"]);
        assert_eq!(of("class A extends B |", &words), ["implements", "permits"]);
        assert_eq!(of("class A<T extends B> |", &words), ["extends", "implements", "permits"]);
        assert_eq!(of("class A implements B |", &words), ["permits"]);
        assert_eq!(of("interface A |", &words), ["extends", "permits"]);
        assert_eq!(of("enum A |", &words), ["implements"]);
        assert_eq!(of("record R(int x) |", &words), ["implements"]);
        assert_eq!(at("class |"), Vec::<&str>::new());
        assert_eq!(at("class A<T |"), ["extends"]);
        assert_eq!(at("class A {\n    List<? |"), ["extends", "super"]);
        assert_eq!(of("class A {\n    void f() |", &words), ["throws"]);
        assert_eq!(of("interface A {\n    void f()\n    |\n    void g();\n}", &["throws", "public"]), ["throws", "public"]);
        assert_eq!(of("class A {\n    void f(|", &["final", "int", "new", "class"]), ["final", "int"]);
        assert_eq!(of("class A {\n    void f(int a, |", &["final", "int", "new"]), ["final", "int"]);
    }

    #[test]
    fn statements() {
        let body = |s: &str| format!("class A {{\n    void f(Object o) {{\n        {s}\n    }}\n}}\n");
        let words = ["if", "for", "return", "else", "catch", "finally", "break", "continue", "public", "extends", "int", "final", "new", "null", "true", "instanceof", "case", "default", "yield", "while"];
        assert_eq!(of(&body("|"), &words), ["if", "for", "return", "int", "final", "new", "while"]);
        assert_eq!(of(&body("if (o == null) return;\n        |"), &["else", "if"]), ["else", "if"]);
        assert_eq!(of(&body("if (o == null) {\n        } |"), &["else"]), ["else"]);
        assert_eq!(of(&body("try {\n        } |"), &words), ["catch", "finally"]);
        assert_eq!(of(&body("try {\n        } catch (Exception e) {\n        }\n        |"), &["catch", "finally", "return"]), ["catch", "finally", "return"]);
        assert_eq!(of(&body("do {\n        } |"), &words), ["while"]);
        assert_eq!(of(&body("try {\n        } catch (Exception e) {\n        }\n        |"), &["if", "finally"]), ["if", "finally"]);
        assert_eq!(of(&body("return a < b ? x : |"), &["null"]), ["null"]);
        assert_eq!(of(&body("for (Object x = |"), &["this", "int"]), ["this"]);
        assert_eq!(of(&body("for (;;) {\n            |"), &["break", "continue"]), ["break", "continue"]);
        assert_eq!(of(&body("while (true) if (o != null) |"), &["break", "continue", "return"]), ["return"]);
        assert_eq!(of(&body("while (true) |"), &["break", "continue"]), ["break", "continue"]);
        assert_eq!(of(&body("return |"), &words), ["new", "null", "true"]);
        assert_eq!(of(&body("Object x = |"), &words), ["new", "null", "true"]);
        assert_eq!(of(&body("if (|"), &words), ["int", "new", "null", "true"]);
        assert_eq!(of(&body("if (o |"), &words), ["instanceof"]);
        assert_eq!(of(&body("o |"), &words), ["instanceof"]);
        assert_eq!(at(&body("String |")), Vec::<&str>::new());
        assert_eq!(at(&body("List<String> |")), Vec::<&str>::new());
        assert_eq!(at(&body("o instanceof String |")), Vec::<&str>::new());
        assert_eq!(of(&body("if (o instanceof String s && |"), &["true", "new"]), ["new", "true"].iter().rev().copied().collect::<Vec<_>>());
        assert_eq!(of(&body("for (|"), &words), ["int", "final"]);
        assert_eq!(of(&body("for (int i = 0; |"), &words), ["new", "null", "true"]);
        assert_eq!(of(&body("try (|"), &words), ["int", "final"]);
        assert_eq!(of(&body("else |"), &["if", "return"]), ["if", "return"]);
        assert_eq!(of(&body("return (CharSequence) |"), &["new", "instanceof"]), ["new"]);
        assert_eq!(at(&body("Runnable r = A::|")), ["new"]);
        assert_eq!(of(&body("((Comparable<? |>>) o).toString();"), &["extends", "super"]), ["extends", "super"]);
    }

    #[test]
    fn switches_and_nested_bodies() {
        let body = |s: &str| format!("class A {{\n    void f(Object o) {{\n        {s}\n    }}\n}}\n");
        assert_eq!(at(&body("switch (o) {\n            |")), ["case", "default"]);
        assert_eq!(of(&body("switch (o) {\n            case 1:\n                |"), &["break", "return", "yield", "case"]), ["break", "return", "case"]);
        assert_eq!(of(&body("int x = switch (o) {\n            case 1 -> {\n                |"), &["yield", "break", "return"]), ["yield", "return"]);
        assert_eq!(of(&body("int x = switch (o) {\n            case 1 -> |"), &["throw", "if", "new", "return"]), ["throw", "if", "new"]);
        assert_eq!(of(&body("switch (o) {\n            case |"), &["null", "if"]), ["null"]);
        assert_eq!(of(&body("Runnable r = () -> {\n            |"), &["return", "public"]), ["return"]);
        assert_eq!(of(&body("Object r = new Object() {\n            |"), &["public", "return"]), ["public"]);
        assert_eq!(of(&body("Object r = new Object() {};\n        |"), &["public", "return"]), ["return"]);
        assert_eq!(of(&body("int[] a = {\n            |"), &["new", "class"]), ["new"]);
    }
}
