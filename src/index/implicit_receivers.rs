//! What is `this` at a place in the code, innermost first: the receivers of
//! the lambdas around it (`flow { … }`, `with(repo) { … }`), of the
//! extension function it is in, the anonymous object, the classes. Their
//! members are used by name alone.

use super::kotlin_signature::{self as signature, type_text};
use super::lang::Lang;
use super::nav::{self, Brace, brace_kind, is_word_char, unmatched_before};
use super::store::ProjectIndex;
use super::symbols::{self, Symbol};
use super::{extensions, kotlin_types, nested_types, special};

/// How many braces are looked at outwards.
const BRACES: usize = 48;

/// Something around a place that may give it a `this`.
#[derive(Debug, PartialEq)]
pub(super) enum Place {
    /// The brace of a lambda: what it is passed to tells.
    Lambda(usize),
    /// An extension's receiver, or an anonymous object's supertype.
    Type(String),
    /// A class, with those it is in.
    Class(String),
}

/// An implicit receiver, with its type arguments where they are known.
#[derive(Clone, Debug, PartialEq)]
pub struct Receiver {
    pub ty: String,
    /// The class the place is written in, not what a lambda or an extension
    /// is given.
    pub class: bool,
}

/// The implicit receivers at `at`, innermost first.
pub fn at(index: &ProjectIndex, lang: Lang, text: &str, at: usize) -> Vec<Receiver> {
    match lang {
        Lang::Kotlin => kotlin_types::implicit_receivers(index, text, at),
        Lang::Java => places(lang, text, at)
            .into_iter()
            .filter_map(|p| match p {
                Place::Class(ty) => Some(Receiver { ty, class: true }),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether every lambda around `at` says what is `this` in it: one passed to
/// a function the index doesn't have may have a receiver of any type.
pub fn known(index: &ProjectIndex, lang: Lang, text: &str, at: usize) -> bool {
    let places = places(lang, text, at);
    let lambdas = places.iter().filter(|p| matches!(p, Place::Lambda(_))).count();
    if lambdas == 0 {
        return true;
    }
    places.iter().all(|place| {
        let Place::Lambda(brace) = place else { return true };
        let Brace::Lambda(call) = brace_kind(text, *brace) else { return true };
        let own = matches!(call.name.as_str(), "with" | "apply" | "run" | "runCatching");
        if own { kotlin_types::lambda_receiver(index, text, *brace).is_some() } else { index.symbols_named(&call.name).next().is_some() }
    })
}

/// Whether a member may be named at `start` alone: where an expression is
/// read, not a type, the name of what is being declared, or the start of a
/// declaration in a class's body.
pub fn expected(lang: Lang, text: &str, start: usize) -> bool {
    let before = text[..start].trim_end();
    let line = &text[text[..start].rfind('\n').map_or(0, |i| i + 1)..start];
    let word = before.rsplit(|c: char| !is_word_char(c)).next().unwrap_or_default();
    let names = ["fun", "val", "var", "class", "interface", "object", "enum", "record", "typealias", "package", "import", "extends", "implements", "throws", "is", "as", "new", "instanceof"];
    if names.contains(&word) || ["import ", "package "].iter().any(|k| line.trim_start().starts_with(k)) || before.ends_with('@') || before.ends_with("as?") {
        return false;
    }
    if before.ends_with(':') && !before.ends_with("::") && !before.ends_with("?:") || before.ends_with('<') && before.len() == start {
        return false;
    }
    if lang == Lang::Java && before.len() < start {
        // `String na`, `List<String> na`.
        let keyword = matches!(word, "return" | "else" | "throw" | "case" | "do" | "yield" | "assert");
        if !word.is_empty() && !keyword && !line.trim().is_empty() || before.ends_with(']') || before.ends_with('>') && !before.ends_with(" >") && !before.ends_with("->") {
            return false;
        }
    }
    let Some(brace) = unmatched_before(text, start, '{', '}') else { return true };
    if let Some(open) = unmatched_before(text, start, '(', ')').filter(|open| *open > brace) {
        // A parameter being declared; its default value is an expression.
        let head = &text[text[..open].rfind(['\n', ';', '{']).map_or(0, |i| i + 1)..open];
        let declares = head.split_whitespace().any(|w| matches!(w, "fun" | "class" | "constructor")) && !head.contains('=');
        let written = !before.ends_with(',') && signature::split(&text[open + 1..start]).last().is_some_and(|p| p.contains('='));
        return !declares || written;
    }
    if !kotlin_types::is_class_body(text, brace) {
        return true;
    }
    line.contains('=') || line.contains(" by ") || before.ends_with(['=', '(', ',', '+', '-', '*', '/', '&', '|', '.']) || before.ends_with("?:") || word == "by"
}

/// The classes of the receivers at `at` and those above them, in the order
/// a name is looked for.
pub fn classes(index: &ProjectIndex, lang: Lang, text: &str, at: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |found: Vec<String>| {
        for class in found {
            if !out.contains(&class) {
                out.push(class);
            }
        }
    };
    // Java finds a class's static members from its static methods too.
    let around = if lang == Lang::Java { super::java_types::around(index, text, at) } else { Vec::new() };
    for ty in around {
        add(chain(index, &ty));
    }
    for receiver in self::at(index, lang, text, at) {
        add(chain(index, &receiver.ty));
    }
    // What is being written, which the index may not have yet.
    add(special::receivers(index, lang, text, "", at));
    out
}

/// The class of `ty` and those above it, nearest first; a `List` is an
/// `Iterable` without the library's sources too.
pub fn chain(index: &ProjectIndex, ty: &str) -> Vec<String> {
    let mut out = nav::with_supers(index, kotlin_types::class_name(ty));
    for class in extensions::above(index, ty.trim_end_matches('?')).iter().map(|t| kotlin_types::class_name(t)) {
        if !out.contains(&class) {
            out.push(class);
        }
    }
    out
}

/// What is around `at` that has a `this`, innermost first.
pub(super) fn places(lang: Lang, text: &str, at: usize) -> Vec<Place> {
    let mut found: Vec<(usize, Place)> = Vec::new();
    let (line, col) = nav::position(text, at);
    let symbols = symbols::extract_shared(lang, text);
    let around = |s: &&Symbol| (s.line < line || s.line == line && s.col <= col) && line <= s.end_line;
    let mut around: Vec<&Symbol> = symbols.iter().filter(around).collect();
    around.sort_by_key(|s| std::cmp::Reverse((s.line, s.col)));
    let mut outermost = 0;
    for s in around {
        let Some(name) = crate::domain::rename::offset_of(text, s.line, s.col) else { continue };
        if s.kind.is_type() {
            found.push((name, Place::Class(nested_types::path_of(s))));
            // A nested class has no outer `this`, an inner one has.
            let head = &text[text[..name].rfind('\n').map_or(0, |i| i + 1)..name];
            let inner = match lang {
                Lang::Kotlin => head.split_whitespace().any(|w| w == "inner"),
                _ => !head.split_whitespace().any(|w| w == "static"),
            };
            if s.container.is_some() && !inner {
                outermost = name;
                break;
            }
        } else if lang == Lang::Java && s.kind.is_callable() {
            // A static method has no `this`.
            if text[text[..name].rfind('\n').map_or(0, |i| i + 1)..name].split_whitespace().any(|w| w == "static") {
                break;
            }
        } else if lang == Lang::Kotlin
            && extensions::says(s, "extension")
            && let Some(receiver) = signature::signature(text, name).receiver
        {
            found.push((name, Place::Type(receiver)));
        }
    }
    if lang == Lang::Kotlin {
        let mut end = at;
        for _ in 0..BRACES {
            let Some(brace) = unmatched_before(text, end, '{', '}').filter(|b| *b > outermost) else { break };
            // In a companion object the class around it is not `this`.
            if is_companion(text, brace) {
                found.retain(|(at, _)| *at > brace);
                found.extend(anonymous(text, brace).map(|ty| (brace, Place::Type(ty))));
                break;
            }
            match brace_kind(text, brace) {
                _ if kotlin_types::is_class_body(text, brace) && anonymous(text, brace).is_none() => {}
                Brace::Declaration => found.extend(anonymous(text, brace).map(|ty| (brace, Place::Type(ty)))),
                _ => found.push((brace, Place::Lambda(brace))),
            }
            end = brace;
        }
    }
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    found.into_iter().map(|(_, place)| place).collect()
}

fn is_companion(text: &str, brace: usize) -> bool {
    let from = text[..brace].rfind(['{', '}', ';']).map_or(0, |i| i + 1);
    nav::cached_regex(r"\bcompanion\s+object\b").is_some_and(|re| re.is_match(&text[from..brace]))
}

/// `object : Listener<Topic>() {`: its first supertype.
fn anonymous(text: &str, brace: usize) -> Option<String> {
    let from = text[..brace].rfind(['{', '}', ';']).map_or(0, |i| i + 1);
    let head = &text[from..brace];
    let object = nav::cached_regex(r"\bobject\s*:\s*")?.find_iter(head).last()?;
    Some(type_text(&head[object.end()..])?.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    const LIB: &str = "package lib\n\n\
        interface Collector<T> {\n    fun emit(value: T)\n}\n\
        class Row {\n    fun weight() {}\n}\n\
        class Builder : Base() {\n    fun add(name: String) {}\n}\n\
        open class Base {\n    fun close() {}\n}\n\
        interface Listener<T> {\n    fun on(event: T)\n}\n\
        fun <T> source(block: suspend Collector<T>.() -> Unit) {}\n\
        fun row(spacing: Int = 0, content: @Composable Row.(Int) -> Unit) {}\n\
        fun panel(title: Row.() -> Unit, body: () -> Unit) {}\n\
        fun <T> T.edit(block: T.() -> Unit) {}\n\
        fun <T> many(vararg items: T, block: List<T>.() -> Unit) {}\n\
        fun Base.sync(\n    reader: (Row) -> Int,\n    fetch: suspend (Int) -> List<Int>,\n    update: Row.(Int) -> Row,\n    delete: suspend (Int) -> Unit,\n) = run {\n}\n\
        fun <T> Builder.catch(block: suspend Collector<T>.(Throwable) -> Unit) {}\n";

    fn receivers(code: &str) -> Vec<String> {
        let at = code.find('|').unwrap();
        let text = format!("import lib.*\n{}", code.replacen('|', "", 1));
        let (dir, index) = project(&[("lib/Lib.kt", LIB), ("App.kt", &text)]);
        let out = super::at(&index, Lang::Kotlin, &text, at + "import lib.*\n".len()).into_iter().map(|r| if r.class { format!("class {}", r.ty) } else { r.ty }).collect();
        std::fs::remove_dir_all(&dir).ok();
        out
    }

    #[test]
    fn a_lambdas_receiver() {
        assert_eq!(receivers("fun f() {\n    source<Int> { | }\n}\n"), ["Collector<Int>"]);
        assert_eq!(receivers("fun f() {\n    source { | }\n}\n"), ["Collector<?>"]);
        assert_eq!(receivers("fun f() {\n    row { row(1) { index -> | } }\n}\n"), ["Row", "Row"]);
        assert_eq!(receivers("fun f() {\n    panel(title = { | }) { }\n}\n"), ["Row"]);
        assert_eq!(receivers("fun f() {\n    panel(title = { }) { | }\n}\n"), Vec::<String>::new());
        assert_eq!(receivers("fun f(b: Builder) {\n    b.edit { | }\n}\n"), ["Builder"]);
        assert_eq!(receivers("fun f(b: Builder) {\n    if (true) {\n        b.apply { listOf(1).forEach { | } }\n    }\n}\n"), ["Builder"]);
        assert_eq!(receivers("fun f(b: Builder?) {\n    with(b!!) { | }\n}\n"), ["Builder"]);
        assert_eq!(receivers("fun f(b: Builder) {\n    b.catch { | }\n}\n"), ["Collector<?>"]);
        assert_eq!(receivers("fun f(b: Base) {\n    try { } catch (e: Exception) { | }\n}\n"), Vec::<String>::new());
        assert_eq!(receivers("class A {\n    fun f(b: Builder): Boolean {\n        var first = 0\n        return b.sync(\n            reader = Row::weight,\n            fetch = { current ->\n                first = current <= 0\n                load(after = current)\n            },\n            update = { latest ->\n                |\n            },\n            delete = dao::delete,\n        )\n    }\n}\n"), ["Row", "class A"]);
        assert_eq!(receivers("fun f() {\n    many(\"a\") { | }\n}\n"), ["List<String>"]);
    }

    #[test]
    fn where_a_member_is_named() {
        let at = |lang: Lang, code: &str| {
            let start = code.find('|').unwrap();
            super::expected(lang, &code.replacen('|', "", 1), start)
        };
        for yes in ["fun f() { | }", "fun f() = |", "class A {\n    val a = |\n}", "class A {\n    val a =\n        |\n}", "class A {\n    val a by |\n}", "class A {\n    fun f(a: Int = |) {}\n}", "class A {\n    val a = listOf(|)\n}", "fun f() { x ?: | }", "fun f() { g(::|) }", "fun f() { if (a < |) {} }"] {
            assert!(at(Lang::Kotlin, yes), "{yes}");
        }
        for no in ["class A {\n    |\n}", "class A {\n    val a = 1\n    |\n}", "class A {\n    fun |\n}", "class A {\n    fun f(|) {}\n}", "class A {\n    fun f(a: Int = 1, |) {}\n}", "fun f() { val | }", "fun f() { val a: | }", "fun f() { a is | }", "fun f() { listOf<|>() }", "import |", "class A {\n    private |\n}"] {
            assert!(!at(Lang::Kotlin, no), "{no}");
        }
        for yes in ["class A {\n    void f() { | }\n}", "class A {\n    void f() { return | }\n}", "class A {\n    void f() {\n        g();\n        |\n    }\n}"] {
            assert!(at(Lang::Java, yes), "{yes}");
        }
        for no in ["class A {\n    |\n}", "class A {\n    void f() { String | }\n}", "class A {\n    void f() { List<String> | }\n}", "class A {\n    void f() { new | }\n}"] {
            assert!(!at(Lang::Java, no), "{no}");
        }
    }

    #[test]
    fn a_declarations_receiver() {
        assert_eq!(receivers("class A {\n    fun Row.f() {\n        source<Int> { | }\n    }\n}\n"), ["Collector<Int>", "Row", "class A"]);
        assert_eq!(receivers("fun List<String>.f() = fi|\n"), ["List<String>"]);
        assert_eq!(receivers("class A {\n    val l = object : Listener<Int> {\n        override fun on(event: Int) { | }\n    }\n}\n"), ["Listener<Int>", "class A"]);
        assert_eq!(receivers("class A {\n    class B {\n        fun f() { | }\n    }\n    inner class C\n}\n"), ["class A.B"]);
        assert_eq!(receivers("class A {\n    inner class B {\n        fun f() { | }\n    }\n}\n"), ["class A.B", "class A"]);
        assert_eq!(receivers("fun f() { | }\n"), Vec::<String>::new());
        assert_eq!(receivers("class A {\n    companion object : Listener<Int> {\n        fun f() { row { | } }\n    }\n}\n"), ["Row", "Listener<Int>"]);
    }
}
