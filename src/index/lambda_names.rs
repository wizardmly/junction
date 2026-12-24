//! What to call the parameters where a Kotlin lambda starts: `topic ->`
//! and `(id, name) ->` in `topics.map { | }`, `acc, topic ->` for two, after
//! IntelliJ's `K2TrailingFunctionParameterNameCompletionContributorBase`.

use super::extensions;
use super::java_interop::is_private;
use super::kotlin_signature::{parts, split};
use super::kotlin_types::{self, LambdaParameter, full_type, substitute};
use super::lang::Lang;
use super::name_suggestions::{type_names, unlike};
use super::nav::{self, Brace, brace_kind, cached_regex, is_word_char, unmatched_before};
use super::store::ProjectIndex;
use super::{data_class, nested_types, overloads};
use crate::domain::rename::offset_of;

/// A place at a lambda's start where its parameters can be named.
#[derive(Debug, PartialEq, Eq)]
pub struct Place {
    brace: usize,
    /// The parameters named before the caret.
    named: Vec<String>,
    /// Nothing but a parameter's name can stand here: after another one's,
    /// or before the `->`.
    pub only: bool,
    arrow: bool,
}

/// One way to name them.
#[derive(Debug, PartialEq, Eq)]
pub struct Names {
    pub names: Vec<String>,
    /// `topic`, `(id, name)`, `acc, topic`.
    pub text: String,
    /// `Topic`, `(String, String)`.
    pub ty: String,
}

/// The place of the word from `start` to `end`, when it is one.
pub fn place(text: &str, start: usize, end: usize) -> Option<Place> {
    if !text[..start].trim_end().ends_with(['{', ',', '(']) {
        return None;
    }
    let brace = unmatched_before(text, start, '{', '}')?;
    let head = &text[brace + 1..start];
    if head.contains("->") || !opens_lambda(text, brace) {
        return None;
    }
    let after = &text[end + text[end..].find(|c| !is_word_char(c)).unwrap_or(text.len() - end)..];
    let rest = after.trim_start_matches([' ', '\t']);
    // `{ to| ->`, `{ a, b|, c ->`, `{ (id, na|) ->`.
    let arrow = after.split('\n').next().and_then(|line| line.split_once("->")).is_some_and(|(before, _)| before.chars().all(|c| is_word_char(c) || c.is_whitespace() || matches!(c, ',' | ':' | '<' | '>' | '?' | '.' | '(' | ')' | '*')));
    let place = |named, only| Some(Place { brace, named, only, arrow });
    if head.trim().is_empty() {
        // A statement that is more than this word names nothing.
        return if arrow { place(Vec::new(), true) } else if rest.is_empty() || rest.starts_with(['\n', '\r', '}']) { place(Vec::new(), false) } else { None };
    }
    if let Some(open) = unmatched_before(text, start, '(', ')').filter(|open| *open > brace) {
        // In a destructuring: its names are its own.
        let before = text[brace + 1..open].trim();
        return if arrow && (before.is_empty() || before.ends_with(',')) && !text[open..start].contains(':') { place(Vec::new(), true) } else { None };
    }
    let named = split(head.trim_end().strip_suffix(',')?)
        .into_iter()
        .map(|p| {
            let name = p.split(':').next().unwrap_or(p).trim();
            let is_name = !name.is_empty() && name.chars().all(is_word_char);
            (is_name && (p.trim() == name || p.contains(':')) || name.starts_with('(') && name.ends_with(')')).then(|| name.to_owned())
        })
        .collect::<Option<Vec<String>>>()?;
    place(named, true)
}

/// Whether the brace opens a lambda, not a block or a `when`.
fn opens_lambda(text: &str, brace: usize) -> bool {
    match brace_kind(text, brace) {
        Brace::Declaration => false,
        Brace::Lambda(_) => !kotlin_types::is_class_body(text, brace),
        Brace::Other => {
            let before = text[..brace].trim_end();
            before.ends_with(['=', '(', ',', ':']) || before.ends_with("return")
        }
    }
}

/// The names for the parameters still without one, the best first.
/// `visible` tells whether the file sees a function declared in a file.
pub fn suggestions(index: &ProjectIndex, text: &str, place: &Place, visible: &dyn Fn(&str, &str) -> bool) -> Vec<Names> {
    if place.arrow {
        return Vec::new();
    }
    let Some(parameters) = kotlin_types::lambda_parameters(index, text, place.brace, place.named.len()) else { return Vec::new() };
    if let [only] = &parameters[..] {
        return if place.named.is_empty() { of_one(index, text, only, visible) } else { Vec::new() };
    }
    let left = parameters.get(place.named.len()..).unwrap_or_default();
    compound(left.iter().map(|p| (p.name.clone(), p.ty.clone().or_else(|| Some(p.written.clone())))).collect(), place.named.clone(), false).into_iter().collect()
}

/// Of a lambda's only parameter: what it has inside, then itself.
fn of_one(index: &ProjectIndex, text: &str, parameter: &LambdaParameter, visible: &dyn Fn(&str, &str) -> bool) -> Vec<Names> {
    let mut out = Vec::new();
    let mut names: Vec<String> = parameter.name.iter().cloned().collect();
    if let Some(ty) = &parameter.ty {
        out.extend(compound(components(index, text, ty, visible), Vec::new(), true));
        // Any value of a type parameter's.
        let class = parts(ty).0;
        let generic = class.len() <= 2 && class.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && !index.symbols_named(class).any(|(_, _, s)| s.kind.is_type());
        for name in if generic { Vec::new() } else { type_names(ty) } {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let ty = parameter.ty.clone().unwrap_or_else(|| parameter.written.clone());
    out.extend(names.into_iter().map(|name| Names { names: vec![name.clone()], text: name, ty: ty.clone() }));
    out
}

/// All of `parts` named at once, unlike those `taken`.
fn compound(parts: Vec<(Option<String>, Option<String>)>, mut taken: Vec<String>, destructures: bool) -> Option<Names> {
    let first = taken.len();
    let mut types = Vec::new();
    for (name, ty) in parts {
        let name = name.or_else(|| type_names(ty.as_deref()?).into_iter().next()).unwrap_or_else(|| "value".to_owned());
        taken.push(unlike(&name, &taken));
        types.push(ty.unwrap_or_else(|| "?".to_owned()));
    }
    let names = taken.split_off(first);
    let (listed, types) = (names.join(", "), types.join(", "));
    match names.len() {
        0 => None,
        1 => Some(Names { names, text: listed, ty: types }),
        _ => Some(Names { names, text: if destructures { format!("({listed})") } else { listed }, ty: format!("({types})") }),
    }
}

/// The names and types of what a value of the type `ty` is destructured
/// into. None of a `List`'s, whose number isn't its type's.
fn components(index: &ProjectIndex, text: &str, ty: &str, visible: &dyn Fn(&str, &str) -> bool) -> Vec<(Option<String>, Option<String>)> {
    if ty.ends_with('?') || ty.contains("->") {
        return Vec::new();
    }
    let args = parts(ty).1;
    let args = |names: &[&str]| names.iter().zip(args.iter().map(|a| Some((*a).to_owned())).chain(std::iter::repeat(None))).map(|(name, ty)| (Some((*name).to_owned()), ty)).collect();
    match nested_types::well_known(ty) {
        "Pair" => return args(&["first", "second"]),
        "Triple" => return args(&["first", "second", "third"]),
        "Entry" | "MutableEntry" => return args(&["key", "value"]),
        "IndexedValue" => return vec![(Some("index".to_owned()), Some("Int".to_owned())), (Some("value".to_owned()), parts(ty).1.first().map(|a| (*a).to_owned()))],
        _ => {}
    }
    if let Some(class) = data_class::of(index, &kotlin_types::class_name(ty)).filter(|c| !c.params.is_empty()) {
        // One that can't be read from outside leaves the rest without a place.
        let hidden = |name: &str| index.symbols_named(name).any(|(path, _, s)| path == class.path && nav::owned_by(s.container.as_deref(), &class.symbol.name) && is_private(index, path, s));
        if class.params.iter().any(|(name, _)| hidden(name)) {
            return Vec::new();
        }
        let bound = class.type_params.iter().cloned().zip(parts(ty).1.into_iter().map(str::to_owned)).collect();
        return class.params.into_iter().map(|(name, ty)| (Some(name), substitute(&ty, &class.type_params, &bound).or(Some(ty)))).collect();
    }
    let above = extensions::above(index, ty);
    if above.iter().any(|t| matches!(parts(t).0, "List" | "MutableList")) {
        return Vec::new();
    }
    // Its own `operator fun component1()`…, else extensions so called.
    let classes: Vec<&str> = above.iter().map(|t| parts(t).0).collect();
    let declared = |member: bool, at: usize| {
        index
            .symbols_named(&format!("component{at}"))
            .filter(|(path, entry, s)| {
                entry.lang == Lang::Kotlin
                    && if member {
                        !extensions::says(s, "extension") && classes.iter().any(|c| nav::owned_by(s.container.as_deref(), c))
                    } else {
                        s.container.is_none() && s.detail.as_deref().and_then(|d| d.split(' ').find_map(|w| w.strip_prefix("on:"))).is_some_and(|on| classes.contains(&parts(on).0)) && visible(path, &s.name)
                    }
            })
            .map(|(path, _, s)| (path, s))
            .next()
    };
    let member = (0..4).any(|at| declared(true, at).is_some());
    let found: Vec<_> = (1..).map_while(|at| declared(member, at)).take(16).collect();
    // One missing before another: none counts.
    if found.is_empty() || declared(member, 0).is_some() || (2..4).any(|more| declared(member, found.len() + more).is_some()) {
        return Vec::new();
    }
    // The file's imports, and each called on such a value.
    let mut probe: String = text.lines().filter(|l| l.starts_with("package ") || l.starts_with("import ")).flat_map(|l| [l, "\n"]).collect();
    probe.push_str(&format!("fun probe(x: {ty}) {{\n"));
    let ends: Vec<usize> = (1..=found.len())
        .map(|at| {
            probe.push_str(&format!("    x.component{at}()"));
            let end = probe.len();
            probe.push('\n');
            end
        })
        .collect();
    probe.push_str("}\n");
    let named = |(path, symbol): &(&str, &super::symbols::Symbol)| {
        let text = index.read_text(path)?;
        let public = !["private", "protected"].iter().any(|m| overloads::modified(&text, symbol, m));
        if !overloads::modified(&text, symbol, "operator") || !public {
            return None;
        }
        // `= key`, `{ return key }`: named after it.
        let re = cached_regex(r"^\w+\(\)\s*(?::[^{=\n]*)?(?:=\s*(\w+)\s*(?:\n|\}|$)|\{\s*return\s+(\w+)\s*\})")?;
        let name = re.captures(&text[offset_of(&text, symbol.line, symbol.col)?..]).and_then(|c| c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_owned()));
        Some(name.filter(|n| n.starts_with(|c: char| c.is_alphabetic() || c == '_') && !matches!(n.as_str(), "this" | "null" | "true" | "false")))
    };
    let Some(names) = found.iter().map(named).collect::<Option<Vec<_>>>() else { return Vec::new() };
    names.into_iter().zip(ends).map(|(name, end)| (name, full_type(index, &probe, end, 0))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    /// What is listed at the `|`: `text -> : type`; whether only that.
    fn listed(index: &ProjectIndex, text: &str) -> (Vec<String>, bool) {
        let end = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let start = text[..end].rfind(|c| !is_word_char(c)).map_or(0, |i| i + 1);
        let Some(place) = place(&text, start, end) else { return (Vec::new(), false) };
        (suggestions(index, &text, &place, &|_, _| true).into_iter().map(|n| format!("{}: {}", n.text, n.ty)).collect(), place.only)
    }

    #[test]
    fn names_what_the_function_gives() {
        // IntelliJ's `completion/testData/basic/fullJdk/lambdaSignature`.
        let lib = "package lib\n\nfun <T> T.foo(block: (reference: T) -> Unit) {}\nfun <T, U> two(foo: T, bar: U, block: (foo: T, bar: U) -> Unit) {}\nfun <T, U> twoOf(foo: T, bar: U, block: (T, U) -> Unit) {}\nfun scoped(block: String.(Int) -> Unit) {}\nfun none(block: () -> Unit) {}\n";
        let model = "package lib\n\ndata class Topic(val id: String, val size: Int)\ndata class Secret(val id: String, private val key: String)\ndata class Box<T>(val content: T, val count: Int)\nclass NewsResource\nobject Gap {\n    operator fun component1(): Int = 42\n    operator fun component3(): String = \"\"\n}\nobject Hidden {\n    private operator fun component1(): Int = 42\n    operator fun component2(): String = \"\"\n}\nobject Two {\n    operator fun component1(): Int = 42\n    operator fun component2(): String = \"\"\n}\ninterface MapEntry<out K, out V> {\n    val key: K\n    val value: V\n}\noperator fun <K, V> MapEntry<K, V>.component1(): K = key\noperator fun <K, V> MapEntry<K, V>.component2(): V {\n    return value\n}\nclass MyEntry : MapEntry<Int, String>\n";
        let biconsumer = "package f;\n\npublic interface BiConsumer<T, U> {\n    void accept(T t, U u);\n}\n";
        let jvm = "package f;\n\npublic class Runner {\n    public void each(BiConsumer<String, Integer> action) {}\n}\n";
        let (_dir, index) = project(&[("lib/Lib.kt", lib), ("lib/Model.kt", model), ("f/BiConsumer.java", biconsumer), ("f/Runner.java", jvm)]);
        let of = |body: &str| listed(&index, &format!("package app\n\nfun bar(topics: List<Topic>, byId: Map<String, Int>, news: List<NewsResource>, runner: Runner, secrets: List<Secret>, box: Box<String>) {{\n    {body}\n}}\n")).0;
        assert_eq!(of("42.foo { | }"), ["reference: Int", "i: Int", "n: Int"]);
        assert_eq!(of("two(42, \"\") { | }"), ["foo, bar: (Int, String)"]);
        assert_eq!(of("twoOf(42, 42) { | }"), ["i, i1: (Int, Int)"]);
        assert_eq!(of("twoOf(42, 42) { i, | }"), ["i1: Int"]);
        assert_eq!(of("two(42, \"\") { foo, | }"), ["bar: String"]);
        assert_eq!(of("two(42, \"\") { foo, bar, | }"), [""; 0]);
        assert_eq!(of("runner.each { | }"), ["t, u: (String, Int)"]);
        assert_eq!(of("topics.map { | }"), ["(id, size): (String, Int)", "topic: Topic"]);
        assert_eq!(of("topics.map { t| }"), ["(id, size): (String, Int)", "topic: Topic"]);
        assert_eq!(of("topics.map {\n        |\n    }"), ["(id, size): (String, Int)", "topic: Topic"]);
        assert_eq!(of("topics.let { | }"), ["topics: List<Topic>"]);
        assert_eq!(of("byId.forEach { | }"), ["(key, value): (String, Int)", "entry: Map.Entry<String, Int>", "mapEntry: Map.Entry<String, Int>"]);
        assert_eq!(of("byId.forEach { t, | }"), ["u: Int"]);
        assert_eq!(of("(0 until 3).map { | }"), ["i: Int", "n: Int"]);
        assert_eq!(of("news.forEach { | }"), ["resource: NewsResource", "newsResource: NewsResource"]);
        assert_eq!(of("box.let { | }")[0], "(content, count): (String, Int)");
        assert_eq!(of("secrets.map { | }"), ["secret: Secret"]);
        assert_eq!(of("Gap.let { | }"), ["gap: Gap"]);
        assert_eq!(of("Hidden.let { | }"), ["hidden: Hidden"]);
        assert_eq!(of("Two.let { | }"), ["(i, string): (Int, String)", "two: Two"]);
        assert_eq!(of("MyEntry().let { | }"), ["(key, value): (Int, String)", "entry: MyEntry", "myEntry: MyEntry"]);
        for none in ["scoped { | }", "none { | }", "topics.map { topic -> | }", "topics.map { if (true) { | } }", "topics.map { it.| }", "topics.map { print(|) }", "topics.map { x|.id }", "topics.map { println(it)\n | }"] {
            assert_eq!(of(none), [""; 0], "{none}");
        }
    }

    #[test]
    fn a_parameters_place_takes_nothing_else() {
        let (_dir, index) = project(&[("Topic.kt", "class Topic\n")]);
        let only = |body: &str| listed(&index, &format!("fun bar(topics: List<Topic>) {{\n    {body}\n}}\n")).1;
        for place in ["val f = { i: Int, | }", "val f = { i, | }", "val f = { a: Int, b: Map<String, Int>, | }", "topics.map { to| -> }", "f(1) { a, b| -> a }", "f { (id, na|) -> id }", "f(on = { a, b| })"] {
            assert!(only(place), "{place}");
        }
        for place in ["val f = { | }", "val f = { i: | }", "topics.map { a: To| -> }", "when (x) { A, B| -> 1 }", "when (x) { A| -> 1 }", "topics.map { f(it, | }", "topics.map { a -> f(b, |) }", "if (x) { a| }", "listOf(1, |)"] {
            assert!(!only(place), "{place}");
        }
    }
}
