//! What a statement or a member being typed breaks: that alone, not the
//! declarations around it. The parser's recovery can lose the class and its
//! other members to one unfinished line (`foo.bar(`, `names.map { it.`,
//! `private String x =`), where IntelliJ's PSI keeps them. The declarations
//! are found in the text, by their keywords, braces and indentation; what
//! the tree doesn't have of them and doesn't parse on its own is blanked,
//! no more than the unfinished line where that does.

use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::lang::Lang;
use super::nav::comments_and_strings;
use super::symbols::{KOTLIN_DECLARATION_KEYWORDS, KOTLIN_MODIFIERS, blank_line, parse_fresh};

/// `text` with what is unfinished in it blanked (spaces, so every position
/// holds). None when `tree`, its parse, has all the declarations, or none
/// is broken.
pub(super) fn blanked(lang: Lang, text: &str, tree: &Tree) -> Option<String> {
    let mut out: Option<Vec<u8>> = None;
    let sound = Sound::of(tree.root_node());
    for piece in pieces(lang, text) {
        let (at, repaired) = match piece {
            Piece::Body(at) if sound.has(&at) || in_tree(tree.root_node(), &at) => continue,
            Piece::Body(at) => (at.clone(), repaired(lang, &text[at], 0)),
            Piece::Declaration { code, .. } if !nameless(lang, &text[code.clone()]) && sound.kept_apart(tree.root_node(), &code) => continue,
            Piece::Declaration { mut code, whole } => {
                // Room for a `;`, on the next line if need be.
                if lang == Lang::Java {
                    let after = &text.as_bytes()[code.end..];
                    let breaks = after.iter().take_while(|c| matches!(c, b'\n' | b'\r')).count();
                    if matches!(after.get(breaks), Some(b' ' | b'\t')) {
                        code.end += breaks + 1;
                    }
                }
                (code.clone(), finished(lang, &text[code], whole))
            }
            Piece::Unclosed { start, open, end } => {
                let mut bytes = text.as_bytes()[start..end].to_vec();
                blank(&mut bytes[open - start..]);
                if lang == Lang::Java {
                    bytes[open - start] = b';';
                }
                (start..end, Some(bytes))
            }
        };
        if let Some(repaired) = repaired {
            out.get_or_insert_with(|| text.as_bytes().to_vec())[at].copy_from_slice(&repaired);
        }
    }
    String::from_utf8(out?).ok()
}

/// Whether a line of Kotlin ends with what the next, a declaration, can't
/// go on from: `val x =`, `private val`. The grammar can take the
/// declaration's keyword for a name, and has no error then.
pub(super) fn cut_short(text: &str) -> bool {
    let mut open = false;
    for line in text.split('\n') {
        // Every file's every line: the ends first, they tell most of them.
        let line = line.trim_ascii_end();
        let ends = match line.as_bytes().last() {
            Some(b':' | b'=' | b'.') => true,
            Some(b'l' | b'r' | b'n') => nameless(Lang::Kotlin, line),
            Some(_) => false,
            None => continue,
        };
        if !open && !ends {
            continue;
        }
        let line = line.trim_ascii_start();
        if line.starts_with(['*', '/']) {
            continue;
        }
        // Annotations can come between the two.
        if open && line.starts_with('@') {
            continue;
        }
        if open && starts_declaration(Lang::Kotlin, line, true) {
            return true;
        }
        open = ends;
    }
    false
}

/// Whether the code ends with a keyword that a name follows, which Kotlin's
/// grammar takes for a name.
fn nameless(lang: Lang, code: &str) -> bool {
    lang == Lang::Kotlin && ["val", "var", "fun"].contains(&code.rsplit(char::is_whitespace).next().unwrap_or_default())
}

/// Writes spaces over all but the line breaks.
fn blank(bytes: &mut [u8]) {
    bytes.iter_mut().filter(|b| !matches!(b, b'\n' | b'\r')).for_each(|b| *b = b' ');
}

/// The largest nodes without errors, in order. An ERROR can have the whole
/// file's tokens as its children, so that finding a place in it is slow.
struct Sound<'t> {
    /// The node, and whether it is in an ERROR.
    nodes: Vec<(Node<'t>, bool)>,
}

impl<'t> Sound<'t> {
    fn of(root: Node<'t>) -> Self {
        let mut nodes = Vec::new();
        let mut stack = vec![(root, false)];
        while let Some((node, in_error)) = stack.pop() {
            if !node.has_error() {
                nodes.push((node, in_error));
                continue;
            }
            let in_error = in_error || node.is_error();
            let mut cursor = node.walk();
            let from = stack.len();
            stack.extend(node.children(&mut cursor).map(|c| (c, in_error)));
            stack[from..].reverse();
        }
        Sound { nodes }
    }

    fn at(&self, at: usize) -> Option<&(Node<'t>, bool)> {
        self.nodes.get(self.nodes.partition_point(|(n, _)| n.end_byte() <= at)).filter(|(n, _)| n.start_byte() <= at)
    }

    /// Whether the body is one of them, or in one.
    fn has(&self, body: &Range<usize>) -> bool {
        let node = self.at(body.start).and_then(|(n, _)| n.descendant_for_byte_range(body.start, body.end));
        node.is_some_and(|n| n.byte_range() == *body)
    }

    /// Whether what the tree makes of this declaration, with errors or
    /// without, has nothing of what is around it.
    fn kept_apart(&self, root: Node, code: &Range<usize>) -> bool {
        match self.at(code.start) {
            Some((n, true)) => n.byte_range() == *code,
            _ => kept_apart(root, code),
        }
    }
}

fn kept_apart(root: Node, code: &Range<usize>) -> bool {
    [code.start, code.end - 1].into_iter().all(|at| {
        let mut node = root.descendant_for_byte_range(at, at + 1);
        while let Some(n) = node.filter(|n| n.start_byte() >= code.start && n.id() != root.id()) {
            if n.end_byte() > code.end {
                return false;
            }
            node = n.parent();
        }
        while let Some(n) = node {
            if n.is_error() {
                return false;
            }
            node = n.parent();
        }
        true
    })
}

/// A declaration without a body made to parse, of the same length: its end
/// (`=`, `.`, `:`) left out, or its initializer, or all of it (`whole`).
/// None when it parses, or can't be.
fn finished(lang: Lang, code: &str, whole: bool) -> Option<Vec<u8>> {
    let parses = |bytes: &[u8]| {
        [("class A { ", " }"), ("", "")].iter().any(|(before, after)| {
            let text = [before.as_bytes(), bytes, after.as_bytes()].concat();
            std::str::from_utf8(&text).ok().and_then(|t| parse_fresh(lang, t)).is_some_and(|t| !t.root_node().has_error())
        })
    };
    let nameless = nameless(lang, code);
    if !nameless && parses(code.as_bytes()) {
        return None;
    }
    let cut = |end: usize| {
        let mut bytes = code.as_bytes().to_vec();
        blank(&mut bytes[end..]);
        if lang == Lang::Java {
            *bytes[end..].iter_mut().find(|b| **b == b' ')? = b';';
        }
        Some(bytes)
    };
    let operand = code.trim_end_matches(|c: char| c.is_whitespace() || "=.:?&|+-<,".contains(c)).len();
    let initializer = code.find('=').map(|at| code[..at].trim_end().len());
    let short = [Some(operand), initializer].into_iter().flatten().filter(|_| !nameless).filter_map(cut).find(|bytes| parses(bytes));
    short.or_else(|| {
        let mut bytes = code.as_bytes().to_vec();
        blank(&mut bytes);
        whole.then_some(bytes)
    })
}

/// Whether the tree has this body as a node, outside of what it couldn't
/// parse. What's in the body may have errors.
fn in_tree(root: Node, body: &Range<usize>) -> bool {
    let mut node = root.descendant_for_byte_range(body.start, body.end);
    if !node.is_some_and(|n| n.byte_range() == *body && !n.is_error()) {
        return false;
    }
    while let Some(n) = node {
        // The root is an ERROR when nothing could be made of the file.
        if n.is_error() {
            return false;
        }
        node = n.parent();
    }
    true
}

/// How many unfinished lines are blanked before the whole block is.
const LINES: usize = 3;
/// How deep in a body the block with the unfinished line is looked for.
const DEPTH: usize = 12;

/// The block `{ … }` without what doesn't parse in it, of the same length:
/// a few lines of the innermost block that has them, or all in that one.
/// None when it parses.
fn repaired(lang: Lang, block: &str, depth: usize) -> Option<Vec<u8>> {
    if parses(lang, block.as_bytes()) {
        return None;
    }
    let mut bytes = block.as_bytes().to_vec();
    if depth < DEPTH {
        let mut changed = false;
        for inner in blocks(lang, block) {
            if let Some(repaired) = repaired(lang, &block[inner.clone()], depth + 1) {
                bytes[inner].copy_from_slice(&repaired);
                changed = true;
            }
        }
        if changed && parses(lang, &bytes) {
            return Some(bytes);
        }
    }
    for (before, after) in around(lang) {
        let mut lines = bytes.clone();
        for _ in 0..LINES {
            let whole = [before.as_bytes(), &lines, after.as_bytes()].concat();
            let Some(row) = std::str::from_utf8(&whole).ok().and_then(|t| parse_fresh(lang, t)).map(|t| first_error(t.root_node())) else { break };
            // What isn't finished can be the line before (`foo.`).
            let without = |rows: &[usize]| {
                let mut lines = lines.clone();
                // The braces stay.
                let last = block.matches('\n').count();
                rows.iter().all(|row| (1..last).contains(row) && blank_line(&mut lines, *row)).then_some(lines)
            };
            let above = (1..row.max(1)).rev().find(|row| lines.split(|b| *b == b'\n').nth(*row).is_some_and(|line| !line.trim_ascii().is_empty()));
            let tries = [Some(vec![row]), above.map(|above| vec![above]), above.map(|above| vec![above, row])];
            if let Some(done) = tries.into_iter().flatten().filter_map(|rows| without(&rows)).find(|lines| parses(lang, lines)) {
                return Some(done);
            }
            match without(&[row]) {
                Some(next) => lines = next,
                None => break,
            }
        }
    }
    let end = bytes.len() - 1;
    blank(&mut bytes[1..end]);
    Some(bytes)
}

/// What a block can belong to, before and after it: a function, an anonymous
/// class, the branches of a `switch` or a `when`.
fn around(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::Java => &[("class A { void f() ", "}"), ("class A ", ""), ("class A { void f() { switch (x) ", "}}")],
        _ => &[("val f = g ", ""), ("val f = when (x) ", ""), ("class A ", "")],
    }
}

/// Whether the block parses as one of them.
fn parses(lang: Lang, block: &[u8]) -> bool {
    around(lang).iter().any(|(before, after)| {
        let whole = [before.as_bytes(), block, after.as_bytes()].concat();
        std::str::from_utf8(&whole).ok().and_then(|t| parse_fresh(lang, t)).is_some_and(|t| !t.root_node().has_error())
    })
}

/// The blocks directly in the block.
fn blocks(lang: Lang, block: &str) -> Vec<Range<usize>> {
    let mut skip = comments_and_strings(block, lang).into_iter().peekable();
    let (mut out, mut i) = (Vec::new(), 1);
    // Where the statement starts.
    let mut start = None;
    while i < block.len() {
        while skip.next_if(|r| r.end <= i).is_some() {}
        if let Some(r) = skip.peek().filter(|r| r.start <= i) {
            i = r.end;
            continue;
        }
        match block.as_bytes()[i] {
            b'{' => {
                // One that takes the block's own `}` lacks its own.
                let End::Closed(end) = body_end(lang, block, start.unwrap_or(i), i, skip.clone()) else { break };
                if end == block.len() {
                    break;
                }
                out.push(i..end);
                (start, i) = (None, end);
                continue;
            }
            b';' | b'}' => start = None,
            c if !c.is_ascii_whitespace() => start = start.or(Some(i)),
            _ => {}
        }
        i += 1;
    }
    out
}

/// The row where the first thing that doesn't parse starts.
fn first_error(root: Node) -> usize {
    let mut node = root;
    loop {
        let mut cursor = node.walk();
        let Some(child) = node.children(&mut cursor).find(|c| c.has_error() || c.is_missing()) else { break };
        node = child;
    }
    node.start_position().row
}

/// What the file and its types are made of, as far as it can be broken.
enum Piece {
    /// The `{ … }` of a function, an initializer or a lambda.
    Body(Range<usize>),
    /// A declaration without one, up to its last code. `whole`: there is
    /// nothing else to it.
    Declaration { code: Range<usize>, whole: bool },
    /// One whose body, from `open`, has no `}` before the next declaration.
    Unclosed { start: usize, open: usize, end: usize },
}

/// The declaration being read by [`pieces`].
#[derive(Default)]
struct Reading {
    /// Its code: past the comments before it.
    code: Option<Range<usize>>,
    /// The indentation it starts with.
    indent: usize,
    /// More than annotations and modifiers were read.
    named: bool,
    /// Its last keyword is a type's.
    is_type: bool,
    /// The type is an enum.
    is_enum: bool,
    assigned: bool,
    /// `= new Type(…)`, an anonymous class when a `{` follows.
    created: bool,
    has_body: bool,
    parens: usize,
}

const JAVA_MODIFIERS: &[&str] = &["public", "protected", "private", "static", "final", "abstract", "default", "synchronized", "native", "transient", "volatile", "strictfp", "sealed", "non"];

/// The declarations in the file and in its types, in order: not those in a
/// function.
fn pieces(lang: Lang, text: &str) -> Vec<Piece> {
    let bytes = text.as_bytes();
    let mut skip = comments_and_strings(text, lang).into_iter().peekable();
    let mut out = Vec::new();
    let mut now = Reading::default();
    // An enum's constants, up to its `;`.
    let mut constants = false;
    let (mut i, mut line, mut blank_line) = (0, 0, true);
    // `now` ends before the next declaration, or its type does.
    let end = |now: &mut Reading, out: &mut Vec<Piece>| {
        let done = std::mem::take(now);
        if let Some(code) = done.code.filter(|_| done.named || done.parens > 0) {
            out.push(Piece::Declaration { code, whole: !done.has_body });
        }
    };
    while i < bytes.len() {
        while skip.next_if(|r| r.end <= i).is_some() {}
        if blank_line && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
            blank_line = false;
            let more = now.code.is_some() && !constants && i - line <= now.indent;
            if more && (now.named || now.parens > 0) && starts_declaration(lang, &text[i..], true) {
                end(&mut now, &mut out);
            }
        }
        if let Some(r) = skip.peek().filter(|r| r.start <= i) {
            // A string is code, a comment isn't.
            if bytes[r.start] != b'/' {
                now.code.get_or_insert(r.start..r.end).end = r.end;
            }
            if let Some(n) = text[i..r.end].rfind('\n') {
                line = i + n + 1;
                blank_line = text[line..r.end].trim().is_empty();
            }
            i = r.end;
            continue;
        }
        let c = bytes[i];
        if c == b'\n' {
            (line, blank_line) = (i + 1, true);
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'}' {
            // The type's, whatever is open in it.
            if constants {
                now = Reading::default();
            }
            end(&mut now, &mut out);
            constants = false;
            i += 1;
            continue;
        }
        if now.code.is_none() {
            now.indent = i - line;
        }
        now.code.get_or_insert(i..i + 1).end = i + 1;
        match c {
            b'(' => now.parens += 1,
            b')' => now.parens = now.parens.saturating_sub(1),
            b';' if now.parens == 0 => {
                if !constants {
                    end(&mut now, &mut out);
                }
                now = Reading::default();
                constants = false;
            }
            b'=' if now.parens == 0 => now.assigned = true,
            b'{' if now.parens == 0 && (now.is_type || now.created && text[..i].trim_end().ends_with(')')) => {
                constants = now.is_enum;
                now = Reading::default();
            }
            b'{' => {
                let start = now.code.as_ref().map_or(i, |c| c.start);
                match body_end(lang, text, start, i, skip.clone()) {
                    End::Closed(end) => {
                        // `@Target({FIELD, METHOD})` isn't one.
                        if now.parens == 0 || lang == Lang::Kotlin || text[..i].trim_end().ends_with([')', '>']) {
                            out.push(Piece::Body(i..end));
                        }
                        now.has_body = true;
                        now.is_type = false;
                        now.code.get_or_insert(i..end).end = end;
                        // A Java method is over, `x = new A() { … }` isn't.
                        if lang == Lang::Java && now.parens == 0 && !now.assigned && !constants {
                            now = Reading::default();
                        }
                        i = end;
                    }
                    End::Next(end) => {
                        out.push(Piece::Unclosed { start, open: i, end });
                        now = Reading::default();
                        i = end;
                    }
                    End::None => break,
                }
                line = text[..i].rfind('\n').map_or(0, |n| n + 1);
                blank_line = text[line..i].trim().is_empty();
                continue;
            }
            b'@' if !text[i..].starts_with("@interface") => {
                // The annotation's name, `@get:Rule`, `@androidx.annotation.Keep`.
                i += 1 + bytes[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':')).count();
                now.code.get_or_insert(i..i).end = i;
                continue;
            }
            c if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 => {
                let word = word(&text[i..]);
                if now.parens == 0 && !text[..i].ends_with(['.', ':']) {
                    match word {
                        "class" | "interface" | "enum" | "record" => now.is_type = true,
                        "object" if lang == Lang::Kotlin => now.is_type = true,
                        "fun" | "val" | "var" | "init" if lang == Lang::Kotlin => now.is_type = false,
                        _ => {}
                    }
                    now.is_enum |= word == "enum";
                    now.created |= word == "new" && now.assigned;
                    now.named |= !modifiers(lang).contains(&word);
                }
                i += word.len();
                now.code.get_or_insert(i..i).end = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    end(&mut now, &mut out);
    out
}

fn modifiers(lang: Lang) -> &'static [&'static str] {
    if lang == Lang::Java { JAVA_MODIFIERS } else { KOTLIN_MODIFIERS }
}

/// The word `text` starts with.
fn word(text: &str) -> &str {
    &text[..text.bytes().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$') || *c >= 0x80).count()]
}

/// Whether a line that starts with `text` starts a declaration, and doesn't
/// continue the one before. Java's can start with any type's name, where
/// there is nothing but `members`.
fn starts_declaration(lang: Lang, text: &str, members: bool) -> bool {
    if text.starts_with("/**") || text.starts_with('@') {
        return true;
    }
    let first = word(text);
    if modifiers(lang).contains(&first) || matches!(first, "class" | "interface" | "import") {
        // `value = 1`, `open()`.
        return text[first.len()..].starts_with([' ', '\n', '\r']) && !text[first.len()..].trim_start().starts_with(['=', '.', '(']);
    }
    match lang {
        Lang::Java if members => !first.is_empty() && !matches!(first, "throws" | "extends" | "implements" | "permits"),
        Lang::Java => matches!(first, "void" | "enum"),
        // `object : Type {` is a value.
        _ if first == "object" => word(text[first.len()..].trim_start()) != "",
        _ => KOTLIN_DECLARATION_KEYWORDS.contains(&first),
    }
}

/// Where a block ends.
enum End {
    /// Past its `}`.
    Closed(usize),
    /// It has none: the next declaration's line.
    Next(usize),
    None,
}

/// The end of the block whose `{` is at `open`, of the declaration or the
/// statement from `start`: the `}` its braces give, when that is on the same
/// line or indented as the line of `start` or its own is, or else (a brace is missing or too many in it) the first `}` that starts a
/// line indented so. A declaration indented so comes before that when the
/// block isn't closed.
fn body_end(lang: Lang, text: &str, start: usize, open: usize, skip: impl Iterator<Item = Range<usize>>) -> End {
    let bytes = text.as_bytes();
    let line_of = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let indent = |line: usize| &text[line..line + bytes[line..].iter().take_while(|c| matches!(c, b' ' | b'\t')).count()];
    let line = line_of(open);
    let own = indent(line_of(start));
    // A lambda on a line of its own closes as that line does. After the last
    // of several lines of parameters, something in it can be indented so.
    let count = |c: char| text[line..open].matches(c).count();
    let lambda = count(')') <= count('(');
    let mut skip = skip.peekable();
    let (mut depth, mut i, mut line_start) = (0usize, open, line);
    let mut balanced = None;
    while i < bytes.len() {
        while skip.next_if(|r| r.end <= i).is_some() {}
        if line_start > line && i == line_start + own.len() && indent(line_start) == own && starts_declaration(lang, &text[i..], false) {
            return End::Next(line_start);
        }
        if let Some(r) = skip.peek().filter(|r| r.start <= i) {
            line_start = text[i..r.end].rfind('\n').map_or(line_start, |n| i + n + 1);
            i = r.end;
            continue;
        }
        match bytes[i] {
            b'\n' => line_start = i + 1,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                let before = indent(line_start);
                if line_start + before.len() == i && (before == own || before == indent(line) && (lambda || depth == 0)) {
                    return End::Closed(i + 1);
                }
                if depth == 0 && balanced.is_none() {
                    if line_start == line {
                        return End::Closed(i + 1);
                    }
                    balanced = Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    balanced.map_or(End::None, End::Closed)
}

#[cfg(test)]
mod tests {
    use super::super::symbols::{extract, parse};
    use super::*;

    fn declared(lang: Lang, text: &str) -> Vec<String> {
        extract(lang, text).iter().map(|s| s.container.iter().map(String::as_str).chain([s.name.as_str()]).collect::<Vec<_>>().join(".")).collect()
    }

    /// The text without what is unfinished, spaces at the lines' ends off.
    fn left(lang: Lang, text: &str) -> String {
        let blanked = blanked(lang, text, &parse(lang, text).unwrap()).unwrap_or_else(|| text.to_owned());
        assert_eq!(blanked.len(), text.len());
        blanked.lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn an_unfinished_java_statement_keeps_the_class() {
        for (typed, kept) in [
            ("r = () -> refresh()\n        Semi", ""),
            ("semi::refresh\n        Semi", ""),
            ("semi.setTitle(", ""),
            ("semi.setTitle(\"x)", ""),
            ("if (semi", ""),
            ("Semi other = new ", ""),
            ("r = new Runnable() {\n            public void run() {\n                semi.\n            }\n        };", "public void run()"),
        ] {
            let text = format!("class Semi {{\n    Runnable r;\n    void refresh() {{}}\n    void run(Semi semi) {{\n        semi.refresh();\n        {typed}\n    }}\n\n    static void help(int a) {{\n        a++;\n    }}\n}}\n");
            let names = declared(Lang::Java, &text);
            let mut all = vec!["Semi", "Semi.r", "Semi.refresh", "Semi.run", "Semi.help"];
            if !kept.is_empty() {
                all.insert(4, "Semi.run");
            }
            assert_eq!(names, all, "{typed}");
            // The statements around it stay.
            let left = left(Lang::Java, &text);
            assert!(left.contains("a++;") && left.contains(kept), "{left}");
        }
    }

    #[test]
    fn an_unfinished_kotlin_statement_keeps_the_class() {
        for typed in ["names.map { it.", "names.map(", "log(\"x)", "if (names", "val x = ", "names."] {
            let text = format!("class Repo {{\n    val names = listOf(1)\n\n    fun load() {{\n        val first = names.first()\n        {typed}\n    }}\n\n    fun save(): Int = names.run {{\n        size\n    }}\n}}\n\nfun after() {{\n    Repo().load()\n}}\n");
            let names = declared(Lang::Kotlin, &text);
            for name in ["Repo", "Repo.names", "Repo.load", "Repo.save", "after"] {
                assert!(names.iter().any(|n| n == name), "{name} missing after {typed:?}: {names:?}");
            }
        }
        // Only the line goes.
        let text = "class A {\n    fun a() {\n        val b = 1\n        c.map { it.\n        d(b)\n    }\n\n    fun e() = 1\n}\n";
        assert_eq!(left(Lang::Kotlin, text), "class A {\n    fun a() {\n        val b = 1\n\n        d(b)\n    }\n\n    fun e() = 1\n}");
    }

    #[test]
    fn an_unfinished_member_keeps_the_next() {
        for (typed, name) in [
            ("private String x", "x"),
            ("private String x =", "x"),
            ("String x = y.", "x"),
            ("String x = y.z(", "x"),
            ("void f(String a)", "f"),
            ("void f(", ""),
            ("void f() {", "f"),
            ("@Foo(", ""),
        ] {
            let text = format!("class A {{\n    int first;\n\n    {typed}\n\n    /** Next. */\n    @Override\n    public String next() {{\n        return \"\";\n    }}\n\n    int last() {{ return 1; }}\n}}\n");
            let names = declared(Lang::Java, &text);
            for name in ["A", "A.first", "A.next", "A.last"] {
                assert!(names.iter().any(|n| n == name), "{name} missing after {typed:?}: {names:?}");
            }
            assert!(name.is_empty() || names.contains(&format!("A.{name}")), "{typed:?}: {names:?}");
        }
        for (typed, name) in [
            ("val", ""),
            ("private val x:", "x"),
            ("val x =", "x"),
            ("val x = y.", "x"),
            ("val x = y(", "x"),
            ("val x by lazy {", "x"),
            ("fun", ""),
            ("fun f", ""),
            ("fun f(a: ", ""),
            ("fun f(a: A):", "f"),
            ("fun f() =", "f"),
            ("fun f() {", "f"),
        ] {
            for next in ["override fun next(): String {\n        return \"\"\n    }", "/** Next. */\n    fun next() = 1", "@Test\n    fun next() = 1"] {
                let text = format!("class A {{\n    val first = 1\n\n    {typed}\n\n    {next}\n\n    val last = 1\n}}\n");
                let names = declared(Lang::Kotlin, &text);
                for name in ["A", "A.first", "A.next", "A.last"] {
                    assert!(names.iter().any(|n| n == name), "{name} missing after {typed:?} before {next:?}: {names:?}");
                }
                assert!(name.is_empty() || names.contains(&format!("A.{name}")), "{typed:?}: {names:?}");
            }
        }
    }

    #[test]
    fn what_is_finished_stays() {
        // An initializer on the next line, annotations above, an enum's constants.
        let text = "@Module\n@Provides(\n    a = [1],\n)\nobject A {\n    private val a =\n        object : B {\n            override fun c() = 1\n        }\n\n    val d: Int\n        get() = 1\n}\n\nenum class E {\n    /** One. */\n    F,\n    @G H;\n\n    fun i() = 1\n}\n";
        assert!(!cut_short(text));
        assert_eq!(left(Lang::Kotlin, text), text.trim_end());
        for text in ["fun a() =\n    b()\n\nval c = 1\n", "val a: Int\n    get() = 1\n", "// val\nfun a() = 1\n"] {
            assert!(!cut_short(text), "{text}");
        }
        for text in ["val\n\nfun a() = 1\n", "val b: \n@Test\nfun a() = 1\n", "val b = \n\nprivate class A\n"] {
            assert!(cut_short(text), "{text}");
        }
        // An enum's constants before something unfinished.
        let text = "enum A {\n    B(1),\n    /** C. */\n    C(2);\n\n    final int d;\n\n    A(int d) {\n        this.d = d;\n        d.\n    }\n}\n";
        assert_eq!(declared(Lang::Java, text).len(), declared(Lang::Java, &text.replace("d.\n", "\n")).len());
        assert!(left(Lang::Java, text).contains("    B(1),\n"));
    }
}
