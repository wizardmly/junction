//! The parameters Parameter Info lists, with the types the call gives them:
//! `Book e` for the `E e` of a `List<Book>`, `t1: String` for `t1: T1` once
//! a string is written there (IntelliJ substitutes the declaration's
//! signature the same way), and a Java method's as Kotlin code sees them,
//! `context: Context!`. A type that can't be told stays as declared.

use std::collections::HashMap;
use std::ops::Range;

use super::kotlin_signature::{self as signature, parts};
use super::kotlin_types::{self, filled, is_complete, unify};
use super::lang::Lang;
use super::nav::{self, Target};
use super::store::ProjectIndex;
use super::{extensions, implicit_receivers, java_types, nested_types};
use crate::domain::java_in_kotlin;
use crate::domain::parameter_info as pi;

/// One of the declarations a call may mean.
#[derive(Clone, Debug)]
pub struct Declared {
    lang: Lang,
    /// Its parameters as its source writes them.
    pub params: Vec<String>,
    /// Its own type parameters; a constructor's are its class's.
    own: Vec<String>,
    /// The class it is a member of, and that one's type parameters.
    class: String,
    class_params: Vec<String>,
    /// What a Kotlin extension extends.
    receiver: Option<String>,
}

/// The class of `Dialog.Entry<K>` by its own name, `Entry`.
fn simple(ty: &str) -> &str {
    let class = parts(ty).0;
    class.rsplit('.').next().unwrap_or(class)
}

impl Declared {
    /// Each parameter list `overloads` of what `target` names in `source`:
    /// several for a class, whose constructors they are.
    pub fn read(index: &ProjectIndex, target: &Target, source: &str, overloads: Vec<Vec<String>>) -> Vec<Declared> {
        let entry = index.file(&target.path);
        let symbol = entry.and_then(|e| e.symbols.iter().find(|s| s.line == target.line && s.col == target.col && s.name == target.name));
        let at = crate::domain::rename::offset_of(source, target.line, target.col);
        let lang = entry.map_or(Lang::Java, |e| e.lang);
        let mut one = Declared::plain(lang, Vec::new());
        if let (Some(entry), Some(symbol), Some(at)) = (entry, symbol, at) {
            let of_class = |line, col| crate::domain::rename::offset_of(source, line, col).map(|at| signature::class_type_params(source, at)).unwrap_or_default();
            let class = symbol.container.as_deref().and_then(|c| c.rsplit('.').next()).unwrap_or_default();
            let holder = || entry.symbols.iter().filter(|c| c.kind.is_type() && c.name == class && c.line <= symbol.line && symbol.end_line <= c.end_line).max_by_key(|c| c.line);
            if symbol.kind.is_type() {
                one.own = of_class(symbol.line, symbol.col);
            } else if symbol.kind == super::symbols::SymbolKind::Constructor {
                one.own = holder().map(|c| of_class(c.line, c.col)).unwrap_or_default();
            } else {
                if lang == Lang::Kotlin {
                    let written = signature::signature(source, at);
                    (one.own, one.receiver) = (written.type_params, written.receiver);
                } else {
                    one.own = java_types::method_type_params(source, at);
                }
                one.class = class.to_owned();
                one.class_params = holder().map(|c| of_class(c.line, c.col)).unwrap_or_default();
                // A method's own `T` isn't its class's.
                let own = &one.own;
                one.class_params.iter_mut().filter(|p| own.contains(p)).for_each(String::clear);
            }
        }
        overloads.into_iter().map(|params| Declared { params, ..one.clone() }).collect()
    }

    /// Parameters of which nothing else is known.
    pub fn plain(lang: Lang, params: Vec<String>) -> Declared {
        Declared { lang, params, own: Vec::new(), class: String::new(), class_params: Vec::new(), receiver: None }
    }

    /// The parameters as the call shows them.
    pub fn shown(&self, call: &Call) -> Vec<String> {
        let bound = self.bound(call);
        let java_in_kotlin = call.lang == Lang::Kotlin && self.lang == Lang::Java;
        let java = call.lang == Lang::Java && self.lang == Lang::Java;
        let shown = self.params.iter().map(|p| {
            let p = if java_in_kotlin { java_in_kotlin::parameter(p) } else { p.clone() };
            if bound.is_empty() {
                return p;
            }
            match type_range(if java_in_kotlin { Lang::Kotlin } else { self.lang }, &p) {
                Some(ty) => format!("{}{}{}", &p[..ty.start], filled(&p[ty.clone()], &bound).replace("?!", "?"), &p[ty.end..]),
                None => p,
            }
        });
        // As IntelliJ has them, `Entry<K, V> e` for a `Map.Entry<K, V> e`.
        shown.map(|p| if java { nested_types::presentable(&p) } else { p }).collect()
    }

    /// What the type parameters stand for in the call.
    fn bound(&self, call: &Call) -> HashMap<String, String> {
        let mut bound = HashMap::new();
        if self.own.is_empty() && self.class_params.iter().all(String::is_empty) {
            return bound;
        }
        // The value's: `List<E>` of a `List<Book>`.
        if let Some(value) = call.receivers.iter().find(|ty| simple(ty) == self.class) {
            let args = parts(value).1;
            if args.len() == self.class_params.len() {
                bound.extend(self.class_params.iter().zip(args).filter(|(p, _)| !p.is_empty()).map(|(p, ty)| (p.clone(), ty.to_owned())));
            }
        }
        // Those written: `mapOf<Int, String>(`.
        if call.type_arguments.len() == self.own.len() {
            bound.extend(self.own.iter().cloned().zip(call.type_arguments.iter().cloned()));
        }
        let mut from_receiver = HashMap::new();
        if let Some(receiver) = &self.receiver {
            let class = parts(receiver).0;
            let value = if self.own.iter().any(|p| p == class) { call.receivers.first() } else { call.receivers.iter().find(|ty| parts(ty).0 == class) };
            if let Some(value) = value {
                unify(&plain(receiver), value, &self.own, &mut from_receiver);
            }
        }
        // Those the arguments have, when they agree.
        let mut told: HashMap<String, Vec<&[String]>> = HashMap::new();
        let mut found: Vec<(usize, HashMap<String, String>)> = Vec::new();
        for (i, argument) in call.arguments.iter().enumerate() {
            let Some(pattern) = self.parameter_of(argument, i) else { continue };
            let mut one = HashMap::new();
            if self.own.contains(&pattern) {
                one.insert(pattern, argument.types[0].clone());
            } else {
                match (pattern.strip_suffix("[]"), argument.types[0].strip_suffix("[]")) {
                    (Some(item), Some(ty)) => unify(item, ty, &self.own, &mut one),
                    _ => {
                        let class = parts(&pattern).0;
                        let Some(ty) = argument.types.iter().find(|ty| simple(ty) == class.rsplit('.').next().unwrap_or(class)) else { continue };
                        unify(&pattern, ty, &self.own, &mut one);
                    }
                }
            }
            found.push((i, one));
        }
        for (i, one) in &found {
            for (name, ty) in one {
                let types = &call.arguments[*i].types;
                // `T` itself: the argument's supertypes will do too.
                told.entry(name.clone()).or_default().push(if types[0] == *ty { types } else { std::slice::from_ref(ty) });
            }
        }
        for (name, ty) in from_receiver {
            // `flow.stateIn(scope, started, Loading)` of a `Flow<Success>`:
            // the two have some other type in common.
            if told.remove(&name).is_none_or(|types| types.iter().all(|t| t.contains(&ty))) {
                bound.entry(name).or_insert(ty);
            }
        }
        for (name, types) in told {
            if let Some([ty, ..]) = types.iter().find(|t| types.iter().all(|other| other.contains(&t[0]))) {
                bound.entry(name).or_insert_with(|| ty.clone());
            }
        }
        bound.retain(|_, ty| !ty.is_empty() && !ty.starts_with('?') && is_complete(ty));
        bound
    }

    /// The type of the parameter the `i`th argument goes to, as unify reads
    /// it.
    fn parameter_of(&self, argument: &Argument, i: usize) -> Option<String> {
        if argument.types.is_empty() {
            return None;
        }
        let vararg = |p: &String| p.split_whitespace().any(|w| w == "vararg") || p.contains("...");
        let p = match &argument.name {
            Some(name) => self.params.iter().find(|p| p.split(':').next().and_then(|n| n.split_whitespace().last()) == Some(name))?,
            None => self.params.get(i).or(self.params.last().filter(|p| vararg(p)))?,
        };
        let ty = &p[type_range(self.lang, p)?];
        match self.lang {
            Lang::Java => java_types::clean(ty.trim_end_matches("...")),
            _ => Some(plain(ty)),
        }
    }
}

/// Where a parameter's type is: `name: Type = value`, `final Type name`.
fn type_range(lang: Lang, p: &str) -> Option<Range<usize>> {
    if lang != Lang::Kotlin {
        // An annotation's element, `String value() default ""`, has none.
        return (!p.ends_with(')')).then(|| p.rfind(char::is_whitespace).map(|end| 0..end))?;
    }
    let colon = signature::find_top(p, &(0..p.len()), ":")? + 1;
    let start = colon + (p[colon..].len() - p[colon..].trim_start().len());
    Some(start..signature::find_top(p, &(start..p.len()), " =").unwrap_or(p.len()))
}

/// A Kotlin type without `in`, `out` and annotations before it.
fn plain(ty: &str) -> String {
    let ty = ty.trim();
    ty.strip_prefix("in ").or_else(|| ty.strip_prefix("out ")).unwrap_or(ty).trim().to_owned()
}

struct Argument {
    name: Option<String>,
    /// Its type and those above it, the nearest first; none when unknown.
    types: Vec<String>,
}

/// What a call tells of the types of what it calls.
pub struct Call {
    lang: Lang,
    /// The types of the value it is made on, the nearest first; of every
    /// implied `this` when it is made by name alone.
    receivers: Vec<String>,
    type_arguments: Vec<String>,
    arguments: Vec<Argument>,
}

impl Call {
    /// The call of the name at `name` whose parentheses open at `open`.
    pub fn read(index: &ProjectIndex, lang: Lang, text: &str, name: usize, open: usize) -> Call {
        let (type_arguments, name) = type_arguments(lang, text, name, open);
        let qualified = nav::qualifier(text, name).is_some();
        let receivers = match lang {
            Lang::Java if qualified => java_types::value_types(index, text, name),
            Lang::Kotlin if qualified => kotlin_types::receiver_type(index, text, name).map(|ty| types(index, lang, text, &ty)).unwrap_or_default(),
            _ => implicit_receivers::at(index, lang, text, name).iter().flat_map(|r| types(index, lang, text, &r.ty)).collect(),
        };
        // An argument yet to be written, `f(a, )`, would keep the others from
        // being parsed.
        let mut whole = text.to_owned();
        for r in pi::argument_ranges(text, open).into_iter().rev().filter(|r| r.is_empty()) {
            whole.insert_str(r.start, "null");
        }
        let text = whole.as_str();
        let arguments = pi::argument_ranges(text, open)
            .into_iter()
            .map(|r| {
                let (name, r) = named(text, r, lang);
                Argument { name, types: argument_type(index, lang, text, r).map(|ty| types(index, lang, text, &ty)).unwrap_or_default() }
            })
            .collect();
        Call { lang, receivers, type_arguments, arguments }
    }
}

/// `ty` and the types above it.
fn types(index: &ProjectIndex, lang: Lang, text: &str, ty: &str) -> Vec<String> {
    match lang {
        Lang::Java => java_types::above(index, text, ty),
        _ => {
            let mut out = extensions::above(index, ty.trim_end_matches('?'));
            out[0] = ty.to_owned();
            out
        }
    }
}

/// `name = value` in Kotlin, and where the value is.
fn named(text: &str, r: Range<usize>, lang: Lang) -> (Option<String>, Range<usize>) {
    let name = text[r.clone()].find(|c: char| !nav::is_word_char(c)).unwrap_or(r.len());
    let after = text[r.start + name..r.end].trim_start();
    match after.strip_prefix('=').filter(|v| lang == Lang::Kotlin && name > 0 && !v.starts_with('=')) {
        Some(value) => (Some(text[r.start..r.start + name].to_owned()), r.end - value.trim_start().len()..r.end),
        None => (None, r),
    }
}

fn argument_type(index: &ProjectIndex, lang: Lang, text: &str, r: Range<usize>) -> Option<String> {
    let written = &text[r.clone()];
    // A lambda's type is what the parameter's makes of it.
    if written.is_empty() || written == "null" || written.starts_with('{') || written.contains("->") || written.contains("::") {
        return None;
    }
    let ty = match lang {
        Lang::Java => java_types::boxed(java_types::type_of(index, text, r)?.ty),
        _ => kotlin_types::expression_type(index, text, r)?,
    };
    (is_complete(&ty) && signature::function_type(&ty).is_none() && ty != "Nothing").then_some(ty)
}

/// `mapOf<Int, String>(`, `new ArrayList<Book>(`, `list.<Book>of(`; and
/// where what follows the call's `.` starts.
fn type_arguments(lang: Lang, text: &str, name: usize, open: usize) -> (Vec<String>, usize) {
    let after = text[name..open].trim_start_matches(nav::is_word_char).trim_start_matches('`').trim();
    let (list, start) = match after.strip_prefix('<').and_then(|a| a.strip_suffix('>')) {
        Some(list) => (list, name),
        None => match before_name(text, name).filter(|_| lang == Lang::Java) {
            Some(r) => (&text[r.start + 1..r.end - 1], r.start),
            None => return (Vec::new(), name),
        },
    };
    let clean = |a: &str| if lang == Lang::Java { java_types::clean(a).unwrap_or_default() } else { a.trim().to_owned() };
    let list = if list.trim().is_empty() { Vec::new() } else { signature::split(list).into_iter().map(clean).collect() };
    (list, start)
}

/// The `<Book>` right before a Java method's name, after a `.`.
fn before_name(text: &str, name: usize) -> Option<Range<usize>> {
    let end = text[..name].trim_end().len();
    let mut depth = 0;
    for (i, c) in text[..end].char_indices().rev() {
        match c {
            '>' => depth += 1,
            '<' => depth -= 1,
            ';' | '{' | '}' | '(' | ')' => return None,
            _ => {}
        }
        if depth == 0 {
            return (c == '<' && text[..i].trim_end().ends_with('.')).then_some(i..end);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    /// The parameters shown for the call whose `(` the first `|` follows,
    /// of what `declared` (its first occurrence in `path`) names.
    fn shown(files: &[(&str, &str)], lang: Lang, code: &str, path: &str, declared: &str) -> Vec<String> {
        let at = code.find('|').unwrap();
        let text = code.replacen('|', "", 1);
        let main = if lang == Lang::Kotlin { "Main.kt" } else { "Main.java" };
        let mut all = files.to_vec();
        all.push((main, &text));
        let (_dir, index) = project(&all);
        let call = pi::call_at(&text, at, lang == Lang::Kotlin).unwrap();
        let source = if path == main { text.clone() } else { files.iter().find(|f| f.0 == path).unwrap().1.to_owned() };
        let offset = source.find(declared).unwrap() + declared.len();
        let start = source[..offset].rfind(|c: char| !nav::is_word_char(c)).map_or(0, |i| i + 1);
        let (line, col) = nav::position(&source, start);
        let target = Target { path: path.to_owned(), line, col, name: source[start..offset].to_owned(), label: String::new(), container: None };
        let declared = Declared::read(&index, &target, &source, pi::declaration_parameters(&source, start));
        let read = Call::read(&index, lang, &text, call.name_at, call.open);
        declared.iter().map(|d| d.shown(&read).join(", ")).collect()
    }

    const SHELF: &str = "package a;\nimport java.util.*;\npublic class Shelf<E> {\n  public Shelf(List<? extends E> all) {}\n  public void put(int at, E e) {}\n  public <T> T[] fill(T[] a, Map<E, ? super T> by, T... more) { return a; }\n  public void name(@Nullable String name, final CharSequence... rest) {}\n}\n";

    #[test]
    fn java_shows_what_the_receiver_holds() {
        let files = [("Shelf.java", SHELF), ("Book.java", "package a;\npublic class Book {}\n"), ("Books.java", "package a;\npublic class Books extends Shelf<Book> {}\n")];
        let of = |code: &str, name: &str| shown(&files, Lang::Java, &format!("package a;\nclass Main {{ void f(Shelf<Book> s, Books b, Shelf raw) {{ {code} }} }}\n"), "Shelf.java", name);
        assert_eq!(of("s.put(|", "void put"), ["int at, Book e"]);
        assert_eq!(of("b.put(|);", "void put"), ["int at, Book e"]);
        assert_eq!(of("raw.put(|);", "void put"), ["int at, E e"]);
        assert_eq!(of("s.fill(|);", "fill"), ["T[] a, Map<Book, ? super T> by, T... more"]);
        assert_eq!(of("s.fill(new String[0], null, |);", "fill"), ["String[] a, Map<Book, ? super String> by, String... more"]);
        assert_eq!(of("s.<Long>fill(|);", "fill"), ["Long[] a, Map<Book, ? super Long> by, Long... more"]);
        assert_eq!(of("new Shelf<Book>(|);", "class Shelf"), ["List<? extends Book> all"]);
        // A nested class, by its own name.
        let list = "package a;\npublic class Rows {\n  public static class Row {}\n  public static class Adapter<H> {\n    void bind(H holder, Rows.Row row, Level level) {}\n  }\n}\n";
        let main = "package a;\nclass Main { void f(Rows.Adapter<Rows.Row> s) { s.bind(|); } }\n";
        assert_eq!(shown(&[("Rows.java", list)], Lang::Java, main, "Rows.java", "void bind"), ["Row holder, Row row, Level level"]);
    }

    #[test]
    fn kotlin_shows_what_the_arguments_are() {
        let of = |call: &str| shown(&[], Lang::Kotlin, &format!("open class Animal\nclass Dog : Animal()\nfun <T1, T2> f(p: Int, t1: T1, pair: Pair<T1, T2>, t2: T2 = emptyList<T2>()) {{}}\nfun <T> same(a: T, b: T, vararg c: T) {{}}\nfun test(names: List<String>, s: String?) {{ {call} }}\n"), "Main.kt", if call.starts_with('f') { "fun <T1, T2> f" } else { "fun <T> same" });
        assert_eq!(of("f(1, \"\", |)"), ["p: Int, t1: String, pair: Pair<String, T2>, t2: T2 = emptyList<T2>()"]);
        assert_eq!(of("f(|1, \"\", t2 = 2)"), ["p: Int, t1: String, pair: Pair<String, Int>, t2: Int = emptyList<T2>()"]);
        assert_eq!(of("f<Int, List<Int>>(|)"), ["p: Int, t1: Int, pair: Pair<Int, List<Int>>, t2: List<Int> = emptyList<T2>()"]);
        assert_eq!(of("same(1, |)"), ["a: Int, b: Int, vararg c: Int"]);
        assert_eq!(of("same(s, |)"), ["a: String?, b: String?, vararg c: String?"]);
        assert_eq!(of("same(Dog(), Animal(), |)"), ["a: Animal, b: Animal, vararg c: Animal"]);
        // What both are isn't guessed.
        assert_eq!(of("same(1, \"\", |)"), ["a: T, b: T, vararg c: T"]);
        assert_eq!(of("same(null, |)"), ["a: T, b: T, vararg c: T"]);
    }

    #[test]
    fn kotlin_shows_its_receivers() {
        let code = |call: &str| format!("class Box<T> {{ fun put(item: T, all: List<T>?) {{}} }}\nfun <E> MutableCollection<in E>.addEach(items: Iterable<E>, by: (E) -> Boolean) {{}}\nfun <R> R.swap(other: R) {{}}\nclass Names : Box<String>() {{ fun g() {{ put(1|) }} }}\nfun test(box: Box<Int>, list: MutableList<String>) {{ {call} }}\n");
        let of = |call: &str, name: &str| shown(&[], Lang::Kotlin, &code(call).replacen("put(1|)", "put(1)", 1), "Main.kt", name);
        assert_eq!(of("box.put(|)", "fun put"), ["item: Int, all: List<Int>?"]);
        assert_eq!(of("list.addEach(|)", "addEach"), ["items: Iterable<String>, by: (String) -> Boolean"]);
        assert_eq!(of("list.swap(|)", "R.swap"), ["other: MutableList<String>"]);
        assert_eq!(of("list.swap(1, |)", "R.swap"), ["other: R"]);
        assert_eq!(shown(&[], Lang::Kotlin, &code(""), "Main.kt", "fun put"), ["item: String, all: List<String>?"]);
    }

    #[test]
    fn kotlin_shows_javas_as_its_own() {
        let files = [("Shelf.java", SHELF)];
        let of = |call: &str, name: &str| shown(&files, Lang::Kotlin, &format!("package a\nclass Book\nfun test(s: Shelf<Book>) {{ {call} }}\n"), "Shelf.java", name);
        assert_eq!(of("s.put(|)", "void put"), ["at: Int, e: Book!"]);
        assert_eq!(of("s.name(|)", "void name"), ["name: String?, vararg rest: CharSequence!"]);
        assert_eq!(of("Shelf<Book>(|)", "class Shelf"), ["all: (Mutable)List<out Book!>!"]);
    }
}
