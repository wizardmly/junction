//! The Kotlin extensions that apply to a value, for completion after `x.`,
//! as IntelliJ's `K2CallableCompletionContributor` collects them. The
//! index has every extension under the class it extends
//! ([`symbols::EXTENDS`]) with its receiver type; here the value's type and
//! the types above it are matched with those: the class, its type
//! arguments (`Iterable<Int>.sum()`) and a type parameter's bound
//! (`Iterable<T>.sorted()` with `T : Comparable<T>`).

use std::collections::{HashMap, HashSet};

use super::kotlin_signature::{parts, split};
use super::kotlin_types;
use super::lang::Lang;
use super::nav;
use super::nested_types;
use super::store::{FileEntry, ProjectIndex};
use super::super_types;
use super::symbols::{self, Symbol};

/// How deep nested type arguments are compared.
const DEPTH: usize = 6;

/// An extension that applies to the value.
pub struct Extension<'a> {
    pub path: &'a str,
    pub entry: &'a FileEntry,
    pub symbol: &'a Symbol,
    /// The value's type as the extension takes it: `Iterable<Topic>` for a
    /// `List<Topic>`.
    pub receiver: String,
    /// How far above the value's own type that is; None for an extension
    /// on a type parameter (`T.let`), which takes any value.
    pub distance: Option<usize>,
}

/// What a word of the symbol's detail says about an extension.
pub fn says(symbol: &Symbol, word: &str) -> bool {
    symbol.detail.as_deref().is_some_and(|d| d.split(' ').any(|w| w == word))
}

/// The extensions applying to a value of the first of `types`, the rest
/// being the types above it (see [`value_types`], [`object_types`]), whose
/// names `wanted` takes. Where one is declared (a class's member, a private
/// one) is for the caller to judge.
pub fn applying<'a>(index: &'a ProjectIndex, types: &[String], wanted: &dyn Fn(&str) -> bool) -> Vec<Extension<'a>> {
    let mut fits = Fits { index, above: HashMap::new() };
    let mut out = Vec::new();
    let any = ["Any".to_owned(), "*".to_owned()];
    let mut asked = HashSet::new();
    for (distance, ty) in types.iter().chain(&any).enumerate() {
        let class = parts(ty).0;
        if !asked.insert(class.to_owned()) {
            continue;
        }
        let from = out.len();
        for (path, entry, symbol) in index.subtypes_of(&format!("{}{class}", symbols::EXTENDS)) {
            if entry.lang != Lang::Kotlin || !wanted(&symbol.name) || says(symbol, "hidden") || says(symbol, "local") || is_component(&symbol.name) {
                continue;
            }
            let Some(on) = symbol.detail.as_deref().and_then(|d| d.split(' ').find_map(|w| w.strip_prefix("on:"))) else { continue };
            let generic = on.starts_with(['*', ':']);
            if !generic && !fits.same(on, ty, 0) {
                continue;
            }
            let receiver = if generic { types.first().cloned().unwrap_or_default() } else { ty.clone() };
            out.push(Extension { path, entry, symbol, receiver, distance: (!generic).then_some(distance) });
        }
        // The same order each time, whatever the index's.
        out[from..].sort_by(|a, b| (a.path, a.symbol.line).cmp(&(b.path, b.symbol.line)));
    }
    out
}

/// `component1`…: for destructuring, not offered.
fn is_component(name: &str) -> bool {
    name.strip_prefix("component").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The type of the value before the member at `start` and the types above
/// it, nearest first, with their type arguments where they are known.
/// `receivers` are their classes as completion knows them.
pub fn value_types(index: &ProjectIndex, text: &str, start: usize, receivers: &[String]) -> Vec<String> {
    let Some(class) = receivers.first() else { return Vec::new() };
    let simple = |ty: &str| parts(ty).0.to_owned();
    let full = kotlin_types::receiver_type(index, text, start).filter(|ty| simple(ty) == simple(class));
    value_types_of(index, full.as_deref().unwrap_or(class), receivers)
}

/// The type `ty` and those above it, nearest first, `receivers` being
/// their classes.
pub fn value_types_of(index: &ProjectIndex, ty: &str, receivers: &[String]) -> Vec<String> {
    let simple = |ty: &str| parts(ty).0.to_owned();
    let mut out = above(index, ty.trim_end_matches('?'));
    // `this` in a class being written, whose supertypes the index has not.
    for class in receivers {
        if !out.iter().any(|t| simple(t) == simple(class)) {
            // Java's class behind a Kotlin name says with what:
            // `java.util.List<E>` is a `SequencedCollection<E>`.
            match out.iter().find_map(|t| super_of(index, t, class)) {
                Some(parent) => out.extend(above(index, &parent)),
                None => out.extend(above(index, class)),
            }
        }
    }
    out
}

/// `class` with its type arguments, when a declaration of the class of `ty`
/// has it right above.
fn super_of(index: &ProjectIndex, ty: &str, class: &str) -> Option<String> {
    let name = ty.split(['<', '?']).next().unwrap_or(ty).trim();
    nested_types::declared(index, nested_types::well_known(name))
        .into_iter()
        .flat_map(|(path, entry, s)| super_types::of(index, path, entry.lang, s, ty))
        .find(|parent| parts(parent).0 == parts(class).0)
}

/// `Type.`: when that is a value too, an object or a class with a companion
/// object, its types, nearest first; empty for any other class.
pub fn object_types(index: &ProjectIndex, ty: &str) -> Vec<String> {
    object_types_where(index, ty, &|_| {})
}

/// [`object_types`], of the classes of that name that `meant` leaves.
pub fn object_types_where(index: &ProjectIndex, ty: &str, meant: &dyn Fn(&mut Vec<(&str, &FileEntry, &Symbol)>)) -> Vec<String> {
    let simple = ty.rsplit('.').next().unwrap_or(ty);
    let mut known = false;
    let mut found: Vec<_> = index.symbols_named(simple).filter(|(_, entry, s)| matches!(entry.lang, Lang::Kotlin | Lang::Java) && s.kind.is_type() && nav::names_type(s, ty)).collect();
    meant(&mut found);
    for (path, entry, s) in found {
        known = true;
        if entry.lang == Lang::Java {
            // A library without sources: its class files say so.
            let inside = |name: &str, ty: bool| entry.symbols.iter().find(|m| m.name == name && m.kind.is_type() == ty && nav::owned_by(m.container.as_deref(), simple));
            if inside("INSTANCE", false).is_some() {
                return above(index, ty);
            }
            if let Some(companion) = inside("Companion", true) {
                let supers = companion.supers.iter().flat_map(|t| above(index, t));
                return std::iter::once(format!("{simple}.Companion")).chain(supers).collect();
            }
            continue;
        }
        if says(s, "object") || says(s, "companion") {
            return above(index, ty);
        }
        let own = s.container.as_ref().map_or_else(|| s.name.clone(), |c| format!("{c}.{}", s.name));
        // Not a nested class's companion.
        let nested: Vec<&Symbol> = entry.symbols.iter().filter(|n| n.kind.is_type() && !says(n, "companion") && n.container.as_deref() == Some(&own)).collect();
        let Some(text) = index.read_text(path) else { continue };
        let lines = text.lines().enumerate().skip(s.line as usize).take((s.end_line - s.line) as usize + 1);
        for (line, code) in lines {
            let Some(at) = code.find("companion object") else { continue };
            // Not where a doc comment speaks of it (Compose's `Modifier`).
            if code[..at].contains("//") || code[..at].trim_start().starts_with(['*', '/']) || nested.iter().any(|n| (n.line..=n.end_line).contains(&(line as u32))) {
                continue;
            }
            let rest = code[at + "companion object".len()..].trim_start();
            let end = rest.find(|c: char| !nav::is_word_char(c)).unwrap_or(rest.len());
            let name = if end == 0 { "Companion" } else { &rest[..end] };
            let mut out = vec![format!("{simple}.{name}")];
            if let Some(supers) = rest[end..].trim_start().strip_prefix(':') {
                for parent in split(supers.split('{').next().unwrap_or(supers)) {
                    out.extend(above(index, parent.split(['(', ' ']).next().unwrap_or(parent)));
                }
            }
            return out;
        }
    }
    // A class the index has not, but extensions of it (`Modifier`, before
    // the libraries are there), is taken for one.
    if !known && index.subtypes_of(&format!("{}{simple}", symbols::EXTENDS)).next().is_some() {
        return vec![ty.to_owned()];
    }
    Vec::new()
}

/// `ty` and every type above it but `Any`, the nearest first.
pub(super) fn above(index: &ProjectIndex, ty: &str) -> Vec<String> {
    let mut out = vec![ty.to_owned()];
    // `Dialog.Builder` may be above `AlertDialog.Builder`.
    let class = |ty: &str| nested_types::class_path(ty.split(['<', '?']).next().unwrap_or(ty).trim()).to_owned();
    let mut seen: HashSet<String> = HashSet::from([class(ty)]);
    let mut at = 0;
    while let Some(ty) = out.get(at).cloned() {
        at += 1;
        for parent in direct_supers(index, &ty).unwrap_or_default() {
            if out.len() < 64 && parent != "Any" && seen.insert(class(&parent)) {
                out.push(parent);
            }
        }
    }
    out
}

/// The types right above `ty`; None when its class isn't known.
pub(super) fn direct_supers(index: &ProjectIndex, ty: &str) -> Option<Vec<String>> {
    let (class, args) = parts(ty);
    let args = if args.is_empty() { String::new() } else { format!("<{}>", args.join(", ")) };
    let with = |names: &[&str]| Some(names.iter().map(|n| format!("{n}{args}")).collect());
    let plain = |names: &[&str]| Some(names.iter().map(|n| n.to_string()).collect());
    let range = |of: &str| Some(vec![format!("Iterable<{of}>")]);
    let name = ty.split(['<', '?']).next().unwrap_or(ty).trim();
    match nested_types::well_known(name) {
        "MutableList" => return with(&["List", "MutableCollection"]),
        "MutableSet" => return with(&["Set", "MutableCollection"]),
        "ArrayDeque" => return with(&["MutableList", "AbstractMutableList"]),
        "ArrayList" | "LinkedList" | "SnapshotStateList" => return with(&["MutableList"]),
        "HashSet" | "LinkedHashSet" | "TreeSet" | "SortedSet" => return with(&["MutableSet"]),
        "PersistentList" => return with(&["ImmutableList"]),
        "PersistentSet" => return with(&["ImmutableSet"]),
        "ImmutableList" => return with(&["List"]),
        "ImmutableSet" => return with(&["Set"]),
        "List" | "Set" => return with(&["Collection"]),
        "MutableCollection" => return with(&["Collection", "MutableIterable"]),
        "Collection" | "MutableIterable" => return with(&["Iterable"]),
        "MutableMap" | "PersistentMap" | "ImmutableMap" => return with(&["Map"]),
        "HashMap" | "LinkedHashMap" | "TreeMap" | "SortedMap" | "ConcurrentHashMap" | "ConcurrentMap" | "SnapshotStateMap" => return with(&["MutableMap"]),
        "MutableEntry" => return with(&["Entry"]),
        "ListIterator" | "MutableIterator" => return with(&["Iterator"]),
        "StateFlow" => return with(&["SharedFlow"]),
        "SharedFlow" => return with(&["Flow"]),
        "MutableSharedFlow" => return with(&["SharedFlow", "FlowCollector"]),
        "MutableStateFlow" => return with(&["StateFlow", "MutableSharedFlow"]),
        "MutableState" => return with(&["State"]),
        "CompletableDeferred" => return with(&["Deferred"]),
        "Deferred" => return plain(&["Job"]),
        "String" => return plain(&["Comparable<String>", "CharSequence"]),
        "StringBuilder" => return plain(&["CharSequence", "Appendable"]),
        "Byte" | "Short" | "Int" | "Long" | "Float" | "Double" => return Some(vec!["Number".to_owned(), format!("Comparable<{class}>")]),
        "Boolean" | "Char" | "UByte" | "UShort" | "UInt" | "ULong" => return Some(vec![format!("Comparable<{class}>")]),
        "IntRange" => return plain(&["IntProgression", "ClosedRange<Int>", "OpenEndRange<Int>"]),
        "LongRange" => return plain(&["LongProgression", "ClosedRange<Long>", "OpenEndRange<Long>"]),
        "CharRange" => return plain(&["CharProgression", "ClosedRange<Char>", "OpenEndRange<Char>"]),
        "IntProgression" => return range("Int"),
        "LongProgression" => return range("Long"),
        "CharProgression" => return range("Char"),
        "Any" | "Unit" | "Nothing" | "Number" | "CharSequence" | "Comparable" | "Throwable" | "Pair" | "Triple" | "Result" | "Map" | "Entry" | "Iterable" | "Iterator"
        | "Sequence" | "Array" | "Flow" | "State" | "Lazy" | "IntArray" | "LongArray" | "ShortArray" | "ByteArray" | "CharArray" | "FloatArray" | "DoubleArray" | "BooleanArray" => return Some(Vec::new()),
        _ => {}
    }
    let mut known = false;
    let mut out = Vec::new();
    for (path, entry, s) in nested_types::declared(index, name) {
        known = true;
        out.extend(super_types::of(index, path, entry.lang, s, ty));
        if s.kind == symbols::SymbolKind::Enum {
            out.extend([format!("Enum<{class}>"), format!("Comparable<{class}>")]);
        }
    }
    if !known && class != "Exception" && class.ends_with("Exception") {
        return plain(&["Exception"]);
    }
    if matches!(class, "Exception" | "Error") {
        return plain(&["Throwable"]);
    }
    known.then_some(out)
}

/// Whether types fit an extension's receiver type.
struct Fits<'a> {
    index: &'a ProjectIndex,
    /// [`above`] of the type arguments looked at.
    above: HashMap<String, (Vec<String>, bool)>,
}

impl Fits<'_> {
    /// Whether `ty`, of the class `on` names, fits it: its type arguments.
    fn same(&mut self, on: &str, ty: &str, depth: usize) -> bool {
        let class = |t: &str| t.split(['<', '?']).next().unwrap_or(t).trim().to_owned();
        let (wants, has) = (class(on), class(ty));
        // `Duration.Companion`, `Map.Entry`: the outer class, where written.
        let outer = |t: &str| t.rsplit_once('.').map(|(o, _)| o.rsplit('.').next().unwrap_or(o).to_owned());
        if outer(&wants).zip(outer(&has)).is_some_and(|(a, b)| a != b) || wants == "Companion" && outer(&has).is_some() {
            return false;
        }
        let (wants, has) = (arguments(on), parts(ty).1);
        wants.len() != has.len() || wants.into_iter().zip(has).all(|(want, has)| self.argument(want, has, depth + 1))
    }

    fn argument(&mut self, want: &str, has: &str, depth: usize) -> bool {
        let has = has.trim().trim_end_matches('?');
        if want == "*" || matches!(has, "?" | "*" | "") || depth > DEPTH {
            return true;
        }
        if has.contains("->") {
            return false;
        }
        if !self.above.contains_key(has) {
            let known = direct_supers(self.index, has).is_some();
            self.above.insert(has.to_owned(), (above(self.index, has), known));
        }
        let (above, known) = self.above[has].clone();
        if let Some(bound) = want.strip_prefix(':') {
            // A class the index has not may well be one.
            return !known || above.iter().any(|t| parts(t).0 == bound);
        }
        let class = want.split('<').next().unwrap_or(want);
        let class = class.rsplit('.').next().unwrap_or(class);
        class == "Any" || above.iter().filter(|t| parts(t).0 == class).any(|t| self.same(want, t, depth))
    }
}

/// The type arguments of an extension's receiver as the index has it.
fn arguments(on: &str) -> Vec<&str> {
    on.split_once('<').map(|(_, args)| split(args.strip_suffix('>').unwrap_or(args))).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(files: &[(&str, &str)]) -> ProjectIndex {
        let mut index = ProjectIndex::default();
        for (path, text) in files {
            index.insert_for_test(path, FileEntry { lang: Lang::Kotlin, mtime: 0, size: 0, symbols: symbols::extract(Lang::Kotlin, text), bridges: Vec::new(), anonymous: Vec::new() });
        }
        index
    }

    /// The extensions a value of the type gets, with the type they take it as.
    fn on(index: &ProjectIndex, ty: &str) -> Vec<String> {
        applying(index, &above(index, ty), &|_| true).into_iter().map(|e| format!("{}:{}:{}", e.symbol.name, e.receiver, e.distance.map_or("T".to_owned(), |d| d.to_string()))).collect()
    }

    #[test]
    fn a_value_gets_the_extensions_of_its_types() {
        let index = index(&[(
            "Ext.kt",
            "fun <T> List<T>.last(): T = x\nfun <T, R> Iterable<T>.map(f: (T) -> R): List<R> = x\nfun <T : Comparable<T>> Iterable<T>.sorted(): List<T> = x\nfun Iterable<Int>.sum(): Int = 0\nfun <T> Iterable<Iterable<T>>.flatten(): List<T> = x\nfun <K, V> Iterable<Pair<K, V>>.toMap(): Map<K, V> = x\nfun <T> T.also(): T = this\nfun Any?.text(): String = \"\"\nfun <T : Comparable<T>> T.atLeast(o: T): T = o\nfun CharSequence.blank(): Boolean = true\noperator fun <T> List<T>.component1(): T = x\nclass Topic\nenum class Mode { A }\nclass Id : Comparable<Id>\nfun Topic.entity() {}\n",
        )]);
        assert_eq!(on(&index, "List<Topic>"), ["last:List<Topic>:0", "map:Iterable<Topic>:2", "text:Any:3", "also:List<Topic>:T"]);
        assert_eq!(on(&index, "MutableSet<Int>"), ["map:Iterable<Int>:5", "sorted:Iterable<Int>:5", "sum:Iterable<Int>:5", "text:Any:6", "also:MutableSet<Int>:T"]);
        assert_eq!(on(&index, "List<List<String>>"), ["last:List<List<String>>:0", "map:Iterable<List<String>>:2", "flatten:Iterable<List<String>>:2", "text:Any:3", "also:List<List<String>>:T"]);
        assert_eq!(on(&index, "Set<Pair<Int, Int>>"), ["map:Iterable<Pair<Int, Int>>:2", "toMap:Iterable<Pair<Int, Int>>:2", "text:Any:3", "also:Set<Pair<Int, Int>>:T"]);
        assert_eq!(on(&index, "String"), ["atLeast:String:T", "blank:CharSequence:2", "text:Any:3", "also:String:T"]);
        assert_eq!(on(&index, "Topic"), ["entity:Topic:0", "text:Any:1", "also:Topic:T"]);
        // An enum and a class of the project's compare.
        assert!(on(&index, "List<Mode>").contains(&"sorted:Iterable<Mode>:2".to_owned()));
        assert!(on(&index, "List<Id>").contains(&"sorted:Iterable<Id>:2".to_owned()));
        // What isn't known doesn't rule one out by its bound.
        assert!(on(&index, "List<Foreign>").contains(&"sorted:Iterable<Foreign>:2".to_owned()));
        assert!(on(&index, "List<?>").contains(&"sum:Iterable<?>:2".to_owned()));
    }

    #[test]
    fn an_objects_name_is_a_value() {
        let modifier = "interface Modifier {\n    /**\n     * The companion object `Modifier` is the empty one.\n     */\n    interface Element : Modifier {\n        companion object : Other\n    }\n    companion object : Modifier {\n        override fun a() {}\n    }\n}\nobject Util : Base()\nclass Plain\nclass Named {\n    companion object Factory\n}\n";
        let dir = std::env::temp_dir().join(format!("junction-extensions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Modifier.kt"), modifier).unwrap();
        let mut index = index(&[("Modifier.kt", modifier)]);
        index.root = dir.clone();
        assert_eq!(object_types(&index, "Modifier"), ["Modifier.Companion", "Modifier"]);
        assert_eq!(object_types(&index, "Util"), ["Util", "Base"]);
        assert_eq!(object_types(&index, "Named"), ["Named.Factory"]);
        assert!(object_types(&index, "Plain").is_empty());
        // From a library's class files; one that isn't there.
        let stub = "package ui;\npublic interface Shape {\n    public static final Shape.Companion Companion = null;\n    public static final class Companion implements Shape {}\n}\n";
        index.insert_for_test("Shape.java", FileEntry { lang: Lang::Java, mtime: 0, size: 0, symbols: symbols::extract(Lang::Java, stub), bridges: Vec::new(), anonymous: Vec::new() });
        let ext = "fun Color.dark() {}\n";
        index.insert_for_test("Color.kt", FileEntry { lang: Lang::Kotlin, mtime: 0, size: 0, symbols: symbols::extract(Lang::Kotlin, ext), bridges: Vec::new(), anonymous: Vec::new() });
        assert_eq!(object_types(&index, "Shape"), ["Shape.Companion", "Shape"]);
        assert_eq!(object_types(&index, "Color"), ["Color"]);
        assert!(object_types(&index, "Unknown").is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
