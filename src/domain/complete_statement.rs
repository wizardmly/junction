//! Complete Current Statement (IntelliJ's Ctrl+Shift+Enter, ⇧⌘Enter on
//! macOS) for Java and Kotlin, after IntelliJ's smart-enter fixers but on
//! the caret's statement, found from its lines rather than a syntax tree:
//! closes the statement's open parentheses, brackets and
//! string; adds Java's `;` and a switch label's `:`; gives `if` / `while` /
//! `for` / `switch` / `when` / `catch` their parentheses and braces, `else`
//! / `try` / `finally` / `init`, functions and classes a body, `do` a body
//! and `while ()`. When
//! it fixed something the caret goes to the end of the statement (or into
//! the new block or empty condition); when there was nothing to fix it
//! starts a new line after the statement, as IntelliJ does.

use crate::domain::imports::ImportStyle;
use crate::domain::line_edit::{Edited, line_end, line_start};

/// Keywords that take a parenthesized condition and a block.
const CONDITIONS_JAVA: &[&str] = &["if", "while", "for", "switch", "catch", "synchronized"];
const CONDITIONS_KOTLIN: &[&str] = &["if", "while", "for", "when", "catch"];
/// Keywords followed directly by a block.
const BLOCKS_JAVA: &[&str] = &["try", "finally", "do", "static"];
const BLOCKS_KOTLIN: &[&str] = &["try", "finally", "do", "init"];
const TYPES: &[&str] = &["class", "interface", "object", "enum", "record"];

pub fn complete(style: ImportStyle, text: &str, caret: usize, unit: &str) -> Edited {
    let kotlin = style == ImportStyle::Kotlin;
    let (start, end) = (line_start(text, caret), line_end(text, caret));
    // A new line at the caret, nothing fixed.
    let new_line_here = || {
        let line = &text[start..end];
        let indent = &line[..line.len() - line.trim_start().len()];
        let ctx = Ctx { text, start, end, indent, unit, comment: String::new(), kotlin };
        ctx.new_line_after(line)
    };
    let row = text[..start].matches('\n').count();
    // Nothing in a raw string or a block comment is code, nor what the
    // line leaves one open with.
    let lines = crate::domain::reformat::line_brackets(text, kotlin);
    if [row, row + 1].iter().any(|row| lines.get(*row).is_some_and(|(in_text, _)| *in_text)) {
        return new_line_here();
    }
    // A `when` branch whose body, or more conditions, are on the next line.
    if kotlin && branch_goes_on(text, start, end) {
        return new_line_here();
    }
    let edit = fix(style, text, caret, unit);
    // The fixers see the caret's lines, not the whole tree: a fix that
    // leaves a file whose brackets matched with ones that don't is wrong
    // (`fun f(` over its parameters would get a second `)` and body).
    if brackets_match(kotlin, text) && !brackets_match(kotlin, &edit.text) {
        return new_line_here();
    }
    edit
}

/// `is A ->` over a body further in, or `A,` over more of the branch's
/// conditions and its `->`.
fn branch_goes_on(text: &str, start: usize, end: usize) -> bool {
    let line = &text[start..end];
    let code = line[..code_end(line)].trim_end();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut below = text[end..].split('\n').skip(1).filter(|l| !l.trim().is_empty());
    if code.ends_with("->") {
        return below.next().is_some_and(|l| indent(l) > indent(line));
    }
    code.ends_with(',') && below.map(str::trim).find(|l| !l.ends_with(',')).is_some_and(|l| l.starts_with("->"))
}

/// Whether every bracket in the code of `text` is closed, in order.
fn brackets_match(kotlin: bool, text: &str) -> bool {
    let mut stack = Vec::new();
    for c in crate::domain::reformat::line_brackets(text, kotlin).into_iter().flat_map(|(_, brackets)| brackets) {
        match c {
            '(' | '[' | '{' => stack.push(c),
            _ => {
                if stack.pop() != Some(match c { ')' => '(', ']' => '[', _ => '{' }) {
                    return false;
                }
            }
        }
    }
    stack.is_empty()
}

fn fix(style: ImportStyle, text: &str, caret: usize, unit: &str) -> Edited {
    let kotlin = style == ImportStyle::Kotlin;
    let start = line_start(text, caret);
    let end = line_end(text, caret);
    // A statement over several lines is completed as a whole, as
    // IntelliJ's fixers see it: from the line whose parentheses are still
    // open at the caret's (`foo(a,` / `    b|`) down to where it ends
    // (`foo(a,|` / `    b)`, `foo()|` / `    .bar()`). One whose end
    // can't be told (a comment in it, a lambda's block) only gets a new
    // line.
    let open_at_end = ends_open(&text[start..end][..code_end(&text[start..end])]);
    let continues = open_at_end || text[end..].split('\n').skip(1).find(|l| !l.trim().is_empty()).is_some_and(continues_statement);
    // A line that starts a declaration or statement of its own never
    // carries on an argument list left open above it.
    let first = first_word(text[start..end].trim_start());
    let own = ["val", "var", "fun", "class", "interface", "object", "if", "for", "while", "do", "when", "switch", "return", "throw", "try", "import", "package", "public", "private", "protected", "internal", "static", "final", "override"];
    let top = if own.contains(&first) { start } else { statement_start(text, start).unwrap_or(start) };
    if !continues {
        return complete_range(kotlin, text, top, end, unit);
    }
    // A new line at the caret, nothing fixed.
    let new_line_here = || {
        let line = &text[start..end];
        let indent = &line[..line.len() - line.trim_start().len()];
        let ctx = Ctx { text, start, end, indent, unit, comment: String::new(), kotlin };
        ctx.new_line_after(line)
    };
    let Some(bottom) = statement_end(text, top, end) else {
        return new_line_here();
    };
    let whole = complete_range(kotlin, text, top, bottom, unit);
    // With nothing to fix IntelliJ's Kotlin handler starts the new line
    // at the caret, its Java one after the statement.
    let (head, tail) = text.split_at(bottom);
    let new_line = whole.text.len() >= text.len()
        && whole.text.starts_with(head)
        && whole.text.ends_with(tail)
        && whole.text[bottom..whole.text.len() - tail.len()].trim().is_empty();
    // Not by fixing the caret's line alone: `fun f(` over its parameters
    // would get a second `)` and body.
    if kotlin && new_line {
        return new_line_here();
    }
    whole
}

/// Completes the statement on `text[start..end]`, whole lines.
fn complete_range(kotlin: bool, text: &str, start: usize, end: usize, unit: &str) -> Edited {
    let line = &text[start..end];
    let indent = &line[..line.len() - line.trim_start().len()];
    let code_len = code_end(line);
    let code = line[..code_len].trim();
    let comment = line[code_len..].trim_end();
    let comment = if comment.is_empty() { String::new() } else { format!(" {}", comment.trim_start()) };
    let ctx = Ctx { text, start, end, indent, unit, comment, kotlin };
    if code.is_empty() || code.starts_with("/*") || code.starts_with('*') || code.starts_with('@') && !code.contains(' ') {
        return ctx.new_line_after(line.trim_end());
    }
    ctx.statement(code)
}

struct Ctx<'a> {
    text: &'a str,
    start: usize,
    end: usize,
    indent: &'a str,
    unit: &'a str,
    comment: String,
    kotlin: bool,
}

impl Ctx<'_> {
    fn statement(&self, code: &str) -> Edited {
        // `} else …`, `} catch …`: the closing brace stays in front, with
        // nothing between it and `,` `.` `)`.
        let (prefix, rest) = match code.strip_prefix('}') {
            Some(rest) => {
                let rest = rest.trim_start();
                let keyword = ["else", "catch", "finally", "while"].contains(&first_word(rest));
                // As written otherwise: a `.call` may be on the next line.
                (if keyword { "} " } else { &code[..code.len() - rest.len()] }, rest)
            }
            None => ("", code),
        };
        // The `}` closing a block: a new line after it.
        if !prefix.is_empty() && rest.is_empty() {
            return self.new_line_after(&format!("{}}}{}", self.indent, self.comment));
        }
        if self.kotlin && prefix.is_empty() {
            if let Some(done) = self.accessor(rest) {
                return done;
            }
            // `val a = object : I`: the object's body.
            let object = rest.split_once('=').is_some_and(|(_, value)| first_word(value.trim_start()) == "object");
            if object && !rest.contains('{') {
                return self.block(rest);
            }
        }
        if self.kotlin && prefix.is_empty() && self.in_when() {
            if let Some(done) = self.when_entry(rest) {
                return done;
            }
        }
        let word = first_word(rest);
        if word == "else" {
            let after = rest["else".len()..].trim_start();
            return match first_word(after) {
                "if" => self.condition(&format!("{prefix}else "), "if", after["if".len()..].trim_start()),
                _ => self.bare_block(prefix, "else", after),
            };
        }
        if word == "do" && prefix.is_empty() {
            let after = rest["do".len()..].trim_start();
            if let Some(done) = self.kotlin.then(|| self.kotlin_do(after)).flatten() {
                return done;
            }
            if let Some(done) = self.do_while(after) {
                return done;
            }
        }
        if word == "while" && !prefix.is_empty() {
            let after = rest["while".len()..].trim_start();
            if let Some(done) = self.do_while_condition(after) {
                return done;
            }
            if let Some(done) = self.kotlin.then(|| self.into_do_block(after)).flatten() {
                return done;
            }
        }
        if word == "while" && prefix.is_empty() && self.kotlin {
            if let Some(done) = self.braceless_do_while(rest["while".len()..].trim_start()) {
                return done;
            }
        }
        let (conditions, blocks) = if self.kotlin { (CONDITIONS_KOTLIN, BLOCKS_KOTLIN) } else { (CONDITIONS_JAVA, BLOCKS_JAVA) };
        // `do { … } while (x` ends a statement rather than opening a block.
        if !(word == "while" && !prefix.is_empty()) && conditions.contains(&word) {
            return self.condition(prefix, word, rest[word.len()..].trim_start());
        }
        if blocks.contains(&word) && (word != "static" || rest[word.len()..].trim().is_empty() || rest.ends_with('{')) {
            return self.bare_block(prefix, word, rest[word.len()..].trim_start());
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let declares = |w: &str| words.iter().take_while(|x| !x.contains('(')).any(|x| *x == w || x.starts_with(&format!("{w}<")));
        if self.kotlin && declares("fun") {
            return self.function(&format!("{prefix}{rest}"), words.contains(&"abstract") || words.contains(&"external") || self.in_interface());
        }
        if words.iter().take_while(|x| !x.contains(['(', '=', ':'])).any(|w| TYPES.contains(w)) && !rest.contains('=') {
            return self.class(&format!("{prefix}{rest}"));
        }
        if !self.kotlin && prefix.is_empty() && words.contains(&"void") && !rest.contains(['(', '=', ';', '{']) && words.len() >= 2 {
            // `void foo` in a class: a method, the caret in its parameters
            // (IntelliJ's `ParameterListFixer` and `MissingMethodBodyFixer`).
            return self.replace(&format!("{}{rest}(", self.indent), &format!(") {{{}\n{}}}", self.comment, self.indent));
        }
        if !self.kotlin && java_method(rest) {
            let bodiless = words.contains(&"abstract") || words.contains(&"native") || self.in_interface() && !words.contains(&"default") && !words.contains(&"static");
            return self.function(&format!("{prefix}{rest}"), bodiless);
        }
        self.simple(&format!("{prefix}{rest}"))
    }

    /// `if (cond) {`, with the parentheses and block it lacks.
    fn condition(&self, prefix: &str, word: &str, after: &str) -> Edited {
        // `when ({` that doesn't parse: into the block it opens.
        if after.starts_with('(') && matching_paren(&after[1..]).is_none() && after.ends_with('{') {
            return self.open_brace(&format!("{prefix}{word} {after}"));
        }
        let (cond, tail) = match after.strip_prefix('(') {
            Some(inside) => match matching_paren(inside) {
                // A condition over several lines keeps the one before `)`.
                Some(close) if inside[..close].contains('\n') => (inside[..close].trim_start().to_owned(), inside[close + 1..].trim_start()),
                Some(close) => (inside[..close].trim().to_owned(), inside[close + 1..].trim_start()),
                None => (close_open(inside.trim_end()).0, ""),
            },
            None if after.ends_with('{') => (after[..after.len() - 1].trim().to_owned(), "{"),
            None => (after.trim().to_owned(), ""),
        };
        if self.kotlin && word == "when" && cond.is_empty() && !after.starts_with('(') {
            return self.bare_block(prefix, word, tail);
        }
        let header = format!("{prefix}{word} ({cond})");
        if cond.is_empty() {
            // The caret goes into the empty condition.
            let before = format!("{}{prefix}{word} (", self.indent);
            let closed = tail == "{" && self.brace_closed();
            let after = if tail.is_empty() || tail == "{" {
                if closed { format!(") {{{}", self.comment) } else { format!(") {{{}\n{}}}", self.comment, self.indent) }
            } else {
                format!(") {tail}{}", self.comment)
            };
            return self.replace(&before, &after);
        }
        self.body(&header, tail)
    }

    /// `do`: a block and an empty `while ()` with the caret in it, as
    /// IntelliJ's `DoWhileConditionFixer`; `do {` whose block closes
    /// without a `while` gets one after its `}`, an empty one the caret.
    /// `None` when the loop is whole: the caret goes into the block.
    fn do_while(&self, after: &str) -> Option<Edited> {
        let end = if self.kotlin { ")" } else { ");" };
        match after {
            "" => Some(self.replace(&format!("{}do {{{}\n{}}} while (", self.indent, self.comment, self.indent), end)),
            "{" => match self.closing_brace() {
                None => Some(self.replace(&format!("{}do {{{}\n{}}} while (", self.indent, self.comment, self.indent), end)),
                Some(close) => {
                    let line = &self.text[close.clone()];
                    let tail = line.trim_start()[1..].trim();
                    let tail = tail[..code_end(tail)].trim_end();
                    let condition = tail.strip_prefix("while").map(str::trim_start);
                    let empty = condition.is_some_and(|c| c.is_empty() || c.strip_prefix('(').and_then(|c| c.trim_start().strip_prefix(')')).is_some());
                    if tail.is_empty() || empty {
                        // `}` keeps what follows it after the new `while ()`.
                        let rest = &line[line.len() - line.trim_start().len() + 1..];
                        let rest = rest.trim_start();
                        let rest = rest.strip_prefix("while").map_or(rest, |r| {
                            let r = r.trim_start();
                            let r = r.strip_prefix('(').map_or(r, |r| r.trim_start().strip_prefix(')').unwrap_or(r));
                            r.trim_start().strip_prefix(';').unwrap_or(r)
                        });
                        let rest = if rest.trim().is_empty() { String::new() } else { format!(" {}", rest.trim()) };
                        let before = format!("{}}} while (", self.indent);
                        let mut text = String::with_capacity(self.text.len() + 16);
                        text.push_str(&self.text[..close.start]);
                        text.push_str(&before);
                        text.push_str(end);
                        text.push_str(&rest);
                        text.push_str(&self.text[close.end..]);
                        let caret = close.start + before.len();
                        return Some(Edited { text, selection: caret..caret });
                    }
                    None
                }
            },
            _ => None,
        }
    }

    /// Kotlin's `do while (x)` with no block, and `do` over a body
    /// without braces on the next line (`do` / `    foo()` / `while (x)`):
    /// the loop with its block, as IntelliJ's `KotlinDoWhileFixer`.
    fn kotlin_do(&self, after: &str) -> Option<Edited> {
        if first_word(after) == "while" {
            let cond = paren_condition(after["while".len()..].trim_start())?;
            return Some(self.do_block(self.start, self.end, None, &cond));
        }
        if !after.is_empty() {
            return None;
        }
        let body = self.line_after(self.end)?;
        let code = self.text[body.clone()].trim();
        let opens = code.starts_with(['}', '{', '/', '*', '@']) || first_word(code) == "while" || code.ends_with('{') || ends_open(code);
        if code.is_empty() || opens || code_end(code) < code.len() {
            return None;
        }
        let looped = self.line_after(body.end).and_then(|w| self.while_line(w));
        match looped {
            Some((end, cond)) => Some(self.do_block(self.start, end, Some(body), &cond)),
            None => Some(self.do_block(self.start, body.end, Some(body), "")),
        }
    }

    /// The caret on the `while (x)` of a `do` whose body has no braces.
    fn braceless_do_while(&self, after: &str) -> Option<Edited> {
        let cond = paren_condition(after)?;
        let body = self.line_before(self.start)?;
        let do_line = self.line_before(body.start)?;
        let dl = &self.text[do_line.clone()];
        let same = dl.len() - dl.trim_start().len() == self.indent.len();
        if dl.trim() != "do" || !same || self.text[body.clone()].trim().is_empty() {
            return None;
        }
        Some(self.do_block(do_line.start, self.end, Some(body), &cond))
    }

    /// `do {`, the caret on a new first line in it (or in an empty
    /// condition), `body` moved into it, and `} while (cond)`, replacing
    /// `text[from..to]`.
    fn do_block(&self, from: usize, to: usize, body: Option<std::ops::Range<usize>>, cond: &str) -> Edited {
        let (indent, unit) = (self.indent, self.unit);
        let body = body.map(|b| format!("\n{indent}{unit}{}", self.text[b].trim())).unwrap_or_default();
        let (before, after) = if cond.is_empty() {
            (format!("{indent}do {{{body}\n{indent}}} while ("), ")".to_owned())
        } else {
            (format!("{indent}do {{\n{indent}{unit}"), format!("{body}\n{indent}}} while ({cond})"))
        };
        let mut text = String::with_capacity(self.text.len() + before.len() + after.len());
        text.push_str(&self.text[..from]);
        text.push_str(&before);
        text.push_str(&after);
        text.push_str(&self.text[to..]);
        let caret = from + before.len();
        Edited { text, selection: caret..caret }
    }

    /// `} while (x)` of a Kotlin `do` loop whose condition is written:
    /// the caret goes to a new first line in its block, as IntelliJ does.
    fn into_do_block(&self, after: &str) -> Option<Edited> {
        let inside = after.strip_prefix('(')?;
        let close = matching_paren(inside)?;
        if inside[..close].trim().is_empty() || !inside[close + 1..].trim().is_empty() {
            return None;
        }
        let mut at = self.start;
        while let Some(line) = self.line_before(at) {
            let l = &self.text[line.clone()];
            let depth = l.len() - l.trim_start().len();
            at = line.start;
            if l.trim().is_empty() || depth > self.indent.len() {
                continue;
            }
            let code = l[..code_end(l)].trim();
            if depth < self.indent.len() || first_word(code) != "do" || !code.ends_with('{') {
                return None;
            }
            let before = format!("\n{}{}", self.indent, self.unit);
            let mut text = self.text.to_owned();
            text.insert_str(line.end, &before);
            let caret = line.end + before.len();
            return Some(Edited { text, selection: caret..caret });
        }
        None
    }

    /// The line after the one ending at `end`, without its newline.
    fn line_after(&self, end: usize) -> Option<std::ops::Range<usize>> {
        let from = end + 1;
        (from <= self.text.len() && self.text[end..].starts_with('\n')).then(|| from..self.text[from..].find('\n').map_or(self.text.len(), |i| from + i))
    }

    /// The line before the one starting at `start`, without its newline.
    fn line_before(&self, start: usize) -> Option<std::ops::Range<usize>> {
        (start > 0).then(|| self.text[..start - 1].rfind('\n').map_or(0, |i| i + 1)..start - 1)
    }

    /// The condition of a `while (x)` line at the statement's indent.
    fn while_line(&self, line: std::ops::Range<usize>) -> Option<(usize, String)> {
        let l = &self.text[line.clone()];
        let code = l.trim();
        if l.len() - l.trim_start().len() != self.indent.len() || first_word(code) != "while" {
            return None;
        }
        Some((line.end, paren_condition(code["while".len()..].trim_start())?))
    }

    /// `} while` of a `do` loop: its parentheses, the caret in them.
    fn do_while_condition(&self, after: &str) -> Option<Edited> {
        let empty = after.is_empty() || after == "(" || after.strip_prefix('(').and_then(|c| c.trim_start().strip_prefix(')')).is_some_and(|r| r.trim().trim_end_matches(';').is_empty());
        if !empty {
            return None;
        }
        let end = if self.kotlin { ")" } else { ");" };
        Some(self.replace(&format!("{}}} while (", self.indent), &format!("{end}{}", self.comment)))
    }

    /// `try {`, `else {`, `init {`.
    fn bare_block(&self, prefix: &str, word: &str, after: &str) -> Edited {
        self.body(&format!("{prefix}{word}"), after)
    }

    /// After a header: a new block, into an existing one, or (a one-line
    /// body such as `if (x) return`) a new line.
    fn body(&self, header: &str, tail: &str) -> Edited {
        match tail {
            "" => self.block(header),
            "{" => self.open_brace(&format!("{header} {{")),
            _ => {
                let (mut tail, mut modified) = close_open(tail);
                if !self.kotlin && needs_semicolon(&tail) {
                    tail.push(';');
                    modified = true;
                }
                if modified {
                    return self.replace(&format!("{}{header} {tail}", self.indent), &self.comment);
                }
                self.new_line_after(&format!("{}{header} {tail}{}", self.indent, self.comment))
            }
        }
    }

    fn function(&self, code: &str, bodiless: bool) -> Edited {
        // An anonymous `fun (p: Int)` is written `fun(p: Int)`.
        let code = &code.replacen("fun (", "fun(", 1);
        let (code, params_closed) = match code.find('(') {
            Some(open) => match matching_paren(&code[open + 1..]) {
                Some(close) => (code.to_owned(), code[open + 1 + close + 1..].trim_start().to_owned()),
                None => (close_open(code).0, String::new()),
            },
            // `fun Int.other` takes `()`.
            None if !code.contains(['=', '{', ':']) => (format!("{code}()"), String::new()),
            None => (code.to_owned(), String::new()),
        };
        let tail = if code.contains('(') { params_closed } else { String::new() };
        // An expression body, or one already there.
        if tail.contains('=') || tail.contains('}') {
            return self.new_line_after(&format!("{}{code}{}", self.indent, self.comment));
        }
        if code.ends_with('{') {
            return self.open_brace(&code);
        }
        if bodiless {
            if !self.kotlin && needs_semicolon(&code) {
                return self.replace(&format!("{}{code};", self.indent), &self.comment);
            }
            return self.new_line_after(&format!("{}{code}{}", self.indent, self.comment));
        }
        self.block(&code)
    }

    fn class(&self, code: &str) -> Edited {
        let code = close_open(code).0;
        if code.ends_with('{') {
            return self.open_brace(&code);
        }
        if code.contains('{') {
            return self.new_line_after(&format!("{}{code}{}", self.indent, self.comment));
        }
        self.block(&code)
    }

    /// A plain statement: close what's open, Java's `;`; the caret at its
    /// end when anything changed, else on a new line.
    fn simple(&self, code: &str) -> Edited {
        if code.ends_with('{') {
            return self.open_brace(code);
        }
        let continues = self.next_line().is_some_and(continues_statement);
        if self.kotlin && !continues && code.ends_with(['(', ',']) && self.next_line().is_none_or(|l| l.trim_start().starts_with('}')) {
            // `foo(` / `foo(1,` ending the statement: closed, the caret
            // before the `)` (IntelliJ's `KotlinMissingArgumentFixer`
            // drops the trailing comma).
            let base = code.strip_suffix(',').unwrap_or(code).trim_end();
            let (closed, modified) = close_open(base);
            if modified {
                return self.replace(&format!("{}{base}", self.indent), &format!("{}{}", &closed[base.len()..], self.comment));
            }
        }
        let open_at_end = code.ends_with(',') || self.kotlin && code.ends_with(['(', '[']);
        if continues || open_at_end {
            return self.new_line_after(&self.text[self.start..self.end]);
        }
        let (mut fixed, mut modified) = close_open(code);
        if !self.kotlin {
            let case = first_word(&fixed) == "case" || fixed == "default" || fixed == "default:";
            if case && !fixed.contains("->") {
                return self.label(&fixed);
            }
            if let Some((lhs, op)) = trailing_assignment(&fixed) {
                // `int x =`: the caret after `= `, before the `;`.
                return self.replace(&format!("{}{lhs} {op} ", self.indent), &format!(";{}", self.comment));
            }
            if fixed == "return" && self.returns_value() == Some(true) {
                return self.replace(&format!("{}return", self.indent), &format!(";{}", self.comment));
            }
            if needs_semicolon(&fixed) {
                fixed.push(';');
                modified = true;
            }
        }
        if fixed.ends_with('{') {
            return self.open_brace(&fixed);
        }
        if modified {
            return self.replace(&format!("{}{fixed}", self.indent), &self.comment);
        }
        if !self.kotlin && matches!(first_word(&fixed), "return" | "throw") {
            if let Some(done) = self.leave_block(&format!("{}{fixed}{}", self.indent, self.comment)) {
                return done;
            }
        }
        self.new_line_after(&format!("{}{fixed}{}", self.indent, self.comment))
    }

    /// A Kotlin property's `get(` / `set(`: its parentheses (`set`'s
    /// parameter named `value` when empty) and a block, as IntelliJ's
    /// `KotlinPropertyAccessorBodyFixer` and `KotlinPropertySetterParameterFixer`.
    fn accessor(&self, code: &str) -> Option<Edited> {
        let modifiers = ["private", "protected", "internal", "public", "override", "inline", "external"];
        let mut rest = code;
        while modifiers.contains(&first_word(rest)) {
            rest = rest[first_word(rest).len()..].trim_start();
        }
        let word = first_word(rest);
        let inside = rest[word.len()..].trim_start().strip_prefix('(')?;
        if !matches!(word, "get" | "set") || !self.in_property() {
            return None;
        }
        let (params, tail) = match matching_paren(inside) {
            Some(close) => (inside[..close].trim(), inside[close + 1..].trim()),
            None => (inside.trim(), ""),
        };
        let params = if word == "set" && params.is_empty() { "value" } else { params };
        let header = format!("{}{word}({params})", &code[..code.len() - rest.len()]);
        match tail {
            "" => Some(self.block(&header)),
            "{" => Some(self.open_brace(&format!("{header} {{"))),
            _ => None,
        }
    }

    /// Whether the line is under a `val` / `var` declaration: the first
    /// line above that is less indented declares a property.
    fn in_property(&self) -> bool {
        let depth = self.indent.len();
        self.text[..self.start]
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .find(|l| l.len() - l.trim_start().len() < depth)
            .is_some_and(|l| l.split_whitespace().take_while(|w| !w.contains(['=', ':', '('])).any(|w| w == "val" || w == "var"))
    }

    /// A switch label: its `:` and a new line in its branch, or (when the
    /// other labels use `->`) ` -> {` and a block, as IntelliJ's
    /// `SwitchLabelColonFixer`.
    fn label(&self, code: &str) -> Edited {
        let code = code.strip_suffix(':').unwrap_or(code).trim_end();
        let depth = self.indent.len();
        let siblings = |lines: &mut dyn Iterator<Item = &str>| {
            lines
                .filter(|l| !l.trim().is_empty())
                .take_while(|l| l.len() - l.trim_start().len() >= depth)
                .filter(|l| l.len() - l.trim_start().len() == depth)
                .any(|l| first_word(l.trim_start()) == "case" && l.contains("->"))
        };
        let arrows = siblings(&mut self.text[..self.start].lines().rev()) || siblings(&mut self.text[self.end..].lines().skip(1));
        if arrows {
            return self.block(&format!("{code} ->"));
        }
        self.replace(&format!("{}{code}:{}\n{}{}", self.indent, self.comment, self.indent, self.unit), "")
    }

    /// Whether the method around the caret returns a value: `Some(false)`
    /// for `void` (and constructors), `None` inside a lambda or when no
    /// method header is found.
    fn returns_value(&self) -> Option<bool> {
        let mut depth = self.indent.len();
        for l in self.text[..self.start].lines().rev() {
            let d = l.len() - l.trim_start().len();
            if l.trim().is_empty() || d >= depth {
                continue;
            }
            depth = d;
            let code = l[..code_end(l)].trim();
            if code.contains("->") || code.contains(" new ") && code.ends_with('{') {
                return None;
            }
            if java_method(code) {
                let head = &code[..code.find('(').unwrap_or(code.len())];
                let words: Vec<&str> = head.split_whitespace().collect();
                let modifiers = ["public", "protected", "private", "static", "final", "synchronized", "abstract", "native", "default", "strictfp"];
                let typed = words.iter().filter(|w| !modifiers.contains(w) && !w.starts_with('@')).count() >= 2;
                return Some(typed && !words.contains(&"void"));
            }
            if depth == 0 {
                return None;
            }
        }
        None
    }

    /// After a complete `return` / `throw` that is the last thing in its
    /// block, the caret goes past the block's `}` (IntelliJ's
    /// `LeaveCodeBlockEnterProcessor`): onto the blank line after it when
    /// there is one, else a new line.
    fn leave_block(&self, line: &str) -> Option<Edited> {
        let close = self.next_line()?;
        let d = close.len() - close.trim_start().len();
        if !close.trim_start().starts_with('}') || d >= self.indent.len() || close.trim() != "}" {
            return None;
        }
        let close_start = self.end + 1 + self.text[self.end + 1..].find(close)?;
        let close_end = close_start + close.len();
        let mut text = String::with_capacity(self.text.len() + line.len() + 1);
        text.push_str(&self.text[..self.start]);
        text.push_str(line);
        let shift = text.len() as isize - self.end as isize;
        text.push_str(&self.text[self.end..]);
        let close_end = (close_end as isize + shift) as usize;
        let after = &text[close_end..];
        let blank = after.strip_prefix('\n').and_then(|a| {
            let l = &a[..a.find('\n').unwrap_or(a.len())];
            (l.trim().is_empty() && a.len() > l.len()).then_some(l.len())
        });
        let caret = match blank {
            Some(len) => close_end + 1 + len,
            None => {
                let indent = &close[..d];
                text.insert_str(close_end, &format!("\n{indent}"));
                close_end + 1 + indent.len()
            }
        };
        Some(Edited { text, selection: caret..caret })
    }

    /// `header {`, a blank line in it with the caret, and `}`.
    fn block(&self, header: &str) -> Edited {
        let before = format!("{}{header} {{{}\n{}{}", self.indent, self.comment, self.indent, self.unit);
        self.replace(&before, &format!("\n{}}}", self.indent))
    }

    /// A line ending in `{`: a new first line in the block, closing it
    /// first when the block has no `}` yet.
    fn open_brace(&self, line: &str) -> Edited {
        let before = format!("{}{line}{}\n{}{}", self.indent, self.comment, self.indent, self.unit);
        if self.brace_closed() {
            return self.replace(&before, "");
        }
        self.replace(&before, &format!("\n{}}}", self.indent))
    }

    /// Whether the block opened at the end of the line is closed: the next
    /// line not deeper than this one is a `}` at the same indentation.
    fn brace_closed(&self) -> bool {
        self.closing_brace().is_some()
    }

    /// The line (its byte range) closing the block opened at the end of
    /// the line, as `brace_closed` finds it.
    fn closing_brace(&self) -> Option<std::ops::Range<usize>> {
        let depth = self.indent.len();
        let mut at = self.end;
        for l in self.text[self.end..].split('\n').skip(1) {
            at += 1;
            let range = at..at + l.len();
            at += l.len();
            if l.trim().is_empty() {
                continue;
            }
            let d = l.len() - l.trim_start().len();
            if d > depth {
                continue;
            }
            return (d == depth && l.trim_start().starts_with('}')).then_some(range);
        }
        None
    }

    fn next_line(&self) -> Option<&str> {
        self.text[self.end..].split('\n').skip(1).find(|l| !l.trim().is_empty())
    }

    /// Whether the enclosing type is an interface: the first line above that
    /// is less indented and opens a block.
    fn in_interface(&self) -> bool {
        let depth = self.indent.len();
        self.text[..self.start]
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .find(|l| l.len() - l.trim_start().len() < depth && l.trim_end().ends_with('{'))
            .is_some_and(|l| l.split_whitespace().any(|w| w == "interface"))
    }

    /// Whether the line is directly in a Kotlin `when { … }`: the nearest
    /// line above it that is less indented opens that block.
    fn in_when(&self) -> bool {
        let depth = self.indent.len();
        self.text[..self.start]
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .find(|l| l.len() - l.trim_start().len() < depth)
            .is_some_and(|l| {
                let code = l[..code_end(l)].trim_end();
                code.ends_with('{') && code.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == "when")
            })
    }

    /// A `when` branch: `1`, `1, 2`, `is A`, `else` or `1 ->` gets
    /// `-> {` and a block; one with a body is a statement as any other.
    fn when_entry(&self, code: &str) -> Option<Edited> {
        // The end of a branch's body (`Library(` … `)`), not a condition.
        if code.starts_with([')', ']', '}']) {
            return None;
        }
        match code.split_once("->") {
            Some((condition, body)) => match body.trim() {
                "" => Some(self.block(&format!("{} ->", condition.trim_end()))),
                "{" => Some(self.open_brace(&format!("{} -> {{", condition.trim_end()))),
                _ => None,
            },
            // Unfinished: `1 -`, `1,`.
            None if code.ends_with(['-', ',', '(', '[']) => None,
            None => Some(self.block(&format!("{} ->", close_open(code).0))),
        }
    }

    /// The line replaced by `before` + `after`, the caret between them.
    fn replace(&self, before: &str, after: &str) -> Edited {
        let mut text = String::with_capacity(self.text.len() + before.len() + after.len());
        text.push_str(&self.text[..self.start]);
        text.push_str(before);
        text.push_str(after);
        text.push_str(&self.text[self.end..]);
        let caret = self.start + before.len();
        Edited { text, selection: caret..caret }
    }

    /// The line as `line`, and a new line after it at its indentation
    /// (deeper after an opening bracket).
    fn new_line_after(&self, line: &str) -> Edited {
        let deeper = line[..code_end(line)].trim_end().ends_with(['{', '(', '[']);
        let before = format!("{line}\n{}{}", self.indent, if deeper { self.unit } else { "" });
        self.replace(&before, "")
    }
}

/// A line that carries on the statement above it.
fn continues_statement(line: &str) -> bool {
    let l = line.trim_start();
    if l.starts_with("//") || l.starts_with("/*") {
        return false;
    }
    l.starts_with([')', ']', '.', '?', ':', '+', '-', '*', '/', '|', '&']) || l.starts_with("->")
}

/// The start of the line above `line_start` whose `(` or `[` is still
/// open at it, the outermost one; looking up through lines that don't
/// end a statement or a block (`;`, `{`, `}`) or hold a `//` comment, and
/// that the line below goes on from: an unfinished line above a whole
/// statement isn't part of it.
fn statement_start(text: &str, line_start: usize) -> Option<usize> {
    let (mut open, mut most, mut found) = (0i32, 0i32, None);
    let mut end = line_start;
    let mut below = &text[line_start..line_end(text, line_start)];
    for _ in 0..50 {
        if end == 0 {
            break;
        }
        let start = text[..end - 1].rfind('\n').map_or(0, |i| i + 1);
        let line = &text[start..end - 1];
        let code = line.trim();
        if code.is_empty() || code_end(line) < line.trim_end().len() || code.ends_with([';', '{', '}']) || code.starts_with(['@', '*']) {
            break;
        }
        let goes_on = ends_open(code) || code.ends_with(['?', ':', '*', '/', '<', '>', '&', '|']);
        if !goes_on && !continues_statement(below) {
            break;
        }
        below = line;
        open += bracket_balance(code);
        if open > most {
            (most, found) = (open, Some(start));
        }
        end = start;
    }
    found
}

/// The end of the statement that starts at `top` and goes on below the
/// line ending at `end`: down through the lines inside its still open
/// parentheses, after an operator or a comma, and the ones that carry it
/// on (`.bar()`, `)`), to one that closes it. A blank line, a `}` line or
/// the end of the text also ends it. `None` when that isn't clear: a
/// comment before it ends, or a block (`{`, `;`, `}`) while a parenthesis
/// is still open.
fn statement_end(text: &str, top: usize, end: usize) -> Option<usize> {
    let lines = &text[top..end];
    // Nor where a raw string starts: where it ends isn't looked for.
    if lines.split('\n').any(|l| code_end(l) < l.trim_end().len() || l.contains("\"\"\"")) {
        return None;
    }
    let mut open: i32 = lines.split('\n').map(|l| bracket_balance(l.trim())).sum();
    let first = end;
    let mut end = end;
    // Nothing below (`if (|` at the end): the caret's line is the statement.
    let ended = |end: usize| (end == first || !ends_open(&text[top..end])).then_some(end);
    for _ in 0..50 {
        if end >= text.len() {
            return ended(end);
        }
        let next_end = text[end + 1..].find('\n').map_or(text.len(), |i| end + 1 + i);
        let line = &text[end + 1..next_end];
        let code = line.trim();
        if code.is_empty() || code.starts_with('}') {
            return ended(end);
        }
        if open <= 0 && !continues_statement(line) && !ends_open(&text[top..end]) {
            return Some(end);
        }
        // A comment, or a whole statement or block that can't be part of
        // the caret's line (`foo(|` / `bar();`): the caret's line is the
        // statement when nothing was taken in yet.
        if code.starts_with(['@', '*']) || code.starts_with("//") || code.starts_with("/*") || code.contains("\"\"\"") {
            return (end == first).then_some(end);
        }
        let before = end;
        open += bracket_balance(&line[..code_end(line)]);
        end = next_end;
        let last = line[..code_end(line)].trim_end();
        if last.ends_with([';', '{', '}']) {
            return if open == 0 { Some(end) } else { (before == first).then_some(first) };
        }
        if code_end(line) < line.trim_end().len() {
            // A comment may only close the statement's last line.
            return (open == 0 && !ends_open(last) && !text[end..].split('\n').nth(1).is_some_and(continues_statement)).then_some(end);
        }
    }
    None
}

/// Whether code ending this way goes on: an open parenthesis or bracket,
/// a comma, a `.`, or a binary operator (`&&`, `+`, `=`).
fn ends_open(code: &str) -> bool {
    let c = code.trim_end();
    c.ends_with(['(', '[', ',', '.', '='])
        || c.ends_with("&&")
        || c.ends_with("||")
        || c.ends_with('+') && !c.ends_with("++")
        || c.ends_with('-') && !c.ends_with("--")
}

/// `x =` (or `x +=`) at the end: what's before the operator and the
/// operator.
fn trailing_assignment(code: &str) -> Option<(&str, &str)> {
    if !code.ends_with('=') {
        return None;
    }
    let op_start = code.trim_end_matches(['=', '+', '-', '*', '/', '%', '&', '|', '^', '<', '>', '!']).len();
    let lhs = code[..op_start].trim_end();
    (!lhs.is_empty()).then(|| (lhs, &code[op_start..]))
}

/// What's in `(x)` (or an unclosed `(x`); empty for nothing or `()`.
/// `None` when something other than a condition follows.
fn paren_condition(after: &str) -> Option<String> {
    if after.is_empty() {
        return Some(String::new());
    }
    let inside = after.strip_prefix('(')?;
    match matching_paren(inside) {
        Some(close) => inside[close + 1..].trim().is_empty().then(|| inside[..close].trim().to_owned()),
        None => Some(inside.trim().to_owned()),
    }
}

/// Opening minus closing parentheses and brackets, outside strings.
fn bracket_balance(code: &str) -> i32 {
    let b = code.as_bytes();
    let (mut balance, mut quote, mut i) = (0, None, 0);
    while i < b.len() {
        match (quote, b[i]) {
            (Some(_), b'\\') => i += 1,
            (Some(q), c) if c == q => quote = None,
            (None, b'"' | b'\'') => quote = Some(b[i]),
            (None, b'(' | b'[') => balance += 1,
            (None, b')' | b']') => balance -= 1,
            _ => {}
        }
        i += 1;
    }
    balance
}

fn first_word(s: &str) -> &str {
    let end = s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len());
    &s[..end]
}

/// Where a `//` comment starts on the line, outside strings; the line's
/// length when there is none.
fn code_end(line: &str) -> usize {
    let b = line.as_bytes();
    let mut quote = None;
    let mut i = 0;
    while i < b.len() {
        match (quote, b[i]) {
            (Some(_), b'\\') => i += 1,
            (Some(q), c) if c == q => quote = None,
            (None, b'"' | b'\'') => quote = Some(b[i]),
            (None, b'/') if b.get(i + 1) == Some(&b'/') => return i,
            _ => {}
        }
        i += 1;
    }
    line.len()
}

/// The offset of the `)` closing a `(` just before `s`, if on this line.
fn matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match (quote, b[i]) {
            (Some(_), b'\\') => i += 1,
            (Some(q), c) if c == q => quote = None,
            (None, b'"' | b'\'') => quote = Some(b[i]),
            (None, b'(') => depth += 1,
            (None, b')') if depth == 0 => return Some(i),
            (None, b')') => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// `code` with its unclosed string, brackets and parentheses closed, and
/// whether anything was added.
fn close_open(code: &str) -> (String, bool) {
    let b = code.as_bytes();
    let mut stack = Vec::new();
    let mut quote = None;
    let mut i = 0;
    while i < b.len() {
        match (quote, b[i]) {
            (Some(_), b'\\') => i += 1,
            (Some(q), c) if c == q => quote = None,
            (None, b'"' | b'\'') => quote = Some(b[i]),
            (None, b'(') => stack.push(')'),
            (None, b'[') => stack.push(']'),
            (None, b')' | b']') => {
                stack.pop();
            }
            _ => {}
        }
        i += 1;
    }
    let mut out = code.to_owned();
    if let Some(q) = quote {
        out.push(q as char);
    }
    while let Some(c) = stack.pop() {
        out.push(c);
    }
    let modified = out.len() != code.len();
    (out, modified)
}

/// A Java statement that should end in `;`.
fn needs_semicolon(code: &str) -> bool {
    let ends = [";", "{", "}", ",", "(", "[", "+", "-", "*", "/", "&&", "||", "=", ".", "?", ":", "->", "&", "|"];
    !ends.iter().any(|e| code.ends_with(e)) || code.ends_with("++") || code.ends_with("--")
}

/// A Java method or constructor declaration: a type (or modifiers) and a
/// name before the parameters, not a call or assignment.
fn java_method(code: &str) -> bool {
    let Some(open) = code.find('(') else { return false };
    let head = &code[..open];
    if head.contains(['=', '.']) || head.trim().is_empty() {
        return false;
    }
    // Generic types: `Map<K, V> name(`.
    let mut depth = 0;
    let flat: String = head
        .chars()
        .filter(|c| {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            depth == 0 && *c != '>'
        })
        .collect();
    let words: Vec<&str> = flat.split_whitespace().filter(|w| !w.starts_with('@')).collect();
    words.len() >= 2 && !["return", "new", "throw", "else", "case", "assert", "yield", "await"].contains(&words[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the caret, before and after.
    fn check(style: ImportStyle, before: &str, after: &str) {
        let caret = before.find('|').unwrap();
        let text = before.replacen('|', "", 1);
        let got = complete(style, &text, caret, "    ");
        let mut shown = got.text.clone();
        shown.insert(got.selection.start, '|');
        assert_eq!(shown, after, "\nbefore:\n{before}");
    }

    fn kt(before: &str, after: &str) {
        check(ImportStyle::Kotlin, before, after);
    }

    fn java(before: &str, after: &str) {
        check(ImportStyle::Java, before, after);
    }

    #[test]
    fn leaves_an_unfinished_line_above_alone() {
        check(ImportStyle::Java, "  while (a < 10\n  use(of(a|\n  return\n", "  while (a < 10\n  use(of(a));|\n  return\n");
        check(ImportStyle::Kotlin, "  if (a > 0\n  println(listOf(a|\n", "  if (a > 0\n  println(listOf(a))|\n");
        // A line the one above goes on to is still completed with it.
        check(ImportStyle::Java, "  use(a,\n      b|\n", "  use(a,\n      b);|\n");
        check(ImportStyle::Java, "  use(flag ?\n      b|\n", "  use(flag ?\n      b);|\n");
    }

    #[test]
    fn kotlin_conditions() {
        kt("if |\n", "if (|) {\n}\n");
        kt("if|\n\nreturn true\n", "if (|) {\n}\n\nreturn true\n");
        kt("if (|\n", "if (|) {\n}\n");
        kt("if (true|) {\n}\n", "if (true) {\n    |\n}\n");
        kt("if (true) {|\n", "if (true) {\n    |\n}\n");
        kt("if (true|) {\n    println()\n}\n", "if (true) {\n    |\n    println()\n}\n");
        kt("if (true) |println()\n", "if (true) println()\n|\n");
        kt("if (x > 1|\n", "if (x > 1) {\n    |\n}\n");
        kt("while |\n", "while (|) {\n}\n");
        kt("for |\n", "for (|) {\n}\n");
        kt("when |\n", "when {\n    |\n}\n");
        kt("when (true|) {\n}\n", "when (true) {\n    |\n}\n");
        kt("    if (a) {\n    } else|\n", "    if (a) {\n    } else {\n        |\n    }\n");
        kt("if (a) {\n} else println()|\n", "if (a) {\n} else println()\n|\n");
        kt("if (a) {\n} else if (b|\n", "if (a) {\n} else if (b) {\n    |\n}\n");
        kt("try|\n", "try {\n    |\n}\n");
        kt("try {\n} catch|\n", "try {\n} catch (|) {\n}\n");
    }

    #[test]
    fn kotlin_when_entries() {
        kt("when (i) {\n    1|\n}\n", "when (i) {\n    1 -> {\n        |\n    }\n}\n");
        kt("when (i) {\n    1, 2|, 3\n}\n", "when (i) {\n    1, 2, 3 -> {\n        |\n    }\n}\n");
        kt("when (i) {\n    1 |\n}\n", "when (i) {\n    1 -> {\n        |\n    }\n}\n");
        kt("when (i) {\n    1 ->|\n}\n", "when (i) {\n    1 -> {\n        |\n    }\n}\n");
        kt("when (i) {\n    1 -> |\n}\n", "when (i) {\n    1 -> {\n        |\n    }\n}\n");
        kt("val s = when (x) {\n    is A|\n    else -> 0\n}\n", "val s = when (x) {\n    is A -> {\n        |\n    }\n    else -> 0\n}\n");
        kt("when {\n    else|\n}\n", "when {\n    else -> {\n        |\n    }\n}\n");
        kt("when (i) {\n    1 -> foo(1|\n}\n", "when (i) {\n    1 -> foo(1)|\n}\n");
        kt("when (i) {\n    1 -> {\n        foo()|\n    }\n}\n", "when (i) {\n    1 -> {\n        foo()\n        |\n    }\n}\n");
        kt("when (true|) {\n    false -> println(\"false\")\n}\n", "when (true) {\n    |\n    false -> println(\"false\")\n}\n");
        kt("when (|)\n", "when (|) {\n}\n");
    }

    #[test]
    fn kotlin_declarations() {
        kt("fun test|()\n", "fun test() {\n    |\n}\n");
        kt("fun (p: Int, s: String|\n", "fun(p: Int, s: String) {\n    |\n}\n");
        kt("class Some {\n    abstract fun (|p: Int)\n}\n", "class Some {\n    abstract fun(p: Int)\n    |\n}\n");
        kt("class Some {\n    fun test(|p: Int) = 1\n}\n", "class Some {\n    fun test(p: Int) = 1\n    |\n}\n");
        kt("fun Int.other|\n", "fun Int.other() {\n    |\n}\n");
        kt("fun test(){|}\n", "fun test(){}\n|\n");
        kt("class Foo|\n", "class Foo {\n    |\n}\n");
        kt("interface Repo {\n    suspend fun load(id: String|\n}\n", "interface Repo {\n    suspend fun load(id: String)\n    |\n}\n");
    }

    #[test]
    fn kotlin_statements() {
        kt("fun t() {\n    foo(1|\n}\n", "fun t() {\n    foo(1)|\n}\n");
        kt("fun t() {\n    foo(1)|\n}\n", "fun t() {\n    foo(1)\n    |\n}\n");
        kt("val s = listOf(\"a|\n", "val s = listOf(\"a\")|\n");
        kt("fun foo() {}\n|", "fun foo() {}\n\n|");
        kt("foo(a, // why|\n", "foo(a, // why\n|\n");
        kt("items.forEach {|\n", "items.forEach {\n    |\n}\n");
        kt("foo(1| // one\n", "foo(1)| // one\n");
        kt("call(\n    a,|\n    b\n)\n", "call(\n    a,\n    |\n    b\n)\n");
    }

    #[test]
    fn java_statements() {
        java("    System.out.println(\"x\"|\n", "    System.out.println(\"x\");|\n");
        java("    int x = 1|\n", "    int x = 1;|\n");
        java("    int x = 1;|\n", "    int x = 1;\n    |\n");
        java("    return x|\n", "    return x;|\n");
        java("    if (x|\n", "    if (x) {\n        |\n    }\n");
        java("    for (int i = 0; i < n; i++|\n", "    for (int i = 0; i < n; i++) {\n        |\n    }\n");
        java("    void run|()\n", "    void run() {\n        |\n    }\n");
        java("    public Foo(int x|\n", "    public Foo(int x) {\n        |\n    }\n");
        java("interface A {\n    void run(|\n}\n", "interface A {\n    void run();|\n}\n");
        java("interface A {\n    void run();|\n}\n", "interface A {\n    void run();\n    |\n}\n");
        java("    case 1|\n", "    case 1:\n        |\n");
        java("    do {\n    } while (x|\n", "    do {\n    } while (x);|\n");
        java("    foo(a,\n        b|\n    );\n", "    foo(a,\n        b\n    );\n    |\n");
        java("class Foo|\n", "class Foo {\n    |\n}\n");
        java("    @Override|\n", "    @Override\n    |\n");
    }

    #[test]
    fn do_while_loops() {
        java("    do|\n", "    do {\n    } while (|);\n");
        java("    do |\n", "    do {\n    } while (|);\n");
        java("    do| {\n        foo();\n    }\n", "    do {\n        foo();\n    } while (|);\n");
        java("    do| {\n    } while ();\n", "    do {\n    } while (|);\n");
        java("    do| {\n    } while (x);\n", "    do {\n        |\n    } while (x);\n");
        java("    do {\n        foo();\n    } while|\n", "    do {\n        foo();\n    } while (|);\n");
        java("    do {\n    } while (|\n", "    do {\n    } while (|);\n");
        java("    do {\n    } while (x|\n", "    do {\n    } while (x);|\n");
        kt("do|\n", "do {\n} while (|)\n");
        kt("do| {\n    println(hi)\n}\n", "do {\n    println(hi)\n} while (|)\n");
        kt("do| {\n} while ()\n", "do {\n} while (|)\n");
        kt("do| {\n} while (true)\n", "do {\n    |\n} while (true)\n");
        kt("do {\n    println(\"some\")\n} while|\n", "do {\n    println(\"some\")\n} while (|)\n");
    }

    #[test]
    fn statements_over_several_lines() {
        java("    foo(a,\n        b|\n", "    foo(a,\n        b);|\n");
        java("    int x = max(a,\n            min(b,\n                c|\n", "    int x = max(a,\n            min(b,\n                c));|\n");
        java("    if (a &&\n        b|\n", "    if (a &&\n        b) {\n        |\n    }\n");
        java("    if (a &&\n        b) {|\n", "    if (a &&\n        b) {\n        |\n    }\n");
        java("    void run(int a,\n             int b|\n", "    void run(int a,\n             int b) {\n        |\n    }\n");
        java("    foo();\n    bar(1|\n", "    foo();\n    bar(1);|\n");
        kt("    foo(a,\n        b|\n", "    foo(a,\n        b)|\n");
        kt("    val x = listOf(\n        1,\n        2|\n", "    val x = listOf(\n        1,\n        2)|\n");
        // A comment above keeps it to the caret's line.
        java("    foo(a, // x\n        b|\n", "    foo(a, // x\n        b;|\n");
    }

    #[test]
    fn whole_code_only_gets_a_new_line() {
        // The caret at the end of the line that starts with `at`.
        let check = |style: ImportStyle, text: &str, at: &str| {
            let caret = text.find(at).unwrap() + at.len();
            let out = complete(style, text, caret, "    ").text;
            let lines = |s: &str| s.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n");
            assert_eq!(lines(&out), lines(text), "{at}");
        };
        let kotlin = "@Composable\nfun Screen(\n    @Preview(name = \"a\")\n    onClick: (String) -> Unit,\n    modifier: Modifier,\n) {\n    val flow = combine(a, b) { x, y ->\n        x\n    }.map {\n        it\n    }\n        .stateIn(\n            scope = scope,\n        )\n    when (state) {\n        null,\n        State.Off,\n        -> Unit\n\n        State.Loading ->\n            Wheel()\n    }\n    val text = \"\"\"\n        see https://a.b\n    \"\"\".trimIndent()\n}\n";
        let more = "fun f(a: Int) {\n    when (a) {\n        1 -> Library(\n            b = {\n                c()\n            },\n            d = d,\n        )\n    }\n    if (a > 0 ||\n        a < -1\n    ) {\n        e()\n    }\n    expect(\n        \"\"\"\n        x\n        \"\"\",\n    )\n}\n";
        for at in ["1 -> Library(", "d = d,", "        )", "if (a > 0 ||", "expect("] {
            check(ImportStyle::Kotlin, more, at);
        }
        for at in ["fun Screen(", "@Preview(name = \"a\")", "-> Unit,", "}.map {", ".stateIn(", "scope = scope,", "null,", "State.Loading ->", "val text = \"\"\"", "https://a.b", "\"\"\".trimIndent()"] {
            check(ImportStyle::Kotlin, kotlin, at);
        }
    }

    #[test]
    fn statements_going_on_below() {
        // The caret on the first or a middle line: the statement is
        // completed as a whole and the caret goes to its end.
        java("    foo(a,|\n        b)\n", "    foo(a,\n        b);|\n");
        java("    foo(a,|\n        b\n", "    foo(a,\n        b);|\n");
        java("    foo(a,|\n        b\n\n    bar();\n", "    foo(a,\n        b);|\n\n    bar();\n");
        java("    foo(a,|\n        b,\n        c)\n    bar();\n", "    foo(a,\n        b,\n        c);|\n    bar();\n");
        java("    foo(a,\n        b,|\n        c)\n", "    foo(a,\n        b,\n        c);|\n");
        java("    foo()|\n        .bar()\n", "    foo()\n        .bar();|\n");
        java("    int x = a|\n        + b\n", "    int x = a\n        + b;|\n");
        java("    int x = a +|\n        b\n    foo();\n", "    int x = a +\n        b;|\n    foo();\n");
        java("    int x =|\n        compute()\n", "    int x =\n        compute();|\n");
        java("    i++|\n    foo();\n", "    i++;|\n    foo();\n");
        java("    if (a &&|\n        b\n", "    if (a &&\n        b) {\n        |\n    }\n");
        java("    if (a &&|\n        b) {\n        foo();\n    }\n", "    if (a &&\n        b) {\n        |\n        foo();\n    }\n");
        java("    void run(int a,|\n             int b)\n", "    void run(int a,\n             int b) {\n        |\n    }\n");
        // Nothing to fix: a new line after the statement, not inside it.
        java("    foo(a,\n        b|\n    );\n", "    foo(a,\n        b\n    );\n    |\n");
        java("    foo(a,|\n        b);\n", "    foo(a,\n        b);\n    |\n");
        // Kotlin starts it at the caret, as IntelliJ's handler does.
        kt("    foo(a,|\n        b)\n", "    foo(a,\n    |\n        b)\n");
        kt("    val x = foo()|\n        .bar()\n", "    val x = foo()\n    |\n        .bar()\n");
        kt("    if (a &&|\n        b\n", "    if (a &&\n        b) {\n        |\n    }\n");
        // Its end isn't clear: only a new line, as before.
        java("    foo(a,|\n\n        b)\n", "    foo(a,\n    |\n\n        b)\n");
        java("    if (a &&|\n        b,\n", "    if (a &&\n    |\n        b,\n");
        java("    foo(a,|\n        bar();\n", "    foo(a,\n    |\n        bar();\n");
        java("    foo(a, // x|\n        b)\n", "    foo(a, // x\n    |\n        b)\n");
        java("    foo(a,|\n        () -> {\n            bar();\n        });\n", "    foo(a,\n    |\n        () -> {\n            bar();\n        });\n");
    }

    #[test]
    fn kotlin_do_while_forms() {
        // After IntelliJ's K2SmartEnterTest.testDoWhile*.
        kt("do {\n} |while (true)\n", "do {\n    |\n} while (true)\n");
        kt("do {\n} while (|true)\n", "do {\n    |\n} while (true)\n");
        kt("do while|\n", "do {\n} while (|)\n");
        kt("do while (true|)\n", "do {\n    |\n} while (true)\n");
        kt("do|\nprintln(\"some\")\n", "do {\n    println(\"some\")\n} while (|)\n");
        kt("do |\nprintln(\"some\")\n", "do {\n    println(\"some\")\n} while (|)\n");
        kt("do println(\"some\") while (true|)\nprintln(\"hi\")\n", "do println(\"some\") while (true)\n|\nprintln(\"hi\")\n");
        kt("do |println(\"some\") while (true)\nprintln(\"hi\")\n", "do println(\"some\") while (true)\n|\nprintln(\"hi\")\n");
        kt("do\n    println()|\nwhile (true)\n", "do\n    println()\n    |\nwhile (true)\n");
        kt("do|\n    println()\nwhile (true)\n", "do {\n    |\n    println()\n} while (true)\n");
        kt("do\n    println()\nwhile |(true)\n", "do {\n    |\n    println()\n} while (true)\n");
        kt("    do {\n        foo()\n    } while (x|)\n", "    do {\n        |\n        foo()\n    } while (x)\n");
        // IntelliJ moves into the block here and leaves `(true` open; the
        // parenthesis is closed instead.
        kt("do {\n    println(\"some\")\n} while (true|\n", "do {\n    println(\"some\")\n} while (true)|\n");
        // A block on the next line, the end of the enclosing one: as before.
        kt("do|\n}\n", "do {\n} while (|)\n}\n");
        // Java keeps its `} while (x);` handling.
        java("    do {\n    } while (x|\n", "    do {\n    } while (x);|\n");
    }

    #[test]
    fn java_cases_after_intellij() {
        // After IntelliJ's codeInsight/completeStatement test data.
        java("        for (int i = 0; i < 100; i++) {\n        }|\n    }\n", "        for (int i = 0; i < 100; i++) {\n        }\n        |\n    }\n");
        java("            case \"asdf|\"\n        }\n", "            case \"asdf\":\n                |\n        }\n");
        java("            default|\n        }\n", "            default:\n                |\n        }\n");
        java("            case 1:|\n        }\n", "            case 1:\n                |\n        }\n");
        java("            case A a -> foo();\n            case B b|\n        }\n", "            case A a -> foo();\n            case B b -> {\n                |\n            }\n        }\n");
        java("        if (o == null) return|\n        foo();\n", "        if (o == null) return;|\n        foo();\n");
        java("    int test=|\n}\n", "    int test = |;\n}\n");
        java("        x +=|\n", "        x += |;\n");
        java("        foo(|\n        // c\n    }\n", "        foo();|\n        // c\n    }\n");
        java("        foo|(\n        foo();\n", "        foo();|\n        foo();\n");
        java("class A {\n    void foo|\n}\n", "class A {\n    void foo(|) {\n    }\n}\n");
        java("interface A {\n    void foo(String s)|\n    Object bar();\n}\n", "interface A {\n    void foo(String s);|\n    Object bar();\n}\n");
        // A complete `return` / `throw` ending a block: out of the block.
        java("        if (x) {\n            return;|\n        }\n    }\n", "        if (x) {\n            return;\n        }\n        |\n    }\n");
        java("        if (x) {\n            throw e;|\n        }\n\n        foo();\n", "        if (x) {\n            throw e;\n        }\n|\n        foo();\n");
        java("        if (x) {\n            return;|\n            foo();\n        }\n", "        if (x) {\n            return;\n            |\n            foo();\n        }\n");
        // `return` in a method that returns a value: the caret before `;`.
        java("    public int foo() {\n        return|\n    }\n", "    public int foo() {\n        return|;\n    }\n");
        java("    void foo() {\n        return|\n    }\n", "    void foo() {\n        return;|\n    }\n");
    }

    #[test]
    fn kotlin_cases_after_intellij() {
        // After IntelliJ's K2SmartEnterTest.
        kt("var a: Int = 0\n    get(|\n", "var a: Int = 0\n    get() {\n        |\n    }\n");
        kt("var a: Int = 0\n    get(|)\n", "var a: Int = 0\n    get() {\n        |\n    }\n");
        kt("var a : Int = 0\n    set(|\n", "var a : Int = 0\n    set(value) {\n        |\n    }\n");
        kt("var a : Int = 0\n    set(v|)\n", "var a : Int = 0\n    set(v) {\n        |\n    }\n");
        kt("var a : Int = 0\n    private set(|) {\n    }\n", "var a : Int = 0\n    private set(value) {\n        |\n    }\n");
        kt("interface I\nval a = object : I|\n", "interface I\nval a = object : I {\n    |\n}\n");
        kt("fun test3() {\n    foo(|\n}\n", "fun test3() {\n    foo(|)\n}\n");
        kt("fun test4() {\n    foo(1,|\n}\n", "fun test4() {\n    foo(1|)\n}\n");
        kt("    when ({|\n    }\n", "    when ({\n        |\n    }\n");
        // Not under a property: `get(` is a call.
        kt("fun f() {\n    get(1|\n}\n", "fun f() {\n    get(1)|\n}\n");
        // A declaration under an accessor left open stays on its own.
        kt("class A {\n    var a: Int = 0\n        set(\n    val o = object : I|\n}\n", "class A {\n    var a: Int = 0\n        set(\n    val o = object : I {\n        |\n    }\n}\n");
    }
}
