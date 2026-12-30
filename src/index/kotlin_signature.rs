//! Reading Kotlin by its text, for the type inference in
//! [`super::kotlin_types`]: the pieces of a type, a declaration's
//! signature, and what an expression ending somewhere ends with. The text
//! being typed in is usually unfinished, so nothing here needs it to parse.

use std::ops::Range;

use super::nav::{code_before, is_word_char, unmatched_before};

/// The code characters of `text` in `range`, with how deep in brackets
/// each is: strings and comments are left out.
pub(super) fn code(text: &str, range: Range<usize>) -> Vec<(usize, char, i32)> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut chars = text[range.clone()].char_indices().peekable();
    let at = |i: usize| range.start + i;
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                let raw = text[at(i)..].starts_with("\"\"\"");
                let from = at(i) + if raw { 3 } else { 1 };
                let mut end = from;
                let mut escaped = false;
                for (k, q) in text[from..range.end.max(from)].char_indices() {
                    end = from + k + q.len_utf8();
                    if raw && text[from + k..].starts_with("\"\"\"") {
                        end = from + k + 3;
                        break;
                    }
                    if !raw && (q == '"' && !escaped || q == '\n') {
                        break;
                    }
                    escaped = q == '\\' && !escaped;
                }
                while chars.peek().is_some_and(|(k, _)| at(*k) < end) {
                    chars.next();
                }
            }
            '\'' => {
                // `'a'`, `'\n'`, `'\''`.
                let rest = &text[at(i) + 1..range.end];
                let len = if rest.starts_with('\\') { rest.char_indices().skip(2).find(|(_, q)| *q == '\'').map(|(k, _)| k) } else { rest.char_indices().nth(1).filter(|(_, q)| *q == '\'').map(|(k, _)| k) };
                if let Some(len) = len {
                    while chars.peek().is_some_and(|(k, _)| at(*k) <= at(i) + 1 + len) {
                        chars.next();
                    }
                }
            }
            '/' if chars.peek().is_some_and(|(_, n)| *n == '/') => {
                while chars.peek().is_some_and(|(_, n)| *n != '\n') {
                    chars.next();
                }
            }
            '/' if chars.peek().is_some_and(|(_, n)| *n == '*') => {
                let end = text[at(i)..range.end].find("*/").map_or(range.end, |k| at(i) + k + 2);
                while chars.peek().is_some_and(|(k, _)| at(*k) < end) {
                    chars.next();
                }
            }
            '(' | '[' | '{' => {
                out.push((at(i), c, depth));
                depth += 1;
            }
            ')' | ']' | '}' => {
                depth -= 1;
                out.push((at(i), c, depth));
            }
            _ => out.push((at(i), c, depth)),
        }
    }
    out
}

/// The brackets open at each of the `places` (sorted), outermost first;
/// None for a place in a string or a comment. An unclosed parenthesis
/// ends with the block it is in.
pub(super) fn open_brackets(text: &str, places: &[usize]) -> Vec<Option<Vec<usize>>> {
    if let Some(brackets) = super::file_facts::brackets(text) {
        return places.iter().map(|at| brackets.open_at(*at)).collect();
    }
    let mut out = vec![None; places.len()];
    let mut open: Vec<usize> = Vec::new();
    let mut next = 0;
    let Some(last) = places.last() else { return out };
    for (i, c, _) in code(text, 0..text[..*last].len() + text[*last..].chars().next().map_or(0, char::len_utf8)) {
        while next < places.len() && places[next] < i {
            next += 1;
        }
        if next < places.len() && places[next] == i {
            out[next] = Some(open.clone());
        }
        match c {
            '(' | '[' | '{' => open.push(i),
            ')' | ']' => {
                if open.last().is_some_and(|o| !text[*o..].starts_with('{')) {
                    open.pop();
                }
            }
            '}' => {
                if let Some(brace) = open.iter().rposition(|o| text[*o..].starts_with('{')) {
                    open.truncate(brace);
                }
            }
            _ => {}
        }
    }
    out
}

/// The bracket closing the one at `open`.
pub(super) fn closing(text: &str, open: usize) -> Option<usize> {
    // Most close soon: no need to read to the file's end.
    let mut to = text.len().min(open + 2048);
    loop {
        while !text.is_char_boundary(to) {
            to += 1;
        }
        if let Some((i, ..)) = code(text, open..to).into_iter().skip(1).find(|(_, c, depth)| *depth == 0 && matches!(c, ')' | ']' | '}')) {
            return Some(i);
        }
        if to == text.len() {
            return None;
        }
        to = text.len().min(open + (to - open) * 8);
    }
}

/// Where `needle` is at the top level of `range`, first.
pub(super) fn find_top(text: &str, range: &Range<usize>, needle: &str) -> Option<usize> {
    if !text[range.clone()].contains(needle) {
        return None;
    }
    code(text, range.clone()).into_iter().find(|(i, _, depth)| *depth == 0 && text[*i..range.end].starts_with(needle)).map(|(i, ..)| i)
}

/// The arguments written in `range` (between a call's parentheses), with
/// their names when named.
pub(super) fn arguments(text: &str, range: Range<usize>) -> Vec<(Option<String>, Range<usize>)> {
    let mut out = Vec::new();
    let mut from = range.start;
    let commas: Vec<usize> = code(text, range.clone()).into_iter().filter(|(_, c, depth)| *c == ',' && *depth == 0).map(|(i, ..)| i).collect();
    for to in commas.into_iter().chain([range.end]) {
        // Past the comment before it.
        let mut start = from + (text[from..to].len() - text[from..to].trim_start().len());
        while let Some(end) = ["//", "/*"].iter().find(|c| text[start..to].starts_with(**c)).and_then(|c| if *c == "//" { text[start..to].find('\n') } else { text[start..to].find("*/").map(|i| i + 2) }) {
            start += end + (text[start + end..to].len() - text[start + end..to].trim_start().len());
        }
        let trimmed = text[start..to].trim();
        if !trimmed.is_empty() {
            let word = trimmed.find(|c: char| !is_word_char(c)).unwrap_or(trimmed.len());
            let after = trimmed[word..].trim_start();
            if word > 0 && after.starts_with('=') && !after.starts_with("==") {
                let value = start + trimmed.len() - after[1..].trim_start().len();
                out.push((Some(trimmed[..word].to_owned()), value..start + trimmed.len()));
            } else {
                out.push((None, start..start + trimmed.len()));
            }
        }
        from = to + 1;
    }
    out
}

/// `a, b: Map<K, V> = mapOf()` at its top-level commas: not those in
/// brackets, strings, comments or a default's lambda. The arrows of function
/// types close nothing.
pub(super) fn split(list: &str) -> Vec<&str> {
    let bytes = list.as_bytes();
    let mut out = Vec::new();
    // The brackets open here.
    let mut open: Vec<u8> = Vec::new();
    // Past a default's `=`, where a spaced `<` compares.
    let mut value = false;
    let (mut from, mut i) = (0, 0);
    while i < bytes.len() {
        let c = bytes[i];
        let before = if i > 0 { bytes[i - 1] } else { b' ' };
        match c {
            b'/' if matches!(bytes.get(i + 1), Some(b'/' | b'*')) => {
                i = comment_end(list, i);
                continue;
            }
            b'"' | b'\'' => {
                i = quote_end(list, i);
                continue;
            }
            b'(' | b'[' | b'{' => open.push(c),
            b')' | b']' | b'}' => {
                let of = match c {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if let Some(at) = open.iter().rposition(|o| *o == of) {
                    open.truncate(at);
                }
            }
            b'<' if !value || before.is_ascii_alphanumeric() && bytes.get(i + 1).is_some_and(|n| n.is_ascii_uppercase() || *n == b'*') => open.push(c),
            b'>' if before != b'-' && open.last() == Some(&b'<') => {
                open.pop();
            }
            b'=' if open.is_empty() => value = true,
            b',' if open.is_empty() => {
                out.push(uncommented(&list[from..i]));
                (from, value) = (i + 1, false);
            }
            _ => {}
        }
        i += 1;
    }
    let last = uncommented(&list[from..]);
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// `part` trimmed, without the comments before it.
fn uncommented(mut part: &str) -> &str {
    loop {
        part = part.trim();
        if !part.starts_with("//") && !part.starts_with("/*") {
            return part;
        }
        part = &part[comment_end(part, 0)..];
    }
}

/// Past the comment starting at `at`.
fn comment_end(text: &str, at: usize) -> usize {
    if text[at..].starts_with("//") {
        text[at..].find('\n').map_or(text.len(), |n| at + n)
    } else {
        text[at + 2..].find("*/").map_or(text.len(), |n| at + n + 4)
    }
}

/// Past the string or character literal starting at `at`.
fn quote_end(text: &str, at: usize) -> usize {
    if text[at..].starts_with("\"\"\"") {
        return text[at + 3..].find("\"\"\"").map_or(text.len(), |n| at + n + 6);
    }
    let bytes = text.as_bytes();
    let mut i = at + 1;
    while i < bytes.len() && bytes[i] != bytes[at] && bytes[i] != b'\n' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    (i + 1).min(text.len())
}

/// `Map<String, Topic>?` → (`Map`, [`String`, `Topic`]): the class's simple
/// name and its arguments, without their variance.
pub(super) fn parts(ty: &str) -> (&str, Vec<&str>) {
    let ty = ty.trim().trim_end_matches('?');
    let (outer, args) = match ty.split_once('<') {
        Some((outer, args)) => (outer, split(args.strip_suffix('>').unwrap_or(args))),
        None => (ty, Vec::new()),
    };
    let args = args.into_iter().map(|a| a.strip_prefix("out ").or_else(|| a.strip_prefix("in ")).unwrap_or(a).trim()).collect();
    (outer.trim().rsplit('.').next().unwrap_or(outer), args)
}

/// The type `text` starts with, as written (its whitespace collapsed),
/// and where it ends: `(T) -> Unit = {}` → `(T) -> Unit`.
pub(super) fn type_text(text: &str) -> Option<(String, usize)> {
    let mut depth = 0;
    let mut end = text.len();
    let mut before = ' ';
    for (i, c) in text.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' if before == '-' => {}
            '>' | ')' | ']' if depth > 0 => depth -= 1,
            '>' | ')' | ']' | ',' | '=' | '{' | '}' | ';' | '"' if depth == 0 => {
                end = i;
                break;
            }
            '/' if depth == 0 => {
                end = i;
                break;
            }
            '\n' if depth == 0 && !text[..i].trim_end().ends_with("->") && !text[i..].trim_start().starts_with("->") => {
                end = i;
                break;
            }
            _ => {}
        }
        if !c.is_whitespace() {
            before = c;
        }
    }
    if depth != 0 {
        return None;
    }
    for word in [" by ", " where ", " get()"] {
        if let Some(i) = text[..end].find(word) {
            end = i;
        }
    }
    let ty = text[..end].split_whitespace().collect::<Vec<_>>().join(" ");
    let ty = ty.replace("< ", "<").replace(", >", ">").replace(",>", ">").replace(" >", ">").replace("-> >", "->>");
    let starts = ty.trim_start_matches('@').starts_with(|c: char| c.is_alphabetic() || matches!(c, '(' | '_'));
    starts.then_some((ty, end))
}

/// A function type's receiver, parameters and result:
/// `(@Composable Scope.(item: T) -> Unit)?`.
pub(super) struct FunctionType {
    pub(super) receiver: Option<String>,
    pub(super) params: Vec<String>,
    pub(super) returns: String,
}

pub(super) fn function_type(ty: &str) -> Option<FunctionType> {
    let (receiver, params, returns) = function_parts(ty)?;
    let params = params
        .into_iter()
        .map(|p| match named_parameter(p) {
            Some((_, ty)) => ty.to_owned(),
            None => p.to_owned(),
        })
        .collect();
    Some(FunctionType { receiver, params, returns })
}

/// The names a function type gives its parameters: `acc` and none for
/// `(acc: R, T) -> R`.
pub(super) fn parameter_names(ty: &str) -> Vec<Option<String>> {
    let params = function_parts(ty).map(|(_, params, _)| params).unwrap_or_default();
    params.into_iter().map(|p| named_parameter(p).map(|(name, _)| name.to_owned())).collect()
}

/// `item: T` of a function type.
fn named_parameter(parameter: &str) -> Option<(&str, &str)> {
    let (name, ty) = parameter.split_once(':')?;
    name.trim().chars().all(is_word_char).then_some((name.trim(), ty.trim()))
}

/// A function type's receiver, its parameters as written and its result.
fn function_parts(ty: &str) -> Option<(Option<String>, Vec<&str>, String)> {
    let mut ty = ty.trim();
    loop {
        if let Some(rest) = ty.strip_prefix("suspend ") {
            ty = rest.trim_start();
        } else if ty.starts_with('@') {
            let word = ty[1..].find(|c: char| !is_word_char(c) && c != '.').map_or(ty.len(), |i| i + 1);
            // `@Composable (T) -> Unit`: the parentheses are the type's.
            ty = ty[word..].trim_start();
        } else if let Some(inner) = ty.trim_end_matches('?').strip_prefix('(').and_then(|t| t.strip_suffix(')')).filter(|t| t.contains("->") && closing(ty, 0) == Some(t.len() + 1)) {
            ty = inner.trim();
        } else {
            break;
        }
    }
    // Past the receiver: `Scope.(`, `List<T>.(`.
    let mut open = 0;
    let mut depth = 0;
    for (i, c) in ty.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            '(' if depth == 0 => {
                open = i;
                break;
            }
            _ if depth == 0 && !is_word_char(c) && c != '.' && c != '?' => return None,
            _ => {}
        }
    }
    if !ty[open..].starts_with('(') {
        return None;
    }
    let close = closing(ty, open)?;
    let returns = ty[close + 1..].trim_start().strip_prefix("->")?.trim().to_owned();
    let params = split(&ty[open + 1..close]);
    let receiver = Some(ty[..open].trim_end_matches('.')).filter(|r| !r.is_empty()).map(str::to_owned);
    Some((receiver, params, returns))
}

/// What gives a declaration its type when none is written.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    /// `= expression`, also a getter's.
    Expression(Range<usize>),
    /// `by expression`.
    Delegate(Range<usize>),
}

/// What a Kotlin declaration says about its type.
#[derive(Debug, Default)]
pub(super) struct Signature {
    pub(super) type_params: Vec<String>,
    /// An extension's receiver.
    pub(super) receiver: Option<String>,
    pub(super) params: Vec<(String, String)>,
    pub(super) returns: Option<String>,
    pub(super) value: Option<Value>,
}

impl Signature {
    /// With its types as `place` has them.
    pub(super) fn placed(mut self, place: &dyn Fn(&str) -> String) -> Signature {
        let own = &self.type_params;
        let place = |ty: &str| if own.iter().any(|p| p == ty) { ty.to_owned() } else { place(ty) };
        for (_, ty) in &mut self.params {
            *ty = place(ty);
        }
        self.receiver = self.receiver.as_deref().map(place);
        self.returns = self.returns.as_deref().map(place);
        self
    }
}

/// `<T : Any, reified R>` → [`T`, `R`], and where the list ends.
pub(super) fn type_params(text: &str) -> (Vec<String>, usize) {
    if !text.starts_with('<') {
        return (Vec::new(), 0);
    }
    let mut depth = 0;
    let Some(end) = text.char_indices().find_map(|(i, c)| {
        match c {
            '<' => depth += 1,
            '>' if !text[..i].ends_with('-') => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(i)
    }) else {
        return (Vec::new(), 0);
    };
    let names = split(&text[1..end]).into_iter().filter_map(|p| p.split(':').next()?.split_whitespace().last().map(str::to_owned)).collect();
    (names, end + 1)
}

/// The type parameters of the class named at `at`.
pub(super) fn class_type_params(text: &str, at: usize) -> Vec<String> {
    let after = text[at..].trim_start_matches(is_word_char);
    type_params(after.trim_start()).0
}

/// The signature of the function or property whose name is at `at`.
pub(super) fn signature(text: &str, at: usize) -> Signature {
    let mut out = Signature::default();
    let name_end = at + text[at..].find(|c: char| !is_word_char(c)).unwrap_or(text.len() - at);
    // `fun <T> List<T>.` before the name.
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let head = &text[line..at];
    let keyword = ["fun ", "val ", "var ", "fun<"].iter().filter_map(|k| {
        let i = head.find(k)?;
        (i == 0 || !head[..i].ends_with(is_word_char)).then_some(i + 3)
    });
    if let Some(after) = keyword.min() {
        let head = head[after..].trim();
        let (params, end) = type_params(head);
        out.type_params = params;
        out.receiver = head[end..].trim().strip_suffix('.').map(|r| r.trim().trim_end_matches('?').to_owned()).filter(|r| !r.is_empty());
    }
    let mut rest = name_end;
    let skip = |i: usize| i + (text[i..].len() - text[i..].trim_start().len());
    let mut function = false;
    if text[skip(rest)..].starts_with('(') {
        let open = skip(rest);
        let Some(close) = closing(text, open) else { return out };
        function = true;
        out.params = split_code(text, open + 1..close)
            .into_iter()
            .filter_map(|p| {
                let colon = find_top(text, &p, ":")?;
                let name = text[p.start..colon].split_whitespace().last()?.to_owned();
                let ty = type_text(text[colon + 1..p.end].trim_start())?.0;
                Some((name, ty))
            })
            .collect();
        rest = close + 1;
    }
    let after = skip(rest);
    if text[after..].starts_with(':') {
        let from = skip(after + 1);
        if let Some((ty, end)) = type_text(&text[from..]) {
            out.returns = Some(ty);
            rest = from + end;
        }
    }
    out.value = value(text, rest);
    if function && out.returns.is_none() && out.value.is_none() && text[skip(rest)..].starts_with('{') {
        out.returns = Some("Unit".to_owned());
    }
    out
}

/// `range` at its top-level commas.
pub(super) fn split_code(text: &str, range: Range<usize>) -> Vec<Range<usize>> {
    let list = &text[range.clone()];
    split(list).into_iter().map(|p| {
        let from = range.start + (p.as_ptr() as usize - list.as_ptr() as usize);
        from..from + p.len()
    }).collect()
}

/// `= expression`, `by expression` or `get() = expression` at `at`, the
/// accessor maybe on the next line.
pub(super) fn value(text: &str, at: usize) -> Option<Value> {
    let rest = &text[at..];
    let same_line = rest.trim_start_matches([' ', '\t']);
    let next = rest.trim_start();
    let start = |s: &str| text.len() - s.len();
    let expression = |from: usize| {
        let from = start(text[from..].trim_start());
        from..expression_end(text, from)
    };
    if let Some(e) = next.strip_prefix('=').filter(|e| !e.starts_with('=')) {
        return Some(Value::Expression(expression(start(e))));
    }
    if let Some(e) = next.strip_prefix("by ").or_else(|| next.strip_prefix("by\n")) {
        return Some(Value::Delegate(expression(start(e))));
    }
    let accessor = if same_line.starts_with("get") { same_line } else { next };
    let e = accessor.strip_prefix("get()")?.trim_start().strip_prefix('=')?;
    Some(Value::Expression(expression(start(e))))
}

/// Where the expression starting at `from` ends: at its line's end, or
/// further while a bracket is open or a `.call` follows on the next line.
pub(super) fn expression_end(text: &str, from: usize) -> usize {
    let mut depth = 0i32;
    let mut quoted = false;
    for (i, c) in text[from..].char_indices() {
        match c {
            '"' => quoted = !quoted,
            '\n' => {
                quoted = false;
                let next = text[from + i..].trim_start();
                if depth == 0 && !next.starts_with('.') && !next.starts_with("?.") {
                    return from + text[from..from + i].trim_end().len();
                }
            }
            _ if quoted => {}
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' if depth == 0 => return from + text[from..from + i].trim_end().len(),
            ')' | '}' | ']' => depth -= 1,
            ';' if depth == 0 => return from + text[from..from + i].trim_end().len(),
            _ => {}
        }
    }
    text.trim_end().len().max(from)
}

/// The last name of a chain, and how it is used.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Segment {
    pub(super) name: String,
    pub(super) at: usize,
    /// Between the parentheses.
    pub(super) args: Option<Range<usize>>,
    /// Between the trailing lambda's braces.
    pub(super) lambda: Option<Range<usize>>,
    /// Between the angle brackets: `filterIsInstance<Topic>()`.
    pub(super) type_args: Option<String>,
    /// Where the receiver before the dot ends.
    pub(super) receiver: Option<usize>,
}

impl Segment {
    pub(super) fn is_call(&self) -> bool {
        self.args.is_some() || self.lambda.is_some()
    }
}

/// What an expression ends with.
#[derive(Debug, PartialEq)]
pub(super) enum Tail {
    Name(Segment),
    /// `xs[0]`: where `xs` ends.
    Index(usize),
    /// `(a ?: b)`: what is between the parentheses.
    Paren(Range<usize>),
    Text,
    /// `Foo::class`: where `Foo` ends.
    ClassLiteral(usize),
    /// The type of a number, `true` or `false`.
    Literal(&'static str),
}

/// What the expression ending at `end` ends with, and where that starts.
pub(super) fn tail(text: &str, end: usize) -> Option<(Tail, usize)> {
    let trim = |end: usize| code_before(text, end);
    let mut end = trim(end);
    while text[..end].ends_with("!!") {
        end = trim(end - 2);
    }
    let mut segment = Segment::default();
    if text[..end].ends_with('}') {
        let open = unmatched_before(text, end - 1, '{', '}')?;
        segment.lambda = Some(open + 1..end - 1);
        end = trim(open);
    }
    if text[..end].ends_with(')') {
        let open = unmatched_before(text, end - 1, '(', ')')?;
        let before = trim(open);
        if !text[..before].ends_with(|c: char| is_word_char(c) || c == '>') {
            return segment.lambda.is_none().then_some((Tail::Paren(open + 1..end - 1), open));
        }
        segment.args = Some(open + 1..end - 1);
        end = before;
    }
    if segment.is_call() && text[..end].ends_with('>') {
        let open = unmatched_before(text, end - 1, '<', '>')?;
        segment.type_args = Some(text[open + 1..end - 1].to_owned());
        end = trim(open);
    }
    if !segment.is_call() {
        if text[..end].ends_with(']') {
            let base = trim(unmatched_before(text, end - 1, '[', ']')?);
            return text[..base].ends_with(|c: char| is_word_char(c) || matches!(c, ')' | ']' | '}' | '!')).then_some((Tail::Index(base), base));
        }
        if text[..end].ends_with('"') {
            let line = text[..end].rfind('\n').map_or(0, |i| i + 1);
            let from = if text[..end].ends_with("\"\"\"") { text[..end - 3].rfind("\"\"\"") } else { opening_quote(&text[line..end]).map(|i| line + i) };
            return Some((Tail::Text, from?));
        }
        if text[..end].ends_with('\'') {
            let line = text[..end].rfind('\n').map_or(0, |i| i + 1);
            static CHARACTER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"'(?:[^'\\]|\\u[0-9A-Fa-f]{4}|\\.)'$").unwrap());
            return CHARACTER.find(&text[line..end]).map(|found| (Tail::Literal("Char"), line + found.start()));
        }
    }
    let begin = text[..end].rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
    let word = &text[begin..end];
    if word.is_empty() || !text[..begin].ends_with('.') && matches!(word, "if" | "else" | "when" | "for" | "while" | "try" | "catch" | "finally" | "do" | "return" | "throw" | "in" | "is" | "as" | "null" | "object" | "fun") {
        return None;
    }
    if !segment.is_call() && matches!(word, "true" | "false") {
        return Some((Tail::Literal("Boolean"), begin));
    }
    if word.starts_with(|c: char| c.is_ascii_digit()) {
        let decimal = text[..begin].ends_with('.') && text[..begin - 1].ends_with(|c: char| c.is_ascii_digit());
        let start = if decimal { text[..begin - 1].rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + 1) } else { begin };
        let ty = match word.chars().last() {
            _ if word.starts_with("0x") && !word.ends_with('L') => "Int",
            Some('f' | 'F') => "Float",
            Some('L') => "Long",
            _ if decimal => "Double",
            _ => "Int",
        };
        return (!segment.is_call()).then_some((Tail::Literal(ty), start));
    }
    let before = &text[..trim(begin)];
    if word == "class" && !segment.is_call()
        && let Some(owner) = before.strip_suffix("::")
    {
        let owner = trim(owner.len());
        return Some((Tail::ClassLiteral(owner), chain_start(text, owner)?));
    }
    // A member reference, a range, a label (`this@Main`).
    if before.ends_with("::") || before.ends_with("..") || before.ends_with('@') {
        return None;
    }
    segment.receiver = before.strip_suffix("?.").or_else(|| before.strip_suffix("!!.")).or_else(|| before.strip_suffix('.')).map(|r| trim(r.len()));
    segment.name = word.to_owned();
    segment.at = begin;
    Some((Tail::Name(segment), begin))
}

/// The quote opening the string that ends `line`.
fn opening_quote(line: &str) -> Option<usize> {
    let mut open = None;
    let mut last = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match (c, open) {
            ('"', None) => open = Some(i),
            ('"', Some(from)) if !escaped => {
                last = Some(from);
                open = None;
            }
            _ => {}
        }
        escaped = c == '\\' && !escaped;
    }
    last
}

/// Where the chain of calls ending at `end` starts: `a` in `x = a.b().c`.
pub(super) fn chain_start(text: &str, end: usize) -> Option<usize> {
    let mut end = end;
    for _ in 0..64 {
        let (tail, start) = tail(text, end)?;
        match tail {
            Tail::Index(base) => end = base,
            Tail::Name(Segment { receiver: Some(receiver), .. }) => end = receiver,
            _ => return Some(start),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, name: &str) -> Signature {
        signature(text, text.find(name).unwrap())
    }

    #[test]
    fn reads_signatures() {
        let s = at("    fun <T, R : Any> Flow<List<T>>.each(\n        block: suspend (item: T, Int) -> R = { x },\n        vararg names: String,\n    ): Flow<\n        List<R>,\n        > = flow { }\n", "each");
        assert_eq!(s.type_params, ["T", "R"]);
        assert_eq!(s.receiver.as_deref(), Some("Flow<List<T>>"));
        assert_eq!(s.params, [("block".to_owned(), "suspend (item: T, Int) -> R".to_owned()), ("names".to_owned(), "String".to_owned())]);
        assert_eq!(s.returns.as_deref(), Some("Flow<List<R>>"));
        assert_eq!(at("fun load() {\n}\n", "load").returns.as_deref(), Some("Unit"));
        assert_eq!(at("class A(private val repo: Repo, n: Int)\n", "repo").returns.as_deref(), Some("Repo"));
        let text = "val user get() = data.first() ?: empty\n";
        let Some(Value::Expression(e)) = at(text, "user").value else { panic!() };
        assert_eq!(&text[e], "data.first() ?: empty");
        let text = "val user: User\n    get() = data\n";
        assert_eq!(at(text, "user").returns.as_deref(), Some("User"));
        let text = "    val state by vm.state\n        .collectAsState()\n    other()\n";
        let Some(Value::Delegate(e)) = at(text, "state").value else { panic!() };
        assert_eq!(&text[e], "vm.state\n        .collectAsState()");
    }

    #[test]
    fn reads_types() {
        assert_eq!(type_text("Map<String, List<Topic>>? = x").unwrap().0, "Map<String, List<Topic>>?");
        assert_eq!(type_text("(Topic) -> Unit,").unwrap().0, "(Topic) -> Unit");
        assert_eq!(type_text("Topic) {").unwrap().0, "Topic");
        assert_eq!(type_text("Topic by lazy { }").unwrap().0, "Topic");
        assert_eq!(parts("kotlin.collections.Map<out K, Pair<A, B>>?"), ("Map", vec!["K", "Pair<A, B>"]));
        assert_eq!(parts("Map<K, (A, B) -> C>").1, ["K", "(A, B) -> C"]);
        let f = function_type("(@Composable LazyItemScope.(index: Int, item: T) -> Unit)?").unwrap();
        assert_eq!((f.params, f.returns.as_str()), (vec!["Int".to_owned(), "T".to_owned()], "Unit"));
        let f = function_type("() -> List<T>").unwrap();
        assert_eq!((f.params.len(), f.returns.as_str()), (0, "List<T>"));
        assert!(function_type("List<(T) -> Unit>").is_none());
        assert!(function_type("Topic").is_none());
    }

    #[test]
    fn reads_what_an_expression_ends_with() {
        let name = |text: &str| match tail(text, text.len()) {
            Some((Tail::Name(s), _)) => Some((s.name, s.receiver.map(|r| text[..r].to_owned()), s.args.map(|r| text[r].to_owned()), s.type_args)),
            _ => None,
        };
        assert_eq!(name("a.b(1)?.map<X> { it }"), Some(("map".into(), Some("a.b(1)".into()), None, Some("X".into()))));
        assert_eq!(name("x\n    .load(a, b)!!"), Some(("load".into(), Some("x".into()), Some("a, b".into()), None)));
        assert_eq!(tail("xs[0]", 5), Some((Tail::Index(2), 2)));
        assert_eq!(tail("(a ?: b)", 8), Some((Tail::Paren(1..7), 0)));
        assert_eq!(tail("f(\"a\", \"b c\"", 12), Some((Tail::Text, 7)));
        assert_eq!(tail("1.5f", 4), Some((Tail::Literal("Float"), 0)));
        assert_eq!(tail("if (a) b else { c }", 19), None);
        assert_eq!(tail("this@Main", 9), None);
        assert_eq!(chain_start("val x = a.b { c }.d[1].e", 24), Some(8));
        assert_eq!(chain_start("x + (y).z", 9), Some(4));
    }

    #[test]
    fn tells_what_is_open() {
        let text = "a(b { c }) \"d\" { f(e } g { h";
        let at = |c: char| text.find(c).unwrap();
        let open = open_brackets(text, &[at('a'), at('c'), at('d'), at('e'), at('g'), at('h')]);
        assert_eq!(open, [Some(vec![]), Some(vec![1, 4]), None, Some(vec![15, 18]), Some(vec![]), Some(vec![25])]);
    }

    #[test]
    fn splits_arguments() {
        let text = "f(items = list, key = { a, b -> a }, \"x, y\", g(1, 2))";
        let args: Vec<_> = arguments(text, 2..text.len() - 1).into_iter().map(|(n, r)| (n, &text[r])).collect();
        assert_eq!(args, [(Some("items".to_owned()), "list"), (Some("key".to_owned()), "{ a, b -> a }"), (None, "\"x, y\""), (None, "g(1, 2)")]);
    }

    #[test]
    fn finds_an_expressions_end() {
        let text = "a\n    .b { x }\nc";
        assert_eq!(&text[..expression_end(text, 0)], "a\n    .b { x }");
        assert_eq!(closing("(a, \")\", ')', (b)) + c", 0), Some(17));
    }
}

#[cfg(test)]
#[test]
fn a_list_splits_past_defaults_and_comments() {
    assert_eq!(split("a: Map<K, V> = mapOf<K, V>(), // one, two\n b: (Int, Int) -> Unit = { _, _ -> }, c: String = \"x, y\", d: Boolean = 1 < 2, e: Char = ',', // end"), ["a: Map<K, V> = mapOf<K, V>()", "b: (Int, Int) -> Unit = { _, _ -> }", "c: String = \"x, y\"", "d: Boolean = 1 < 2", "e: Char = ','"]);
    assert_eq!(split("/* é, */ x: Int = a<b(c), y: Int"), ["x: Int = a<b(c)", "y: Int"]);
    assert_eq!(split(""), Vec::<&str>::new());
}
