//! The type of a Kotlin expression, by the text and the index: what its
//! declaration writes, or what its initializer, the lambda it is a
//! parameter of, or the function called gives. Type arguments are kept
//! (`Flow<List<Topic>>`), so what a chain of collection or flow functions
//! makes of them can be followed. A best effort: `None` when it can't be told.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use super::branches::{self, Branch};
use super::destructuring;
use super::functional;
use super::java_interop::{self, Seen};
use super::implicit_receivers::{self, Place, Receiver};
use super::kotlin_signature::{self as signature, FunctionType, Segment, Signature, Tail, Value, arguments, closing, find_top, parts, tail, type_text};
use super::lang::Lang;
use super::nav::{self, Brace, brace_kind, cached_regex, is_word_char, unmatched_before};
use super::nested_types::{self, Around, File};
use super::special;
use super::extensions;
use super::super_types;
use super::smart_cast;
use super::store::ProjectIndex;
use super::symbols::{self, Symbol, SymbolKind};
use super::types::Typed;
use crate::domain::imports::ImportStyle;
use crate::domain::java_in_kotlin::getters;

/// How far receivers, initializers and callees are followed.
pub(super) const DEPTH: usize = 24;
/// How many expressions one question may look at.
const STEPS: u32 = 160;
/// How many declarations of one name in a file are looked at.
const MAX_DECLARATIONS: usize = 300;

thread_local! {
    /// The expressions looked at for the question being answered; None
    /// between questions.
    static USED: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Holds the budget of one question, however the inference reenters.
struct Question {
    outermost: bool,
}

impl Question {
    fn new() -> Self {
        let outermost = USED.get().is_none();
        if outermost {
            USED.set(Some(0));
        }
        Question { outermost }
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        if self.outermost {
            USED.set(None);
        }
    }
}

/// Final classes of the standard library: a value of one isn't another's.
pub(super) const BASIC: &[&str] = &["Int", "Long", "Short", "Byte", "Float", "Double", "Boolean", "Char", "String", "UInt", "ULong", "UShort", "UByte"];

fn is_flow(name: &str) -> bool {
    matches!(name, "Flow" | "StateFlow" | "MutableStateFlow" | "SharedFlow" | "MutableSharedFlow")
}

/// What holds one value read by `.value` or `by`.
fn is_holder(name: &str) -> bool {
    matches!(name, "State" | "MutableState" | "Lazy" | "StateFlow" | "MutableStateFlow" | "LiveData" | "MutableLiveData")
}

fn is_container(name: &str) -> bool {
    nav::CONTAINERS.contains(&name) || matches!(name, "ImmutableList" | "PersistentList" | "ImmutableSet" | "PersistentSet" | "SnapshotStateList" | "ReceiveChannel")
}

pub(super) fn is_map(name: &str) -> bool {
    matches!(name, "Map" | "MutableMap" | "HashMap" | "LinkedHashMap" | "TreeMap" | "SortedMap" | "ConcurrentHashMap" | "ConcurrentMap" | "PersistentMap" | "ImmutableMap" | "ArrayMap" | "SnapshotStateMap")
}

/// A type argument that says something: not `*`, nor this module's `?`
/// for one it couldn't tell.
pub(super) fn known(ty: Option<&&str>) -> Option<String> {
    ty.filter(|t| !matches!(**t, "*" | "?" | "")).map(|t| (*t).to_owned())
}

/// What iterating a `ty` gives: a map's entries, a collection's elements.
pub(super) fn element(ty: &str) -> Option<String> {
    let (name, args) = parts(ty);
    match (name, args.as_slice()) {
        (name, args) if is_map(name) && args.len() == 2 => Some(format!("Map.Entry<{}, {}>", args[0], args[1])),
        (name, args) if is_container(name) => known(args.first()),
        ("IntRange" | "IntProgression", _) => Some("Int".to_owned()),
        ("LongRange" | "LongProgression", _) => Some("Long".to_owned()),
        ("CharRange" | "CharProgression", _) => Some("Char".to_owned()),
        ("String" | "CharSequence", _) => Some("Char".to_owned()),
        (name, []) => name.strip_suffix("Array").filter(|t| matches!(*t, "Boolean" | "Byte" | "Char" | "Short" | "Int" | "Long" | "Float" | "Double")).map(str::to_owned),
        _ => None,
    }
}

/// The type above one of the standard library's or kotlinx.coroutines'.
fn library_super(name: &str) -> Option<&'static str> {
    Some(match name {
        "MutableList" | "ArrayList" | "ImmutableList" | "PersistentList" | "SnapshotStateList" => "List",
        "MutableSet" | "HashSet" | "LinkedHashSet" | "ImmutableSet" | "PersistentSet" => "Set",
        "List" | "Set" => "Collection",
        "MutableStateFlow" => "StateFlow",
        "StateFlow" | "MutableSharedFlow" => "SharedFlow",
        "SharedFlow" => "Flow",
        "MutableState" => "State",
        _ if name != "Map" && is_map(name) => "Map",
        _ => return None,
    })
}

/// `ty`, or null.
fn nullable(ty: String) -> String {
    if ty.ends_with('?') {
        ty
    } else if ty.contains("->") && !ty.ends_with('>') && !(ty.starts_with('(') && closing(&ty, 0) == Some(ty.len() - 1)) {
        format!("({ty})?")
    } else {
        format!("{ty}?")
    }
}

/// The type of a `vararg` parameter of `ty`s, in its function.
fn vararg(ty: &str) -> String {
    match ty {
        "Boolean" | "Byte" | "Char" | "Short" | "Int" | "Long" | "Float" | "Double" => format!("{ty}Array"),
        _ => format!("Array<out {ty}>"),
    }
}

/// What `+`, `-`, `*`, `/` and `%` make of two numbers: the wider type,
/// `Int` at least.
fn arithmetic(left: &str, right: &str) -> Option<&'static str> {
    let width = |ty: &str| match ty {
        "Byte" | "Short" | "Int" => Some(0),
        "Long" => Some(1),
        "Float" => Some(2),
        "Double" => Some(3),
        _ => None,
    };
    Some(["Int", "Long", "Float", "Double"][width(left)?.max(width(right)?)])
}

/// Whether the member after the receiver ending at `receiver` is reached
/// by `?.`: null when the receiver is.
fn is_safe(text: &str, receiver: usize) -> bool {
    text[receiver..].trim_start().starts_with("?.")
}

/// Where the chain ending at `end` starts, past the `$` of a string
/// template's name.
fn chain_start(text: &str, end: usize) -> Option<usize> {
    signature::chain_start(text, end).map(|at| at + usize::from(text[at..].starts_with('$')))
}

/// The class a type names, for its members: `List<Topic>?` → `List`.
pub fn class_name(ty: &str) -> String {
    let ty = ty.split('<').next().unwrap_or(ty);
    ty.trim().trim_end_matches('?').to_owned()
}

/// Whether every part of `ty` is known, for showing it.
pub(super) fn is_complete(ty: &str) -> bool {
    !parts(ty).1.iter().any(|a| matches!(*a, "?") || !is_complete(a))
}

/// The type of the expression ending at `end`.
pub(super) fn full_type(index: &ProjectIndex, text: &str, end: usize, depth: usize) -> Option<String> {
    Infer::new(index, text).full(text, end, depth)
}

/// The implicit receivers at `at` (see [`implicit_receivers::at`]).
pub(super) fn implicit_receivers(index: &ProjectIndex, text: &str, at: usize) -> Vec<Receiver> {
    Infer::new(index, text).implicit(text, at, 0)
}

/// What is `this` in the lambda opened at `brace`, when it has its own.
pub(super) fn lambda_receiver(index: &ProjectIndex, text: &str, brace: usize) -> Option<String> {
    Infer::new(index, text).lambda_receiver(text, brace, 0)
}

/// The type of the receiver of the member at `start`.
pub(super) fn receiver_type(index: &ProjectIndex, text: &str, start: usize) -> Option<String> {
    let before = &text[..nav::code_before(text, start)];
    let before = before.strip_suffix("?.").or_else(|| before.strip_suffix("!!.")).or_else(|| before.strip_suffix('.'))?;
    let ty = full_type(index, text, nav::code_before(text, before.len()), 0)?;
    signature::function_type(&ty).is_none().then_some(ty)
}

/// The type of the expression ending at `end`, as code there can write it:
/// None when a part of it isn't known.
pub fn type_ending(index: &ProjectIndex, text: &str, end: usize) -> Option<String> {
    let infer = Infer::new(index, text);
    infer.full(text, end, 0).filter(|t| is_writable(index, t)).map(|t| infer.written_at(text, end, &t))
}

/// The type of the whole expression at `range`, with the classes it names
/// that the file must import.
pub fn type_of(index: &ProjectIndex, text: &str, range: Range<usize>) -> Option<Typed> {
    let infer = Infer::new(index, text);
    let at = range.start;
    let ty = infer.expression(text, range, 0).filter(|t| is_writable(index, t)).map(|t| infer.written_at(text, at, &t))?;
    let imports = imports(index, ImportStyle::Kotlin, text, &ty);
    Some(Typed { ty, imports })
}

/// The class that `end` ends the name of, in what is typed: `Dialog.Builder`
/// for an imported `Builder`.
pub(super) fn class_ending(index: &ProjectIndex, text: &str, end: usize) -> Option<String> {
    Infer::new(index, text).class_ending(text, end)
}

/// The type `ty` written at `at`, its nested classes with those they are in.
pub(super) fn scoped(index: &ProjectIndex, text: &str, at: usize, ty: &str) -> String {
    Infer::new(index, text).scoped(text, at, ty)
}

/// The type of the whole expression at `range`, `?` standing for a type
/// argument that can't be told.
pub fn expression_type(index: &ProjectIndex, text: &str, range: Range<usize>) -> Option<String> {
    Infer::new(index, text).expression(text, range, 0)
}

/// The type of the `if`, `when` or `try` at `range`; None when it is
/// something else.
pub fn branches_type(index: &ProjectIndex, text: &str, range: Range<usize>) -> Option<String> {
    let ty = branches::starts(&text[range.clone()]).then(|| Infer::new(index, text).expression(text, range, 0))??;
    Some(if is_complete(&ty) { ty } else { class_name(&ty) })
}

/// The type the name or member in `range` is smart cast to, and the one
/// it is declared with; None when nothing casts it.
pub fn smart_cast_at(index: &ProjectIndex, text: &str, range: Range<usize>) -> Option<(String, String)> {
    if chain_start(text, range.end)? != range.start {
        return None;
    }
    let shown = |t: &String| !t.is_empty() && is_complete(t);
    let cast = Infer::new(index, text).full(text, range.end, 0).filter(shown)?;
    let declared = Infer { uncast: Some(range.end), ..Infer::new(index, text) }.full(text, range.end, 0).filter(shown)?;
    (cast != declared).then_some((cast, declared))
}

/// Whether a `for` goes over a value of the type `ty`; None when its
/// class, or one above it, isn't known.
pub fn iterates(index: &ProjectIndex, ty: &str) -> Option<bool> {
    let known = |name: &str| -> Option<bool> {
        if is_flow(name) || is_holder(name) || name == "ReceiveChannel" {
            return Some(false);
        }
        if is_container(name) || is_map(name) || name.ends_with("Array") || matches!(name, "String" | "CharSequence" | "Stream" | "IntRange" | "LongRange" | "CharRange" | "IntProgression") {
            return Some(true);
        }
        let plain = ["Any", "Unit", "Boolean", "Byte", "Char", "Short", "Int", "Long", "Float", "Double", "Pair", "Triple", "Result", "Entry", "IndexedValue"];
        plain.contains(&name).then_some(false)
    };
    if signature::function_type(ty).is_some() {
        return Some(false);
    }
    if let Some(told) = known(parts(ty).0) {
        return Some(told);
    }
    let mut unknown = false;
    for name in nav::with_supers(index, class_name(ty)) {
        let simple = name.rsplit('.').next().unwrap_or(&name);
        match known(simple) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => unknown |= !index.symbols_named(simple).any(|(_, _, s)| s.kind.is_type()),
        }
    }
    (!unknown).then_some(false)
}

/// The parameters of the lambda opened at `brace`, from the function it is
/// passed to; None when it is passed to none, or takes a receiver. `named`
/// of them have their names.
pub fn lambda_parameters(index: &ProjectIndex, text: &str, brace: usize, named: usize) -> Option<Vec<LambdaParameter>> {
    Infer::new(index, text).lambda_parameters(text, brace, named)
}

/// The brace of the lambda whose implicit parameter the `it` at `at` is.
pub fn it_lambda(index: &ProjectIndex, text: &str, at: usize) -> Option<usize> {
    Infer::new(index, text).lambda_parameter(text, at, "it", 0).map(|(brace, _)| brace)
}

/// The packages, as folders (`a/b`), where a file with this `text` finds
/// `name`: its own and those it imports it (or `*`) from.
pub(super) fn packages_of(text: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(package) = line.strip_prefix("package ") {
            out.push(package.trim().trim_end_matches(';').replace('.', "/"));
        } else if let Some(import) = line.strip_prefix("import ") {
            let import = import.split_whitespace().next().unwrap_or("").trim_end_matches(';');
            if let Some((package, last)) = import.rsplit_once('.')
                && (last == name || last == "*")
            {
                out.push(package.replace('.', "/"));
            }
        }
    }
    out
}

/// Whether the file at `path` is in one of the [`packages_of`] folders.
pub(super) fn in_packages(path: &str, packages: &[String]) -> bool {
    path.rsplit_once('/').is_some_and(|(folder, _)| packages.iter().any(|p| folder.strip_suffix(p.as_str()).is_some_and(|before| before.is_empty() || before.ends_with('/'))))
}

/// Whether each class `ty` names has the type arguments it needs:
/// `List` alone isn't a type.
fn is_writable(index: &ProjectIndex, ty: &str) -> bool {
    if ty.is_empty() || !is_complete(ty) {
        return false;
    }
    if let Some(f) = signature::function_type(ty) {
        return f.params.iter().chain([&f.returns]).all(|t| is_writable(index, t));
    }
    let (class, args) = parts(ty);
    if !args.is_empty() {
        return args.iter().all(|a| *a == "*" || is_writable(index, a));
    }
    let known = nested_types::well_known(ty);
    let builtin = is_container(known) || is_map(known) || is_holder(known) || matches!(known, "Pair" | "Triple" | "Result" | "Entry" | "IndexedValue" | "Array");
    !builtin && !index.symbols_named(class).any(|(p, _, s)| nav::names_type(s, &class_name(ty)) && s.kind.is_type() && p.ends_with(".kt") && index.read_text(p).is_some_and(|t| offset(&t, s).is_some_and(|at| !signature::class_type_params(&t, at).is_empty())))
}

/// The classes `ty` names that aren't visible in `text`, qualified: the
/// project's class of the name before a library's.
pub fn imports(index: &ProjectIndex, style: ImportStyle, text: &str, ty: &str) -> Vec<String> {
    use crate::domain::imports::{header, implicit_packages, is_implicit_type, is_visible};
    let h = header(text);
    let imported: Vec<String> = h.imports.iter().map(|(_, q)| q.clone()).chain(h.wildcards.iter().map(|w| format!("{w}.*"))).collect();
    let implicit = implicit_packages(style);
    let mut out: Vec<String> = Vec::new();
    for word in ty.split(|c: char| !is_word_char(c) && c != '.').filter(|w| w.starts_with(char::is_uppercase)) {
        // `FeedState.Shown`: the outer class.
        let name = word.split('.').next().unwrap_or(word);
        if is_implicit_type(style, name) {
            continue;
        }
        let qualified: Vec<String> = index
            .symbols_named(name)
            .filter(|(p, _, s)| s.kind.is_type() && (p.ends_with(".kt") || p.ends_with(".java")))
            .take(16)
            .filter_map(|(p, _, s)| {
                let package = crate::domain::debugger::package_of(&index.read_text(p)?);
                Some([package.as_str(), s.container.as_deref().unwrap_or_default(), name].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("."))
            })
            .collect();
        if qualified.iter().any(|q| is_visible(q, Some(&h.package), &imported, &implicit)) {
            continue;
        }
        out.extend(qualified.into_iter().next().filter(|q| !out.contains(q)));
    }
    out
}

/// A call's declaration, with what its type parameters stand for.
struct Callee {
    text: Rc<str>,
    signature: Signature,
    bound: HashMap<String, String>,
}

/// What the lambda opened at a brace is passed to, and as what.
enum Passed {
    /// After the parentheses.
    Trailing,
    /// Between them: `key = { … }`, `f({ … })`.
    Named(String),
    Position(usize),
}

/// What was found out for a question, or for all of those about one text
/// while [`keep`] holds it.
#[derive(Default)]
struct Found {
    /// The receivers of the lambdas asked for, by text and brace.
    lambdas: RefCell<HashMap<(*const u8, usize), Option<String>>>,
    texts: RefCell<HashMap<String, Option<Rc<str>>>>,
    /// The trees of the texts looked into, by their address.
    trees: RefCell<Vec<(*const u8, usize, Option<tree_sitter::Tree>)>>,
    /// The symbols of the texts that aren't the index's, by their address.
    own: RefCell<Vec<(*const u8, usize, Arc<Vec<Symbol>>)>>,
    /// What [`outer`](Infer::outer) found, by the text, the class and the
    /// name; None while it is looked for.
    outers: RefCell<HashMap<(*const u8, Option<Around>, String), Option<String>>>,
    /// The types of the expressions that end there.
    types: RefCell<HashMap<(*const u8, usize), Option<String>>>,
}

thread_local! {
    static KEPT: RefCell<Option<((*const u8, usize), Rc<Found>)>> = const { RefCell::new(None) };
}

/// While it is there, what is found out about a text and the declarations
/// it uses is kept for the next question about it on this thread.
pub(super) struct Keeping<'a>(std::marker::PhantomData<&'a str>);

pub(super) fn keep(text: &str) -> Keeping<'_> {
    KEPT.set(Some(((text.as_ptr(), text.len()), Rc::default())));
    Keeping(std::marker::PhantomData)
}

impl Drop for Keeping<'_> {
    fn drop(&mut self) {
        KEPT.set(None);
    }
}

struct Infer<'a> {
    index: &'a ProjectIndex,
    found: Rc<Found>,
    /// Whether it outlives the question.
    kept: bool,
    /// Where the expression ends whose declared type is asked for.
    uncast: Option<usize>,
    _question: Question,
}

impl<'a> Infer<'a> {
    fn new(index: &'a ProjectIndex, text: &str) -> Self {
        let kept = KEPT.with_borrow(|kept| kept.as_ref().filter(|(of, _)| *of == (text.as_ptr(), text.len())).map(|(_, found)| found.clone()));
        Infer { index, kept: kept.is_some(), found: kept.unwrap_or_default(), uncast: None, _question: Question::new() }
    }

    fn read(&self, path: &str) -> Option<Rc<str>> {
        self.found.texts.borrow_mut().entry(path.to_owned()).or_insert_with(|| self.index.read_text(path).map(Rc::from)).clone()
    }

    fn tree(&self, text: &str) -> Option<tree_sitter::Tree> {
        let key = (text.as_ptr(), text.len());
        let parsed = self.found.trees.borrow().iter().find(|t| (t.0, t.1) == key).map(|t| t.2.clone());
        parsed.unwrap_or_else(|| {
            let tree = symbols::parse(Lang::Kotlin, text);
            self.found.trees.borrow_mut().push((key.0, key.1, tree.clone()));
            tree
        })
    }

    /// The path of the index's file whose text `text` is.
    fn path_of(&self, text: &str) -> Option<String> {
        self.found.texts.borrow().iter().find(|(_, t)| t.as_ref().is_some_and(|t| std::ptr::eq(t.as_ptr(), text.as_ptr()))).map(|(path, _)| path.clone())
    }

    /// The symbols of a text that isn't the index's.
    fn own(&self, text: &str) -> Arc<Vec<Symbol>> {
        let key = (text.as_ptr(), text.len());
        let found = self.found.own.borrow().iter().find(|t| (t.0, t.1) == key).map(|t| t.2.clone());
        found.unwrap_or_else(|| {
            let symbols = symbols::extract_shared(Lang::Kotlin, text);
            self.found.own.borrow_mut().push((key.0, key.1, symbols.clone()));
            symbols
        })
    }

    /// The class whose nested one `name` means at `at`.
    fn outer(&self, text: &str, at: usize, name: &str) -> Option<String> {
        if !name.starts_with(char::is_uppercase) {
            return None;
        }
        let path = self.path_of(text);
        let own = if path.is_none() { Some(self.own(text)) } else { None };
        if !nested_types::any(self.index, own.as_deref().map(|s| &s[..]).unwrap_or_default(), name) {
            return None;
        }
        let symbols = match (&own, &path) {
            (Some(own), _) => &own[..],
            (None, path) => path.as_deref().and_then(|p| self.index.file(p)).map(|e| &e.symbols[..]).unwrap_or_default(),
        };
        let place = nav::position(text, at);
        let around = symbols.iter().filter(|s| s.kind.is_type() && (s.line, s.col) <= place && place.0 <= s.end_line).max_by_key(|s| (s.line, s.col));
        let around = nested_types::chain(around.map(nested_types::path_of).as_deref());
        let key = (text.as_ptr(), around.first().cloned(), name.to_owned());
        if let Some(found) = self.found.outers.borrow().get(&key) {
            return found.clone();
        }
        self.found.outers.borrow_mut().insert(key.clone(), None);
        let above = |class: &str| match own.as_ref().and_then(|own| own.iter().find(|s| s.kind.is_type() && nested_types::path_of(s) == class)) {
            Some(s) => std::iter::once(class.to_owned()).chain(super_types::classes_in(self.index, Lang::Kotlin, text, symbols, s).iter().flat_map(|ty| extensions::above(self.index, ty))).collect(),
            None => extensions::above(self.index, class),
        };
        let file = path.as_deref().map_or(File::Typed(text), File::Indexed);
        let found = nested_types::outer(self.index, &nested_types::Place { file, symbols, around }, name, &above);
        self.found.outers.borrow_mut().insert(key, found.clone());
        found
    }

    /// The type `ty` written at `at`, its nested classes with those they are
    /// in.
    fn scoped(&self, text: &str, at: usize, ty: &str) -> String {
        nested_types::qualified(ty, &|name| self.outer(text, at, name))
    }

    /// The type `ty` as code at `at` would write it.
    fn written_at(&self, text: &str, at: usize, ty: &str) -> String {
        nested_types::shortened(ty, &|name| self.outer(text, at, name))
    }

    /// The class that `end` ends the name of: `Dialog.Builder`.
    fn class_ending(&self, text: &str, end: usize) -> Option<String> {
        let (Tail::Name(segment), _) = tail(text, end)? else { return None };
        let name = segment.name.as_str();
        if segment.is_call() || !name.starts_with(char::is_uppercase) || !self.is_type(name) {
            return None;
        }
        let nested = |outer: &String| self.index.symbols_named(name).any(|(_, _, s)| s.kind.is_type() && nav::owned_by(s.container.as_deref(), outer));
        match segment.receiver {
            // `a.b.Dialog`: a package.
            Some(outer) => Some(self.class_ending(text, outer).filter(nested).map_or_else(|| name.to_owned(), |outer| format!("{outer}.{name}"))),
            None => Some(self.scoped(text, segment.at, name)),
        }
    }

    /// `segment` with its type arguments' nested classes told.
    fn told(&self, text: &str, mut segment: Segment) -> Segment {
        segment.type_args = segment.type_args.map(|args| self.scoped(text, segment.at, &args));
        segment
    }

    fn full(&self, text: &str, end: usize, depth: usize) -> Option<String> {
        let used = USED.get().unwrap_or(0);
        if depth > DEPTH || used > STEPS {
            return None;
        }
        let key = (text.as_ptr(), end);
        let memorable = self.kept && self.uncast.is_none();
        if let Some(known) = self.found.types.borrow().get(&key).filter(|_| memorable) {
            return known.clone();
        }
        USED.set(Some(used + 1));
        let ty = self.ending(text, end, depth);
        // None may only mean that it took too much.
        if memorable && (ty.is_some() || depth == 0 && used < STEPS / 2) {
            self.found.types.borrow_mut().insert(key, ty.clone());
        }
        ty
    }

    /// [`full`](Self::full), found out.
    fn ending(&self, text: &str, end: usize, depth: usize) -> Option<String> {
        let ty = match tail(text, end)?.0 {
            Tail::Text => Some("String".to_owned()),
            Tail::Literal(ty) => Some(ty.to_owned()),
            // `Topic::class`, `topic::class`.
            Tail::ClassLiteral(owner) => {
                let name = text[..owner].trim_end();
                let name = &name[name.rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + 1)..];
                let class = self.class_ending(text, owner).or_else(|| self.full(text, owner, depth + 1).map(|t| class_name(&t)));
                // A class the index has not, by its name.
                let class = class.or_else(|| name.starts_with(char::is_uppercase).then(|| name.to_owned()));
                Some(class.map_or_else(|| "KClass<?>".to_owned(), |c| format!("KClass<{c}>")))
            }
            Tail::Paren(range) => self.expression(text, range, depth + 1),
            Tail::Index(base) => {
                let ty = self.full(text, base, depth + 1)?;
                match parts(&ty) {
                    (name, args) if is_map(name) => known(args.get(1)).map(nullable),
                    _ => element(&ty),
                }
            }
            Tail::Name(mut segment) => {
                // `"$topic"`: the name in a string template.
                if let Some(name) = segment.name.strip_prefix('$') {
                    segment = Segment { name: name.to_owned(), at: segment.at + 1, ..segment };
                }
                let segment = self.told(text, segment);
                let ty = match segment.receiver {
                    Some(receiver) => self.member(text, &segment, receiver, depth).map(|t| if is_safe(text, receiver) { nullable(t) } else { t }),
                    None => self.name(text, &segment, depth),
                };
                if segment.is_call() { ty } else { self.cast(text, end, &segment, ty, depth) }
            }
        };
        if text[..end].trim_end().ends_with("!!") { ty.map(|t| t.trim_end_matches('?').to_owned()) } else { ty }
    }

    /// `ty` of the name or the member `segment` as the checks before it
    /// leave it: not null in `if (user != null)`, `Success` after `as Success`.
    fn cast(&self, text: &str, end: usize, segment: &Segment, ty: Option<String>, depth: usize) -> Option<String> {
        let name = segment.name.as_str();
        let end = segment.at + name.len().min(end - segment.at);
        let checked = || [" is ", " !is ", " as ", " as? "].iter().any(|op| super::file_facts::contains(text, &format!("{name}{op}"))) || super::file_facts::contains(text, " is ") && [format!("{name}) {{"), format!("when (val {name} = ")].iter().any(|subject| super::file_facts::contains(text, subject));
        if self.uncast == Some(end) || !ty.as_deref().is_some_and(|t| t.ends_with('?')) && !checked() || !smart_cast::has_checks(text) {
            return ty;
        }
        let (Some(tree), Some(start)) = (self.tree(text), chain_start(text, end)) else { return ty };
        let cast = smart_cast::at(&tree, text, start..end, &|end| self.is_stable(text, end, depth).unwrap_or(false));
        // By the text, for code that doesn't parse yet.
        let class = cast.ty.or_else(|| nav::smart_cast(text, segment.at, name).filter(|_| segment.receiver.is_none())).map(|ty| self.scoped(text, start, &ty));
        let class = class.map(|class| ty.as_deref().and_then(|from| self.with_arguments(&class, from)).unwrap_or(class));
        let ty = match (class, ty) {
            // It says less than the declaration: `is Any`.
            (Some(cast), Some(ty)) if class_name(&cast) == "Any" || nav::with_supers(self.index, class_name(&ty)).iter().any(|s| nav::owned_by(Some(s), &class_name(&cast))) => Some(ty),
            (Some(cast), _) => Some(cast),
            (None, ty) => ty,
        };
        if cast.not_null { ty.map(|t| t.trim_end_matches('?').to_owned()) } else { ty }
    }

    /// Whether the member whose name ends at `end` is a property that
    /// always gives the same value, by what the file's module can see.
    fn is_stable(&self, text: &str, end: usize, depth: usize) -> Option<bool> {
        let Tail::Name(segment) = tail(text, end)?.0 else { return None };
        let owner = self.full(text, segment.receiver?, depth + 1)?;
        let (path, symbol) = nav::with_supers(self.index, class_name(&owner))
            .iter()
            .find_map(|o| self.index.symbols_named(&segment.name).find(|(_, _, s)| nav::owned_by(s.container.as_deref(), o)).map(|(p, _, s)| (p, s)))?;
        if !path.ends_with(".kt") {
            return None;
        }
        let source = self.read(path)?;
        // Another module's could change without this one being compiled.
        let package = crate::domain::debugger::package_of(text);
        let same_module = || {
            let module = &path[..path.find("/src/")? + 5];
            let directory = format!("/{}", package.replace('.', "/"));
            Some(self.index.files.keys().any(|p| p.starts_with(module) && p.rsplit_once('/').is_some_and(|(d, _)| d.ends_with(&directory))))
        };
        if ProjectIndex::is_external(path) || crate::domain::debugger::package_of(&source) != package && (package.is_empty() || !same_module().unwrap_or(false)) {
            return None;
        }
        Some(smart_cast::is_stable(&source, offset(&source, symbol)?))
    }

    /// The type of the whole expression in `range`.
    fn expression(&self, text: &str, range: Range<usize>, depth: usize) -> Option<String> {
        let source = &text[range.clone()];
        let from = range.start + (source.len() - source.trim_start().len());
        let range = from..(range.start + source.trim_end().len()).max(from);
        let source = &text[range.clone()];
        if branches::starts(source)
            && let Some(found) = branches::of(&self.tree(text)?, text, &range)
        {
            return self.common(text, found, depth);
        }
        if source.is_empty() || ["object", "fun", "{", "return", "throw"].iter().any(|k| source.strip_prefix(k).is_some_and(|r| !r.starts_with(is_word_char))) {
            return None;
        }
        if let Some(at) = find_top(text, &range, "?:") {
            let left = self.expression(text, range.start..at, depth + 1).map(|t| t.trim_end_matches('?').to_owned());
            return left.or_else(|| self.expression(text, at + 2..range.end, depth + 1));
        }
        if branches::starts(source) {
            return None;
        }
        if ["&&", "||", "==", "!=", " is ", " !is ", " in ", " !in ", " < ", " > ", " <= ", " >= "].iter().any(|op| find_top(text, &range, op).is_some()) {
            return Some("Boolean".to_owned());
        }
        for (cast, nullable) in [(" as? ", "?"), (" as ", "")] {
            if let Some(at) = find_top(text, &range, cast) {
                let written = self.scoped(text, at, &type_text(&text[at + cast.len()..range.end])?.0);
                let from = (!written.contains('<')).then(|| self.expression(text, range.start..at, depth + 1)).flatten();
                let ty = from.and_then(|from| self.with_arguments(&written, &from)).unwrap_or(written);
                return Some(format!("{ty}{nullable}"));
            }
        }
        if let Some(at) = find_top(text, &range, " to ") {
            let of = |r: Range<usize>| self.expression(text, r, depth + 1).unwrap_or_else(|| "?".to_owned());
            return Some(format!("Pair<{}, {}>", of(range.start..at), of(at + 4..range.end)));
        }
        if let Some((op, at)) = [" step ", "..", " until ", " downTo "].into_iter().find_map(|op| Some((op, find_top(text, &range, op)?))) {
            let of = self.expression(text, range.start..at, depth + 1)?;
            return match op {
                " step " => Some(of.replace("Range", "Progression")).filter(|t| t.ends_with("Progression")),
                _ if matches!(of.as_str(), "Int" | "Long" | "Char") => Some(format!("{of}{}", if op == " downTo " { "Progression" } else { "Range" })),
                _ => None,
            };
        }
        for op in [" and ", " or ", " xor ", " shl ", " shr ", " ushr "] {
            if let Some(at) = find_top(text, &range, op) {
                let left = self.expression(text, range.start..at, depth + 1)?;
                return Some(left).filter(|t| matches!(t.as_str(), "Int" | "Long" | "UInt" | "ULong" | "Boolean"));
            }
        }
        for op in [" + ", " - ", " * ", " / ", " % "] {
            if let Some(at) = find_top(text, &range, op) {
                let left = self.expression(text, range.start..at, depth + 1)?;
                if op == " + " && left == "String" || matches!(op, " + " | " - ") && (is_container(parts(&left).0) || is_map(parts(&left).0)) {
                    return Some(left);
                }
                return arithmetic(&left, &self.expression(text, at + op.len()..range.end, depth + 1)?).map(str::to_owned);
            }
        }
        if source.starts_with('!') {
            return Some("Boolean".to_owned());
        }
        let start = signature::chain_start(text, range.end)?;
        (start == range.start || start > range.start && text[range.start..start].trim() == "-").then(|| self.full(text, range.end, depth + 1))?
    }

    /// The type the branches of an `if`, `when` or `try` have together.
    fn common(&self, text: &str, branches: Vec<Branch>, depth: usize) -> Option<String> {
        let mut null = false;
        let mut types: Vec<String> = Vec::new();
        for branch in branches {
            let ty = match branch {
                Branch::Leaves => continue,
                Branch::Unit => "Unit".to_owned(),
                Branch::Value(range) if &text[range.clone()] == "null" => {
                    null = true;
                    continue;
                }
                Branch::Value(range) => self.expression(text, range, depth + 1)?,
            };
            null |= ty.ends_with('?');
            let ty = ty.trim_end_matches('?').to_owned();
            if !types.contains(&ty) {
                types.push(ty);
            }
        }
        // `emptyList()` beside a `List<Topic>` is one too.
        let told: Vec<String> = types.iter().filter(|t| is_complete(t)).cloned().collect();
        types.retain(|t| is_complete(t) || !told.iter().any(|o| parts(o).0 == parts(t).0));
        let ty = match types.as_slice() {
            [] => "Nothing".to_owned(),
            [only] => only.clone(),
            [first, others @ ..] => {
                let others: Vec<Vec<String>> = others.iter().map(|t| self.supers(t)).collect();
                let same = |a: &str, b: &str| a == b || a.rsplit('.').next() == b.rsplit('.').next() && (!a.contains('.') || !b.contains('.'));
                self.supers(first).into_iter().find(|s| others.iter().all(|o| o.iter().any(|t| same(s, t))))?
            }
        };
        Some(if null { nullable(ty) } else { ty })
    }

    /// `ty` and the types above it, the nearest first.
    fn supers(&self, ty: &str) -> Vec<String> {
        let (mut name, args) = parts(ty);
        let args = if args.is_empty() { String::new() } else { format!("<{}>", args.join(", ")) };
        let mut out = vec![ty.to_owned()];
        while let Some(above) = library_super(name) {
            out.push(format!("{above}{args}"));
            name = above;
        }
        if out.len() == 1 {
            out.extend(nav::with_supers(self.index, class_name(ty)).into_iter().skip(1).filter(|s| s != "Any"));
        }
        out
    }

    /// What the lambda whose body is `body` returns: its last statement.
    fn lambda_result(&self, text: &str, body: Range<usize>, depth: usize) -> Option<String> {
        let source = &text[body.clone()];
        if ["if", "when", "try"].iter().any(|k| source.contains(k))
            && let Some(last) = self.tree(text).and_then(|tree| branches::last_of(&tree, body.start - 1..body.end + 1))
        {
            return self.expression(text, last, depth + 1);
        }
        let from = if destructuring::parameters(source).is_empty() { body.start } else { body.start + source.find("->")? + 2 };
        let end = from + text[from..body.end].trim_end().len();
        // The last statement starts on the line its last chain does.
        let start = signature::chain_start(text, end)?;
        let line = text[..start].rfind(['\n', ';']).map_or(0, |i| i + 1).max(from);
        let line = line + (text[line..start].len() - text[line..start].trim_start().len());
        // A block's or a condition's isn't the statement's own.
        if text[line..start].starts_with('}') {
            return None;
        }
        let line = if text[line..].starts_with("return@") { line + text[line..end].find(' ')? } else { line };
        self.expression(text, line..end, depth + 1)
    }

    /// What the function passed to `segment` returns: its trailing
    /// lambda, or a `Topic::asEntity` or `::Topic` between the parentheses.
    fn passed_result(&self, text: &str, segment: &Segment, item: Option<&str>, depth: usize) -> Option<String> {
        if let Some(body) = &segment.lambda {
            return self.lambda_result(text, body.clone(), depth);
        }
        let (_, argument) = arguments(text, segment.args.clone()?).pop()?;
        self.function_result(text, argument, item, depth)
    }

    /// What the function value in `range` returns.
    fn function_result(&self, text: &str, range: Range<usize>, item: Option<&str>, depth: usize) -> Option<String> {
        let source = &text[range.clone()];
        if source.starts_with('{') && source.ends_with('}') {
            return self.lambda_result(text, range.start + 1..range.end - 1, depth);
        }
        let (owner, name) = source.rsplit_once("::")?;
        if name == "class" || !name.chars().all(is_word_char) || name.is_empty() {
            return None;
        }
        let segment = Segment { name: name.to_owned(), at: range.end - name.len(), ..Segment::default() };
        let owner = owner.trim();
        if owner.is_empty() {
            if name.starts_with(char::is_uppercase) {
                return Some(self.scoped(text, segment.at, name)).filter(|n| !matches!(n.as_str(), "Pair" | "Triple"));
            }
            return self.returned(self.callee(text, &segment, None, depth)?, text, &segment, depth);
        }
        // `.map(FeedState::Success)`: a nested class's constructor.
        if name.starts_with(char::is_uppercase) && owner.starts_with(char::is_uppercase) {
            return Some(self.scoped(text, range.start, &format!("{owner}.{name}")));
        }
        let owner = if owner.starts_with(char::is_uppercase) { item.filter(|i| parts(i).0 == parts(owner).0).map_or_else(|| self.scoped(text, range.start, owner), str::to_owned) } else { self.full(text, range.start + owner.len(), depth + 1)? };
        self.returned(self.callee(text, &segment, Some(&owner), depth)?, text, &segment, depth)
    }

    /// The type of `receiver.name`, `receiver.name(…)`.
    fn member(&self, text: &str, segment: &Segment, receiver: usize, depth: usize) -> Option<String> {
        let name = segment.name.as_str();
        if let Some(ty) = self.class_ending(text, receiver) {
            match name {
                "entries" if !segment.is_call() => return Some(format!("List<{ty}>")),
                "values" if segment.is_call() => return Some(format!("Array<{ty}>")),
                "valueOf" => return Some(ty),
                _ => {}
            }
            if name.starts_with(char::is_uppercase) {
                let of_type = |kind: fn(SymbolKind) -> bool| self.index.symbols_named(name).any(|(_, _, s)| kind(s.kind) && nav::owned_by(s.container.as_deref(), &ty));
                return Some(match () {
                    _ if of_type(|k| k == SymbolKind::EnumMember) => ty,
                    // Other classes may have a `Success` too.
                    _ if of_type(SymbolKind::is_type) => format!("{ty}.{name}{}", segment.type_args.as_ref().map(|a| format!("<{a}>")).unwrap_or_default()),
                    // `val Color = Keys.Primary`, which isn't a class.
                    _ => {
                        let told = (!segment.is_call()).then(|| self.callee(text, segment, Some(&ty), depth).and_then(|c| self.returned(c, text, segment, depth))).flatten();
                        told.unwrap_or_else(|| name.to_owned())
                    }
                });
            }
            return self.returned(self.callee(text, segment, Some(&ty), depth)?, text, segment, depth);
        }
        let owner = self.full(text, receiver, depth + 1).or_else(|| self.by_nav(text, receiver, depth));
        let owner = if is_safe(text, receiver) { owner.map(|t| t.trim_end_matches('?').to_owned()) } else { owner };
        // Flow's functions are imported by name: the import tells what an
        // unknown receiver is.
        let owner = owner.or_else(|| (segment.is_call() && is_imported(text, &format!("kotlinx.coroutines.flow.{name}"))).then(|| "Flow<?>".to_owned()));
        if let Some(owner) = &owner {
            if let Some(ty) = self.library_result(text, segment, owner, depth) {
                return Some(ty);
            }
            if let Some(ty) = self.callee(text, segment, Some(owner), depth).and_then(|c| self.returned(c, text, segment, depth)) {
                return Some(ty);
            }
        }
        // `Outer.Inner(…)`, in a package or a type not indexed.
        if name.starts_with(char::is_uppercase) && segment.is_call() {
            return Some(name.to_owned());
        }
        let ty = match name {
            "toString" | "trim" | "lowercase" | "uppercase" | "substring" | "substringBefore" | "substringAfter" | "substringBeforeLast" | "substringAfterLast" | "joinToString" | "trimIndent" | "removePrefix" | "removeSuffix" | "readText" if segment.is_call() => "String",
            "toInt" | "count" | "indexOf" | "indexOfFirst" | "indexOfLast" | "hashCode" if segment.is_call() => "Int",
            "size" | "length" | "lastIndex" if !segment.is_call() => "Int",
            "toLong" if segment.is_call() => "Long",
            "toFloat" if segment.is_call() => "Float",
            "toDouble" if segment.is_call() => "Double",
            "isEmpty" | "isNotEmpty" | "isBlank" | "isNotBlank" | "isNullOrEmpty" | "isNullOrBlank" | "contains" | "startsWith" | "endsWith" | "any" | "all" | "none" if segment.is_call() => "Boolean",
            "lines" if segment.is_call() => "List<String>",
            "split" if segment.is_call() && owner.as_deref().is_some_and(|t| parts(t).0 == "String") => "List<String>",
            _ => return None,
        };
        Some(ty.to_owned())
    }

    /// What the standard library's and kotlinx.coroutines' generic
    /// functions make of an `owner`: they are known whether or not the
    /// libraries' sources are.
    fn library_result(&self, text: &str, segment: &Segment, owner: &str, depth: usize) -> Option<String> {
        let name = segment.name.as_str();
        let call = segment.is_call();
        let (outer, args) = parts(owner);
        let map = is_map(outer);
        let flow = is_flow(outer);
        let container = is_container(outer);
        let item = element(owner);
        let of = |wrapper: &str, item: Option<String>| Some(format!("{wrapper}<{}>", item?));
        let same = if flow { "Flow" } else if outer == "Sequence" { "Sequence" } else { "List" };
        // `map<Book, Item>(…)` says what it gives.
        let written = || segment.type_args.as_deref().and_then(|a| signature::split(a).pop().map(str::to_owned)).filter(|ty| ty != "_");
        let result = || written().or_else(|| self.passed_result(text, segment, item.as_deref(), depth));
        let own = || Some(owner.trim_end_matches('?').to_owned());
        if !call {
            return match name {
                "value" if is_holder(outer) => known(args.first()),
                "entries" if map => of("Set", item),
                "keys" if map => of("Set", known(args.first())),
                "values" if map => of("Collection", known(args.get(1))),
                "key" | "value" if outer == "Entry" => known(args.get(usize::from(name == "value"))),
                "first" | "second" if matches!(outer, "Pair" | "Triple") => known(args.get(usize::from(name == "second"))),
                "third" if outer == "Triple" => known(args.get(2)),
                "index" if outer == "IndexedValue" => Some("Int".to_owned()),
                "value" if outer == "IndexedValue" => known(args.first()),
                "replayCache" if flow => of("List", item),
                "indices" if container => Some("IntRange".to_owned()),
                _ => None,
            };
        }
        // Any type's.
        match name {
            "let" | "run" => return written().or_else(|| self.passed_result(text, segment, Some(owner), depth)),
            "also" | "apply" => return own(),
            "takeIf" | "takeUnless" => return own().map(nullable),
            "get" if matches!(outer, "Lazy" | "Provider") => return known(args.first()),
            "orEmpty" if map || container || outer == "String" => return own(),
            _ => {}
        }
        if map {
            let (key, value) = (args.first()?, args.get(1)?);
            return match name {
                "filter" | "filterNot" | "filterKeys" | "filterValues" | "toMap" | "plus" | "minus" | "onEach" => Some(format!("Map<{key}, {value}>")),
                "toMutableMap" => Some(format!("MutableMap<{key}, {value}>")),
                "toSortedMap" => Some(format!("SortedMap<{key}, {value}>")),
                "toList" => Some(format!("List<Pair<{key}, {value}>>")),
                "get" | "remove" => known(Some(value)).map(nullable),
                "getValue" | "getOrDefault" | "getOrElse" | "getOrPut" => known(Some(value)),
                "mapValues" => Some(format!("Map<{key}, {}>", result().unwrap_or_else(|| "?".to_owned()))),
                "mapKeys" => Some(format!("Map<{}, {value}>", result().unwrap_or_else(|| "?".to_owned()))),
                "map" | "mapNotNull" => of("List", result().map(|t| t.trim_end_matches('?').to_owned())),
                "flatMap" => of("List", written().or_else(|| element(&result()?))),
                "maxByOrNull" | "minByOrNull" | "firstOrNull" => item.map(nullable),
                "maxBy" | "minBy" | "first" => item,
                _ => None,
            };
        }
        if is_holder(outer) && matches!(name, "collectAsState" | "collectAsStateWithLifecycle" | "observeAsState") {
            return of("State", item.or_else(|| known(args.first())));
        }
        if !container && outer != "String" {
            return None;
        }
        // A string's own of these names give strings.
        if outer == "String" && !matches!(name, "map" | "mapNotNull" | "mapIndexed" | "first" | "last" | "firstOrNull" | "lastOrNull" | "find" | "toList" | "toSet" | "single" | "split" | "withIndex") {
            return None;
        }
        let unwrapped = |t: String| t.trim_end_matches('?').to_owned();
        match name {
            "split" => None,
            "map" | "mapIndexed" | "mapLatest" => of(same, result()),
            "mapNotNull" | "mapIndexedNotNull" => of(same, result().map(unwrapped)),
            "flatMap" | "flatMapLatest" | "flatMapConcat" | "flatMapMerge" | "flatMapIndexed" => of(same, written().or_else(|| element(&result()?))),
            "collectAsState" | "collectAsStateWithLifecycle" if flow => of("State", item),
            "stateIn" | "asStateFlow" if flow => of("StateFlow", item),
            "shareIn" | "asSharedFlow" if flow => of("SharedFlow", item),
            "distinctUntilChanged" | "distinctUntilChangedBy" | "onStart" | "onCompletion" | "catch" | "flowOn" | "conflate" | "buffer" | "debounce" | "sample" | "retry" | "retryWhen" | "cancellable" if flow => of("Flow", item),
            "asFlow" => of("Flow", item),
            "filterNotNull" => of(same, item.map(unwrapped)),
            "filterIsInstance" => of(same, segment.type_args.clone()),
            "toSet" => of("Set", item),
            "toMutableSet" => of("MutableSet", item),
            "toMutableList" => of("MutableList", item),
            "toList" => of("List", item),
            "asSequence" => of("Sequence", item),
            "asIterable" => of("Iterable", item),
            "union" | "intersect" | "subtract" => of("Set", item),
            "withIndex" => of(if flow { "Flow" } else { "Iterable" }, of("IndexedValue", item)),
            "partition" => item.map(|e| format!("Pair<List<{e}>, List<{e}>>")),
            "chunked" | "windowed" if segment.lambda.is_none() => of(same, of("List", item)),
            "zipWithNext" if segment.lambda.is_none() => of(same, item.map(|e| format!("Pair<{e}, {e}>"))),
            "groupBy" if segment.args.is_none() => item.as_ref().map(|e| format!("Map<{}, List<{e}>>", result().unwrap_or_else(|| "?".to_owned()))),
            "groupingBy" => None,
            "associateBy" if segment.args.is_none() => item.as_ref().map(|e| format!("Map<{}, {e}>", result().unwrap_or_else(|| "?".to_owned()))),
            "associateWith" => item.as_ref().map(|e| format!("Map<{e}, {}>", result().unwrap_or_else(|| "?".to_owned()))),
            "associate" => result().filter(|t| parts(t).0 == "Pair").map(|t| format!("Map<{}>", parts(&t).1.join(", "))),
            "toMap" => item.filter(|t| parts(t).0 == "Pair").map(|t| format!("Map<{}>", parts(&t).1.join(", "))),
            "flatten" => of(same, item.and_then(|t| element(&t))),
            "zip" if segment.lambda.is_none() => item.map(|e| {
                let other = segment.args.clone().and_then(|r| self.expression(text, r, depth + 1)).and_then(|t| element(&t));
                format!("List<Pair<{e}, {}>>", other.as_deref().unwrap_or("?"))
            }),
            _ if nav::SAME_ELEMENTS.contains(&name) => of(same, item),
            _ if nav::ELEMENT.contains(&name) => item.map(|t| if name.ends_with("OrNull") || matches!(name, "find" | "findLast") { format!("{}?", unwrapped(t)) } else { t }),
            _ => None,
        }
    }

    /// The type of `name`, `name(…)`, without a receiver.
    fn name(&self, text: &str, segment: &Segment, depth: usize) -> Option<String> {
        let (name, at) = (segment.name.as_str(), segment.at);
        if matches!(name, "this" | "super") {
            return None;
        }
        if !segment.is_call() {
            if let Some(ty) = destructuring::variable_type(self.index, text, at, name, depth + 1) {
                return ty;
            }
            if let Some((_, ty)) = self.lambda_parameter(text, at, name, depth) {
                return ty;
            }
            if let Some(ty) = self.loop_variable(text, at, name, depth) {
                return ty;
            }
            if let Some(ty) = self.declared(text, at, name, depth) {
                return ty;
            }
        } else if let Some(ty) = self.builder(text, segment, depth) {
            return Some(ty);
        }
        if name.starts_with(char::is_uppercase) && self.is_type(name) {
            let class = self.scoped(text, at, name);
            return Some(match &segment.type_args {
                Some(args) => format!("{class}<{args}>"),
                None => class,
            });
        }
        // `getTopics()` where `getTopics` is a use case or a lambda the
        // file declares: what calling it gives.
        if segment.is_call()
            && let Some(Some(ty)) = self.declared(text, at, name, depth + 1)
            && let Some(ty) = self.invoked(text, segment, &ty, depth)
        {
            return Some(ty);
        }
        let callee = self.callee(text, segment, None, depth);
        if callee.is_none() && name.starts_with(char::is_uppercase) && segment.is_call() {
            return Some(name.to_owned());
        }
        self.returned(callee?, text, segment, depth)
    }

    /// What `value(…)` gives for a `value` of type `ty`: a function type's
    /// result, else what `ty`'s `invoke` returns.
    fn invoked(&self, text: &str, segment: &Segment, ty: &str, depth: usize) -> Option<String> {
        if let Some(function) = signature::function_type(ty) {
            return known(Some(&function.returns.as_str()));
        }
        let invoke = Segment { name: "invoke".to_owned(), at: segment.at, args: segment.args.clone(), lambda: segment.lambda.clone(), type_args: segment.type_args.clone(), receiver: segment.receiver };
        self.returned(self.callee(text, &invoke, Some(ty), depth)?, text, &invoke, depth)
    }

    /// `as Result.Success` or `is Result.Success` on a `Result<Post>` is a
    /// `Result.Success<Post>`: Kotlin infers the arguments not written.
    fn with_arguments(&self, class: &str, from: &str) -> Option<String> {
        let (class, nullable) = class.strip_suffix('?').map_or((class, ""), |class| (class, "?"));
        let (from, given) = parts(from.trim_end_matches('?'));
        if class.contains('<') || given.is_empty() {
            return None;
        }
        let (path, _, symbol) = nested_types::declared(self.index, class).into_iter().find(|(_, entry, _)| entry.lang == Lang::Kotlin)?;
        let source = self.read(path)?;
        let params = signature::class_type_params(&source, crate::domain::rename::offset_of(&source, symbol.line, symbol.col)?);
        if params.is_empty() {
            return None;
        }
        let simple = |ty: &str| ty.rsplit('.').next().unwrap_or(ty).to_owned();
        let declared = format!("{class}<{}>", params.join(", "));
        let above = extensions::above(self.index, &declared).into_iter().skip(1).find(|ty| simple(parts(ty).0) == simple(from))?;
        let mut bound = vec!["?"; params.len()];
        for (want, has) in parts(&above).1.into_iter().zip(given) {
            if let Some(at) = params.iter().position(|p| p == want) {
                bound[at] = has;
            }
        }
        bound.iter().any(|b| *b != "?").then(|| format!("{class}<{}>{nullable}", bound.join(", ")))
    }

    fn is_type(&self, name: &str) -> bool {
        self.index.symbols_named(name).any(|(_, _, s)| s.kind.is_type())
    }

    /// `listOf(a)`, `mutableStateOf(x)`, `remember { … }`: what the well
    /// known functions make.
    fn builder(&self, text: &str, segment: &Segment, depth: usize) -> Option<String> {
        let name = segment.name.as_str();
        let written = segment.type_args.clone();
        let list = match name {
            "listOf" | "listOfNotNull" | "emptyList" | "buildList" => "List",
            "mutableListOf" | "arrayListOf" => "MutableList",
            "mutableStateListOf" => "SnapshotStateList",
            "setOf" | "emptySet" | "setOfNotNull" | "buildSet" => "Set",
            "mutableSetOf" | "hashSetOf" | "linkedSetOf" => "MutableSet",
            "sequenceOf" | "emptySequence" => "Sequence",
            "arrayOf" => "Array",
            "flowOf" | "emptyFlow" | "flow" | "channelFlow" | "callbackFlow" => "Flow",
            "MutableStateFlow" => "MutableStateFlow",
            "MutableSharedFlow" => "MutableSharedFlow",
            "mutableStateOf" => "MutableState",
            "viewModels" | "activityViewModels" | "inject" => "Lazy",
            "mapOf" | "emptyMap" | "buildMap" => "Map",
            "mutableMapOf" | "hashMapOf" | "linkedMapOf" => "MutableMap",
            "mutableStateMapOf" => "SnapshotStateMap",
            _ => "",
        };
        if !list.is_empty() {
            if let Some(args) = written {
                return Some(format!("{list}<{args}>"));
            }
            let of = |(_, r): (Option<String>, Range<usize>)| self.expression(text, r, depth + 1);
            let item = arguments(text, segment.args.clone().unwrap_or_default()).into_iter().take(3).find_map(of);
            if is_map(list) {
                return Some(match item.as_deref().map(parts) {
                    Some(("Pair", args)) => format!("{list}<{}>", args.join(", ")),
                    _ => format!("{list}<?, ?>"),
                });
            }
            // `emptyList()`: what it is used as tells.
            let item = item.unwrap_or_else(|| "?".to_owned());
            let item = if name.ends_with("NotNull") { item.trim_end_matches('?').to_owned() } else { item };
            return Some(format!("{list}<{item}>"));
        }
        let result = || self.passed_result(text, segment, None, depth);
        match name {
            "Pair" | "Triple" => Some(format!(
                "{name}<{}>",
                written.unwrap_or_else(|| {
                    let args = arguments(text, segment.args.clone().unwrap_or_default());
                    args.into_iter().map(|(_, r)| self.expression(text, r, depth + 1).unwrap_or_else(|| "?".to_owned())).collect::<Vec<_>>().join(", ")
                })
            )),
            "remember" | "rememberSaveable" | "run" | "runBlocking" | "runCatching" | "withContext" | "coroutineScope" => {
                let ty = written.or_else(result)?;
                Some(if name == "runCatching" { format!("Result<{ty}>") } else { ty })
            }
            "rememberUpdatedState" => self.argument(text, segment, 0, depth).map(|t| format!("State<{t}>")),
            "derivedStateOf" => written.or_else(result).map(|t| format!("State<{t}>")),
            "lazy" => written.or_else(result).map(|t| format!("Lazy<{t}>")),
            "snapshotFlow" => written.or_else(result).map(|t| format!("Flow<{t}>")),
            "with" => result(),
            "requireNotNull" | "checkNotNull" => self.argument(text, segment, 0, depth).map(|t| t.trim_end_matches('?').to_owned()),
            "hiltViewModel" | "viewModel" | "koinViewModel" | "get" => written,
            "buildString" => Some("String".to_owned()),
            "mutableIntStateOf" => Some("MutableState<Int>".to_owned()),
            "mutableFloatStateOf" => Some("MutableState<Float>".to_owned()),
            "combine" => result().map(|t| format!("Flow<{t}>")),
            _ => None,
        }
    }

    fn argument(&self, text: &str, segment: &Segment, at: usize, depth: usize) -> Option<String> {
        let (_, range) = arguments(text, segment.args.clone()?).into_iter().nth(at)?;
        self.expression(text, range, depth + 1)
    }

    /// The type a declaration's signature gives, by what is written or
    /// by its value.
    fn returned(&self, callee: Callee, text: &str, segment: &Segment, depth: usize) -> Option<String> {
        let Callee { text: source, signature, mut bound } = callee;
        let Some(ty) = &signature.returns else { return self.value(&source, signature.value?, depth) };
        // `invoke`d properties: `onClick()`.
        if signature.params.is_empty() && segment.is_call()
            && let Some(f) = signature::function_type(ty)
        {
            return substitute(&f.returns, &signature.type_params, &bound);
        }
        // A lambda's result tells the type parameters left.
        let open = signature.type_params.iter().any(|t| !bound.contains_key(t) && mentions(ty, t));
        if open {
            for (parameter, argument) in self.passed(text, segment, &signature) {
                let Some(f) = signature::function_type(&parameter) else { continue };
                if let Some(result) = self.function_result(text, argument, None, depth) {
                    unify(&f.returns, &result, &signature.type_params, &mut bound);
                }
            }
        }
        substitute(ty, &signature.type_params, &bound)
    }

    fn value(&self, source: &str, value: Value, depth: usize) -> Option<String> {
        match value {
            Value::Expression(range) => {
                // An `else` on its own line belongs to it.
                let end = if branches::starts(&source[range.clone()]) { self.tree(source).and_then(|tree| branches::end(&tree, range.start)) } else { None };
                self.expression(source, range.start..end.unwrap_or(range.end), depth + 1)
            }
            Value::Delegate(range) => {
                let ty = self.expression(source, range, depth + 1)?;
                let (outer, args) = parts(&ty);
                is_holder(outer).then(|| known(args.first()))?
            }
        }
    }

    /// The parameter types of `signature`, each with the argument passed
    /// for it (a trailing lambda with its braces).
    fn passed(&self, text: &str, segment: &Segment, signature: &Signature) -> Vec<(String, Range<usize>)> {
        let mut out = Vec::new();
        for (at, (name, range)) in segment.args.clone().map(|r| arguments(text, r)).unwrap_or_default().into_iter().enumerate() {
            let parameter = match &name {
                Some(name) => signature.params.iter().find(|(n, _)| n == name),
                None => signature.params.get(at),
            };
            out.extend(parameter.map(|(_, ty)| (ty.clone(), range)));
        }
        if let Some(body) = &segment.lambda {
            out.extend(signature.params.last().map(|(_, ty)| (ty.clone(), body.start - 1..body.end + 1)));
        }
        out
    }

    /// What `segment` calls (or reads): a member or extension of `owner`,
    /// or without one, of the implicit receivers, else a top-level one.
    fn callee(&self, text: &str, segment: &Segment, owner: Option<&str>, depth: usize) -> Option<Callee> {
        let name = segment.name.as_str();
        if name == "copy" && segment.is_call() {
            // A data class's own: what it is called on.
            let types = owner.map_or_else(|| self.implicit(text, segment.at, depth).into_iter().map(|r| r.ty).collect(), |ty| vec![ty.to_owned()]);
            let copied = types.iter().find_map(|ty| Some((ty, super::data_class::of(self.index, &class_name(ty))?)));
            if let Some((ty, class)) = copied {
                let bound = class.type_params.iter().cloned().zip(parts(ty).1.into_iter().map(str::to_owned)).collect();
                let returns = Some(ty.trim_end_matches('?').to_owned());
                return Some(Callee { text: self.read(class.path)?, signature: Signature { type_params: class.type_params, params: class.params, returns, ..Signature::default() }, bound });
            }
        }
        // `context.resources`: Java's `getResources()`.
        let getters = if segment.is_call() { Vec::new() } else { getters(name) };
        // Most names are only declared elsewhere, or nowhere.
        if !std::iter::once(name).chain(getters.iter().map(String::as_str)).any(|n| self.index.symbols_named(n).next().is_some()) {
            return None;
        }
        // The receivers' types and those above them, with their arguments.
        let above = |ty: &str| extensions::above(self.index, ty.trim_end_matches('?'));
        let types: Vec<String>;
        let owners: Vec<String> = match owner {
            Some(owner) => {
                types = above(owner);
                implicit_receivers::chain(self.index, owner)
            }
            None => {
                let mut owners: Vec<String> = Vec::new();
                let implicit = self.implicit(text, segment.at, depth);
                types = implicit.iter().flat_map(|r| above(&r.ty)).collect();
                let found = implicit.into_iter().map(|r| implicit_receivers::chain(self.index, &r.ty));
                for class in found.chain([special::receivers(self.index, Lang::Kotlin, text, "", segment.at)]).flatten() {
                    if !owners.contains(&class) {
                        owners.push(class);
                    }
                }
                owners
            }
        };
        let extension = |s: &Symbol| s.detail.as_deref().is_some_and(|d| d.split(' ').any(|w| w == "extension"));
        // The class an extension is declared on, from its detail; `*` and
        // `:Bound` are a type parameter's.
        let receiver = |s: &Symbol| s.detail.as_deref().and_then(|d| d.split(' ').find_map(|w| w.strip_prefix("on:"))).map(|on| parts(on.trim_end_matches('?')).0.to_owned());
        let mut found: Vec<(usize, usize, usize, &str, &Symbol)> = Vec::new();
        let mut java: Vec<(usize, &str, &super::store::FileEntry, &Symbol)> = Vec::new();
        for (path, entry, s) in self.index.symbols_named(name) {
            if entry.lang == Lang::Java {
                if let Some(rank) = owners.iter().position(|o| nav::owned_by(s.container.as_deref(), o)).filter(|_| s.kind.is_callable() == segment.is_call() && !java_interop::is_private(self.index, path, s)) {
                    java.push((rank, path, entry, s));
                }
                continue;
            }
            if entry.lang != Lang::Kotlin || !(s.kind.is_callable() || matches!(s.kind, SymbolKind::Property | SymbolKind::Field | SymbolKind::Constant | SymbolKind::Variable)) || s.kind == SymbolKind::Constructor {
                continue;
            }
            let far = usize::from(ProjectIndex::is_external(path));
            let rank = owners.iter().position(|o| nav::owned_by(s.container.as_deref(), o));
            match rank {
                Some(rank) if !extension(s) => found.push((rank, 0, far, path, s)),
                // An extension, or a top-level declaration.
                _ if s.container.is_none() || extension(s) => {
                    // The nearest receiver first; other types' extensions
                    // (each primitive array's `toSet`) aren't looked at.
                    let distance = match receiver(s).filter(|_| extension(s)) {
                        Some(on) if on.starts_with(['*', ':']) => owners.len(),
                        Some(on) => match owners.iter().position(|o| o.rsplit('.').next() == Some(on.as_str())) {
                            Some(distance) => distance,
                            None => continue,
                        },
                        None => owners.len(),
                    };
                    found.push((owners.len(), distance, far, path, s));
                }
                _ => {}
            }
        }
        // Java's members, but where Kotlin has a type of its own.
        if java.is_empty() && !found.iter().any(|f| f.0 < owners.len()) {
            for (path, entry, s) in getters.iter().flat_map(|n| self.index.symbols_named(n)).filter(|(_, e, _)| e.lang == Lang::Java) {
                let Some(rank) = owners.iter().position(|o| nav::owned_by(s.container.as_deref(), o)) else { continue };
                if super::java_types::is_getter(self.index, path, s) {
                    java.push((rank, path, entry, s));
                }
            }
        }
        for (rank, path, entry, s) in java {
            let class = s.container.as_deref().unwrap_or_default();
            if s.kind != SymbolKind::Constructor && !s.kind.is_type() && entry.holding_member(s).is_none() && Seen::of(self.index, Lang::Kotlin, path, class).has(&s.name, &owners) {
                found.push((rank, 0, usize::from(ProjectIndex::is_external(path)), path, s));
            }
        }
        // Of two as near, the one this file imports or shares a package
        // with (each app module has its own `DetailsScreen`), then by path:
        // the index keeps them in no order.
        let seen = packages_of(text, name);
        found.sort_by_cached_key(|&(rank, distance, far, path, s)| (rank, distance, far, !in_packages(path, &seen), path, s.line));
        let mut fallback = None;
        // Those that fit, as far from the receiver as the first that does.
        let mut fitting: Vec<Callee> = Vec::new();
        let mut nearest = None;
        for (rank, distance, _, path, s) in found.into_iter().take(40) {
            if nearest.is_some_and(|key| key != (rank, distance)) {
                break;
            }
            let member = rank < owners.len();
            let Some(source) = self.read(path) else { continue };
            let Some(at) = offset(&source, s) else { continue };
            let in_java = self.index.file(path).is_some_and(|e| e.lang == Lang::Java);
            let signature = if in_java { super::java_types::in_kotlin(&source, s) } else { Some(signature::signature(&source, at)) };
            let Some(signature) = signature else { continue };
            let signature = signature.placed(&|ty| nested_types::declared_type(self.index, path, s.container.as_deref(), ty));
            let mut bound = HashMap::new();
            let mut class_params = Vec::new();
            if member {
                // The class's own type parameters, and what they stand for.
                if let Some(container) = s.container.as_deref() {
                    let class = container.rsplit('.').next().unwrap_or(container);
                    let declared = self.index.symbols_named(class).find(|(p, _, c)| *p == path && c.kind.is_type() && nested_types::path_of(c) == container);
                    class_params = declared.and_then(|(_, _, c)| if in_java { Some(super::java_types::class_type_params(&source, c)) } else { offset(&source, c).map(|at| signature::class_type_params(&source, at)) }).unwrap_or_default();
                    if !class_params.is_empty()
                        && let Some(ty) = types.iter().find(|t| nav::owned_by(Some(container), &class_name(t)))
                    {
                        let args = parts(ty).1.into_iter().map(str::to_owned);
                        bound.extend(class_params.iter().cloned().zip(args).filter(|(_, ty)| !matches!(ty.as_str(), "?" | "*")));
                    }
                }
            } else {
                match (&signature.receiver, owner) {
                    (None, None) => {}
                    (Some(receiver), _) => {
                        let class = parts(receiver).0;
                        let generic = signature.type_params.iter().any(|t| t == class);
                        if !generic && !owners.iter().any(|o| nested_types::same(o, &class_name(receiver))) || owner.is_none() && generic {
                            continue;
                        }
                        // As the type above it that the extension is on.
                        if let Some(owner) = types.iter().find(|t| parts(t).0 == class).map(String::as_str).or(owner) {
                            // `Iterable<Long>.sum()` isn't a `List<Int>`'s.
                            let (on, has) = (parts(receiver).1, parts(owner).1);
                            let basic = |t: &str| BASIC.contains(&t);
                            if on.len() == has.len() && on.iter().zip(&has).any(|(on, has)| on != has && basic(on) && basic(has)) {
                                continue;
                            }
                            unify(receiver, owner, &signature.type_params, &mut bound);
                        }
                    }
                    (None, Some(_)) => continue,
                }
            }
            if let Some(args) = &segment.type_args {
                bound.extend(signature.type_params.iter().cloned().zip(signature::split(args).into_iter().map(str::to_owned)));
            }
            let mut signature = signature;
            if !signature.type_params.is_empty() {
                for (parameter, argument) in self.passed(text, segment, &signature) {
                    let open = signature.type_params.iter().any(|t| !bound.contains_key(t) && mentions(&parameter, t));
                    if open && signature::function_type(&parameter).is_none()
                        && let Some(ty) = self.expression(text, argument, depth + 1)
                    {
                        unify(&parameter, &ty, &signature.type_params, &mut bound);
                    }
                }
            }
            // A lambda passed for a `View.OnClickListener`.
            let lambda = segment.lambda.is_some() || segment.args.clone().is_some_and(|r| text[r.clone()].contains('{') || text[r].contains("::"));
            if lambda {
                for (_, ty) in &mut signature.params {
                    if signature.type_params.iter().all(|t| t != ty) && let Some(function) = self.converted(functional::Place::File(path), ty) {
                        *ty = function;
                    }
                }
            }
            // The class's parameters are substituted like the function's.
            signature.type_params.extend(class_params);
            let given = segment.args.clone().map_or(0, |r| arguments(text, r).len()) + usize::from(segment.lambda.is_some());
            // `replace(regex) { … }`: not the one taking two strings.
            let takes_lambda = segment.lambda.is_none() || signature.params.last().is_none_or(|(_, ty)| signature::function_type(ty).is_some());
            let fits = !segment.is_call() || takes_lambda && given <= signature.params.len() || signature.returns.as_deref().is_some_and(|t| signature::function_type(t).is_some());
            let callee = Callee { text: source, signature, bound };
            if fits {
                nearest = Some((rank, distance));
                fitting.push(callee);
            } else {
                fallback.get_or_insert(callee);
            }
        }
        if fitting.is_empty() {
            return fallback;
        }
        // Overloads that return different types (`max(Float, Float)`,
        // `max(Int, Int)`): the arguments tell, or nothing does.
        let same = |fitting: &[Callee]| fitting.iter().all(|c| c.signature.returns == fitting[0].signature.returns);
        if !same(&fitting) {
            let costs: Vec<Option<u32>> = fitting.iter().map(|c| self.cost(text, segment, &c.signature, depth)).collect();
            if let Some(best) = costs.iter().flatten().min() {
                let mut kept = costs.iter().map(|c| c.as_ref() == Some(best));
                fitting.retain(|_| kept.next().unwrap_or(false));
            }
            if !same(&fitting) {
                (fitting[0].signature.returns, fitting[0].signature.value) = (None, None);
            }
        }
        Some(fitting.swap_remove(0))
    }

    /// The function type a lambda has where `from` writes the type `ty` of a
    /// functional interface.
    fn converted(&self, from: functional::Place, ty: &str) -> Option<String> {
        functional::may_be(ty).then(|| functional::function(self.index, from, ty, &|p| self.read(p)))?
    }

    /// How far the arguments' types are from the parameters', as far as
    /// Kotlin's basic types tell; None when one can't be passed.
    fn cost(&self, text: &str, segment: &Segment, signature: &Signature, depth: usize) -> Option<u32> {
        let given = self.passed(text, segment, signature);
        // `groupBy { … }` has no value for `valueTransform`.
        let mut cost = 3 * signature.params.len().saturating_sub(given.len()) as u32;
        for (parameter, argument) in given {
            let passed = &text[argument.clone()];
            let (wanted, ty) = match signature::function_type(&parameter) {
                Some(f) => (f.returns, self.function_result(text, argument.clone(), None, depth + 1)),
                None => (parameter, self.expression(text, argument.clone(), depth + 1)),
            };
            let (wanted, Some(ty)) = (parts(&wanted).0, ty) else { continue };
            let has = parts(ty.trim_end_matches('?')).0;
            cost += match () {
                _ if wanted == has => 0,
                _ if wanted == "Unit" => 1,
                _ if has == "Int" && matches!(wanted, "Long" | "Short" | "Byte") && passed.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'_' | b'-')) => 1,
                _ if BASIC.contains(&wanted) && (BASIC.contains(&has) || self.is_type(has)) => return None,
                _ => 2,
            };
        }
        Some(cost)
    }

    /// The implicit receivers at `at`, innermost first.
    fn implicit(&self, text: &str, at: usize, depth: usize) -> Vec<Receiver> {
        implicit_receivers::places(Lang::Kotlin, text, at)
            .into_iter()
            .filter_map(|place| match place {
                Place::Lambda(brace) => self.lambda_receiver(text, brace, depth + 1).map(|ty| Receiver { ty, class: false }),
                Place::Type(ty) => Some(Receiver { ty: self.scoped(text, at, &ty), class: false }),
                Place::Class(ty) => Some(Receiver { ty, class: true }),
            })
            .collect()
    }

    /// What is `this` in the lambda opened at `brace`, when it has its own.
    fn lambda_receiver(&self, text: &str, brace: usize, depth: usize) -> Option<String> {
        let key = (text.as_ptr(), brace);
        if let Some(known) = self.found.lambdas.borrow().get(&key) {
            return known.clone();
        }
        // Asked for again while it is worked out: not known.
        self.found.lambdas.borrow_mut().insert(key, None);
        let found = self.find_lambda_receiver(text, brace, depth).map(|ty| ty.trim_end_matches('?').to_owned());
        self.found.lambdas.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_lambda_receiver(&self, text: &str, brace: usize, depth: usize) -> Option<String> {
        if depth > DEPTH {
            return None;
        }
        let (callee_end, passed) = passed_to(text, brace, brace_kind(text, brace))?;
        let (segment, callee_end) = callee_ending(text, callee_end)?;
        let mut segment = self.told(text, segment);
        if matches!(passed, Passed::Trailing) {
            segment.lambda = Some(brace + 1..brace + 1);
        } else {
            segment.args = Some(callee_end + 1..closing(text, callee_end).unwrap_or(brace));
        }
        let name = segment.name.as_str();
        // `x.apply { … }`: `x` itself, whatever it is.
        match (name, segment.receiver) {
            ("apply" | "run" | "runCatching", Some(receiver)) => return self.full(text, receiver, depth + 1).or_else(|| self.by_nav(text, receiver, depth)),
            ("with", None) => {
                let args = segment.args.clone()?;
                return self.argument(text, &segment, 0, depth).or_else(|| nav::receiver_type(self.index, Lang::Kotlin, &format!("{}.x", &text[..args.end]), args.end + 1, 0));
            }
            ("let" | "also" | "takeIf" | "takeUnless" | "use" | "forEach" | "map" | "filter" | "remember", _) => return None,
            _ => {}
        }
        let owner = segment.receiver.map(|r| self.full(text, r, depth + 1).or_else(|| self.by_nav(text, r, depth)));
        let given = |signature: &Signature| -> Option<String> {
            let parameter = match &passed {
                Passed::Trailing => signature.params.last(),
                Passed::Named(name) => signature.params.iter().find(|(n, _)| n == name),
                Passed::Position(at) => signature.params.get(*at),
            };
            signature::function_type(&parameter?.1)?.receiver
        };
        if !matches!(owner, Some(None))
            && let Some(mut callee) = self.callee(text, &segment, owner.as_ref().and_then(|o| o.as_deref()), depth)
        {
            let ty = given(&callee.signature)?;
            if let Some(args) = &segment.type_args {
                callee.bound.extend(callee.signature.type_params.iter().cloned().zip(signature::split(args).into_iter().map(str::to_owned)));
            }
            return substitute(&ty, &callee.signature.type_params, &callee.bound);
        }
        // The value it is called on isn't known: what every function of the
        // name gives.
        let mut classes: Vec<String> = Vec::new();
        for (path, entry, s) in self.index.symbols_named(name).filter(|(_, e, s)| e.lang == Lang::Kotlin && s.kind.is_callable()).take(8) {
            if owner.is_none() || entry.lang != Lang::Kotlin {
                return None;
            }
            let source = self.read(path)?;
            let signature = signature::signature(&source, offset(&source, s)?);
            let ty = given(&signature)?;
            let class = class_name(&ty);
            if signature.type_params.contains(&class) {
                return None;
            }
            if !classes.contains(&class) {
                classes.push(class);
            }
        }
        match &classes[..] {
            [only] => Some(only.clone()),
            _ => None,
        }
    }

    /// `name` as a parameter of a lambda around `at`: the lambda's brace,
    /// and the parameter's type when it can be told.
    fn lambda_parameter(&self, text: &str, at: usize, name: &str, depth: usize) -> Option<(usize, Option<String>)> {
        let mut end = at;
        for _ in 0..24 {
            let brace = unmatched_before(text, end, '{', '}')?;
            end = brace;
            let kind = brace_kind(text, brace);
            if matches!(kind, Brace::Declaration) {
                return None;
            }
            let Some((callee_end, passed)) = passed_to(text, brace, kind) else { continue };
            let params = destructuring::parameters(&text[brace + 1..]);
            let slot = if params.is_empty() { (name == "it").then_some(0) } else { params.iter().position(|p| p.split(':').next().is_some_and(|n| n.trim() == name)) };
            let Some(slot) = slot else { continue };
            if let Some((_, ty)) = params.get(slot).and_then(|p| p.split_once(':')) {
                return Some((brace, Some(self.scoped(text, brace, ty.trim()))));
            }
            let Some(segment) = call_with(text, brace, callee_end, &passed).map(|s| self.told(text, s)) else { return Some((brace, None)) };
            match self.parameter_type(text, &segment, &passed, slot, depth) {
                Slot::Type(ty) => return Some((brace, ty)),
                // A lambda without parameters has no `it`: one further out has.
                Slot::Missing => {}
            }
        }
        None
    }

    /// The type a function gives the `slot`th parameter of a lambda.
    fn parameter_type(&self, text: &str, segment: &Segment, passed: &Passed, slot: usize, depth: usize) -> Slot {
        let name = segment.name.as_str();
        let trailing = matches!(passed, Passed::Trailing | Passed::Position(_));
        let owner = segment.receiver.map(|r| self.full(text, r, depth + 1).or_else(|| self.by_nav(text, r, depth)));
        if let Some(owner) = &owner {
            let item = || owner.as_deref().and_then(element);
            if trailing && nav::IT_SCOPE.contains(&name) && slot == 0 {
                return Slot::Type(owner.as_deref().map(|t| t.trim_end_matches('?').to_owned()));
            }
            let indexed = usize::from(name.ends_with("Indexed") || name == "mapIndexedNotNull");
            let each = nav::EACH.contains(&name)
                || matches!(name, "mapLatest" | "flatMapLatest" | "flatMapConcat" | "flatMapMerge" | "collectLatest" | "collectIndexed" | "transform" | "transformLatest" | "onEachIndexed" | "associate" | "mapTo" | "filterTo" | "flatMapTo" | "flatMapIndexed" | "mapValues" | "mapKeys" | "distinctUntilChangedBy" | "sumBy" | "maxOfOrNull" | "minOfOrNull" | "firstNotNullOfOrNull" | "firstNotNullOf" | "dropLastWhile" | "takeLastWhile" | "sortBy" | "sortByDescending" | "groupingBy");
            let known_owner = owner.as_deref().is_some_and(|t| is_container(parts(t).0) || is_map(parts(t).0) || parts(t).0 == "String" || element(t).is_some());
            // Java's own, with the key and the value.
            if name == "forEach"
                && let Some(entry) = owner.as_deref().filter(|t| is_map(parts(t).0))
                && let Some(from) = segment.lambda.as_ref().map(|l| l.start).filter(|_| matches!(passed, Passed::Trailing))
                && destructuring::parameters(&text[from..]).len() == 2
            {
                return Slot::Type(known(parts(entry).1.get(slot)));
            }
            // The project's own `map` of some other class isn't these.
            if each && (known_owner || owner.is_none()) {
                return Slot::Type(if indexed == 1 && slot == 0 { Some("Int".to_owned()) } else if slot == indexed { item() } else { None });
            }
            if let Some(owner) = owner.as_deref() {
                let args = parts(owner).1;
                match name {
                    "filterKeys" if known_owner => return Slot::Type(known(args.first())),
                    "filterValues" if known_owner => return Slot::Type(known(args.get(1))),
                    "update" | "updateAndGet" | "getAndUpdate" if is_holder(parts(owner).0) => return Slot::Type(known(args.first())),
                    "fold" | "runningFold" if known_owner && slot == 1 => return Slot::Type(item()),
                    "fold" | "runningFold" if known_owner => return Slot::Type(self.argument(text, segment, 0, depth)),
                    "reduce" if known_owner => return Slot::Type(item()),
                    "combine" | "zip" if known_owner => return Slot::Type(if slot == 0 { item() } else { self.argument(text, segment, slot - 1, depth).and_then(|t| element(&t)) }),
                    _ => {}
                }
            }
        } else {
            let collection = |at: usize| self.argument(text, segment, at, depth).and_then(|t| element(&t));
            let items = || {
                let given = arguments(text, segment.args.clone().unwrap_or_default()).into_iter().find(|(n, _)| n.as_deref().is_none_or(|n| n == "items"));
                given.and_then(|(_, r)| self.expression(text, r, depth + 1))
            };
            match name {
                "combine" => {
                    // `combine(other) { mine, theirs -> }` in a flow's
                    // extension is `this.combine(other)`: an argument short.
                    if let Some(body) = segment.lambda.as_ref().filter(|_| matches!(passed, Passed::Trailing))
                        && arguments(text, segment.args.clone().unwrap_or_default()).len() + 1 == destructuring::parameters(&text[body.start..]).len()
                        && let Some(own) = self.implicit(text, segment.at, depth).iter().filter(|r| parts(&r.ty).0.ends_with("Flow")).find_map(|r| element(&r.ty))
                    {
                        return Slot::Type(slot.checked_sub(1).map_or(Some(own), collection));
                    }
                    return Slot::Type(collection(slot));
                }
                // The lazy lists' DSL.
                "items" | "itemsIndexed" => {
                    if let Some(ty) = items() {
                        let first = usize::from(name == "itemsIndexed");
                        return Slot::Type(if slot < first || ty == "Int" { Some("Int".to_owned()) } else { element(&ty) });
                    }
                }
                "with" | "run" | "apply" | "lazy" | "remember" | "rememberSaveable" | "derivedStateOf" | "launch" | "LaunchedEffect" => return Slot::Missing,
                _ => {}
            }
        }
        let Some(function) = self.lambda_function(text, segment, passed, owner.as_ref().and_then(|o| o.as_deref()), depth) else {
            // A composable's content; the scope functions' `this`.
            let content = name.starts_with(char::is_uppercase) || matches!(name, "apply" | "run" | "with");
            return if content && slot == 0 && matches!(passed, Passed::Trailing) { Slot::Missing } else { Slot::Type(None) };
        };
        let Some(FunctionType { params, .. }) = signature::function_type(&function.ty) else { return Slot::Type(None) };
        params.get(slot).map_or(Slot::Missing, |ty| Slot::Type(function.known(ty)))
    }

    /// The type of the parameter that a lambda `passed` to `segment` is for;
    /// None when what is called isn't known.
    fn lambda_function(&self, text: &str, segment: &Segment, passed: &Passed, owner: Option<&str>, depth: usize) -> Option<LambdaFunction> {
        let name = segment.name.as_str();
        let Some(callee) = self.callee(text, segment, owner, depth) else {
            // `Comparator<Topic> { a, b -> … }`, `View.OnClickListener { … }`.
            if !name.starts_with(char::is_uppercase) || !matches!(passed, Passed::Trailing) {
                return None;
            }
            let end = segment.at + name.len();
            let ty = format!("{}{}", self.scoped(text, segment.at, &text[chain_start(text, end)?..end]), segment.type_args.as_ref().map(|a| format!("<{a}>")).unwrap_or_default());
            let ty = self.converted(functional::Place::Text(text), &ty)?;
            return Some(LambdaFunction { ty, type_params: Vec::new(), bound: HashMap::new() });
        };
        let Callee { mut signature, bound, .. } = callee;
        let at = match passed {
            Passed::Trailing => signature.params.len().checked_sub(1),
            Passed::Named(name) => signature.params.iter().position(|(n, _)| n == name),
            Passed::Position(at) => Some(*at).filter(|at| *at < signature.params.len()),
        };
        let ty = at.map(|at| signature.params.swap_remove(at).1).unwrap_or_default();
        Some(LambdaFunction { ty, type_params: signature.type_params, bound })
    }

    /// See [`lambda_parameters`].
    fn lambda_parameters(&self, text: &str, brace: usize, named: usize) -> Option<Vec<LambdaParameter>> {
        let (end, passed) = passed_to(text, brace, brace_kind(text, brace))?;
        let segment = self.told(text, call_with(text, brace, end, &passed)?);
        let owner = segment.receiver.map(|r| self.full(text, r, 1).or_else(|| self.by_nav(text, r, 0)));
        let of = |name: Option<&str>, ty: Option<&str>| LambdaParameter { name: name.map(str::to_owned), ty: ty.map(str::to_owned), written: String::new() };
        if segment.name == "forEach"
            && let Some(owner) = owner.as_ref().and_then(|o| o.as_deref())
            && let Some(item) = element(owner)
        {
            // Kotlin's hides Java's, but for a map's key and value.
            let entry = parts(owner).1;
            return Some(if is_map(parts(owner).0) && named > 0 { vec![of(Some("t"), entry.first().copied()), of(Some("u"), entry.get(1).copied())] } else { vec![of(None, Some(&item))] });
        }
        let ty = |slot| match self.parameter_type(text, &segment, &passed, slot, 0) {
            Slot::Type(ty) => ty,
            Slot::Missing => None,
        };
        let Some(function) = self.lambda_function(text, &segment, &passed, owner.as_ref().and_then(|o| o.as_deref()), 0) else {
            // A function no file here declares: as far as its name tells.
            let known = (0..2).map_while(ty).map(|ty| of(None, Some(&ty)));
            return Some(known.collect());
        };
        let written = signature::function_type(&function.ty)?;
        if written.receiver.is_some() {
            return None;
        }
        let names = signature::parameter_names(&function.ty);
        Some(written.params.iter().enumerate().map(|(slot, written)| LambdaParameter { name: names.get(slot).cloned().flatten(), ty: ty(slot), written: written.clone() }).collect())
    }

    /// The type of `name` as the variable of a `for` around `at`.
    fn loop_variable(&self, text: &str, at: usize, name: &str, depth: usize) -> Option<Option<String>> {
        let named = |&i: &usize| text[..i].trim_end().strip_suffix('(').is_some_and(|b| b.trim_end().ends_with("for"));
        if !nav::word_starts(text, name).iter().take_while(|&&i| i + name.len() <= at).any(named) {
            return None;
        }
        let re = cached_regex(&format!(r"\bfor\s*\(\s*{}\s*(?::\s*([\w.<>?, ]+?)\s*)?\bin\s+", regex::escape(name)))?;
        let (start, written, close) = re
            .captures_iter(&text[..at])
            .filter_map(|c| {
                let whole = c.get(0)?;
                let close = closing(text, whole.start() + whole.as_str().find('(')?)?;
                (at > close && destructuring::in_loop(text, close, at)).then(|| (whole.end(), c.get(1).map(|t| t.as_str().to_owned()), close))
            })
            .last()?;
        if let Some(ty) = written {
            return Some(Some(self.scoped(text, start, &ty)));
        }
        let range = start..close;
        if ["..", " until ", " downTo "].iter().any(|op| find_top(text, &range, op).is_some()) {
            return Some(Some("Int".to_owned()));
        }
        Some(self.expression(text, range, depth + 1).and_then(|t| element(&t)))
    }

    /// The type of the variable, parameter or property `name` this file
    /// declares and `at` sees, the innermost; `Some(None)` when its type
    /// can't be told.
    fn declared(&self, text: &str, at: usize, name: &str, depth: usize) -> Option<Option<String>> {
        let (_, value) = declaration(text, at, name)?;
        Some(match value {
            Declared::Written(ty) => Some(self.scoped(text, at, &ty)),
            Declared::Value(value) => self.value(text, value?, depth),
        })
    }

    /// What the plain lookups make of the expression ending at `end`:
    /// Java's members among others.
    fn by_nav(&self, text: &str, end: usize, depth: usize) -> Option<String> {
        if depth > 4 {
            return None;
        }
        let probe = symbols::probe(Lang::Kotlin, text, end);
        nav::receiver_type(self.index, Lang::Kotlin, &probe, end + 1, depth + 1)
    }
}

/// The type of a parameter that takes a lambda, and what its type
/// parameters stand for in a call.
struct LambdaFunction {
    ty: String,
    type_params: Vec<String>,
    bound: HashMap<String, String>,
}

impl LambdaFunction {
    fn known(&self, ty: &str) -> Option<String> {
        substitute(ty, &self.type_params, &self.bound).and_then(|ty| known(Some(&ty.as_str())))
    }
}

/// A parameter of a lambda: its name where the function declares one, and
/// its type where it can be told.
pub struct LambdaParameter {
    pub name: Option<String>,
    pub ty: Option<String>,
    /// Its type as the function has it: `T`.
    pub written: String,
}

/// What a function says about one of its lambda's parameters.
enum Slot {
    Type(Option<String>),
    /// It has no such parameter.
    Missing,
}

/// How a declaration in the file gives its type.
enum Declared {
    Written(String),
    Value(Option<Value>),
}

/// The innermost declaration of `name` that `at` sees: a parameter in its
/// function, a `val` or `var` in its block, with where its scope starts.
fn declaration(text: &str, at: usize, name: &str) -> Option<(usize, Declared)> {
    let mut found: Vec<(usize, bool)> = Vec::new();
    for &i in nav::word_starts(text, name).iter() {
        let end = i + name.len();
        if i == at {
            continue;
        }
        let before = text[..i].trim_end();
        let property = before.len() < i && (before.ends_with("val") || before.ends_with("var")) && !before[..before.len() - 3].ends_with(is_word_char);
        if !property && !text[end..].trim_start().starts_with(':') || text[end..].trim_start().starts_with("::") {
            continue;
        }
        found.push((i, property));
    }
    if found.is_empty() {
        return None;
    }
    // The brackets around each, and around `at`, in one pass.
    let mut places: Vec<usize> = found.iter().map(|(i, _)| *i).chain([at]).collect();
    places.sort_unstable();
    let open = signature::open_brackets(text, &places);
    let around = |i: usize| places.binary_search(&i).ok().and_then(|n| open[n].as_deref());
    // In a string template, `at` has no place of its own.
    let blocks: Vec<usize> = match around(at) {
        Some(open) => open.iter().copied().filter(|o| text[*o..].starts_with('{')).collect(),
        None => std::iter::successors(unmatched_before(text, at, '{', '}'), |b| unmatched_before(text, *b, '{', '}')).collect(),
    };
    // The nearest before `at` first: once one is in scope, those starting
    // before its scope are around it, hidden.
    let after = found.partition_point(|(i, _)| *i < at);
    let mut best: Option<(usize, usize)> = None;
    for &(i, property) in found[..after].iter().rev().chain(&found[after..]).take(MAX_DECLARATIONS) {
        // A constructor's parameter may still hide a member.
        if i < at && property && best.is_some_and(|(s, _)| s > i) {
            continue;
        }
        let Some(open) = around(i) else { continue };
        let Some(scope) = scope(text, i, at, property, open, &blocks) else { continue };
        if best.is_none_or(|(s, _)| scope > s) {
            best = Some((scope, i));
        }
    }
    let (scope, i) = best?;
    let end = i + name.len();
    let after = end + (text[end..].len() - text[end..].trim_start().len());
    let many = text[..i].trim_end().strip_suffix("vararg").is_some_and(|b| !b.ends_with(is_word_char));
    let declared = match text[after..].strip_prefix(':').and_then(|t| type_text(t.trim_start())) {
        Some((ty, _)) if many => Declared::Written(vararg(&ty)),
        // `field = MutableStateFlow(0)`: here, the property is that.
        Some((ty, len)) => match super::context_parameters::backing_field(text, i, text.len() - text[after + 1..].trim_start().len() + len) {
            Some(field) => match text[field..].trim_start().strip_prefix(':').and_then(|t| type_text(t.trim_start())) {
                Some((ty, _)) => Declared::Written(ty),
                None => Declared::Value(signature::value(text, field)),
            },
            None => Declared::Written(ty),
        },
        None => Declared::Value(signature::value(text, end)),
    };
    Some((scope, declared))
}

/// Where the scope of the declaration at `i` starts, when `at` is in it:
/// `open` are the brackets around `i`, `blocks` the braces around `at`.
fn scope(text: &str, i: usize, at: usize, property: bool, open: &[usize], blocks: &[usize]) -> Option<usize> {
    let innermost = open.last().copied();
    let brace = innermost.filter(|o| text[*o..].starts_with('{'));
    if let Some(paren) = innermost.filter(|_| brace.is_none()) {
        // A parameter comes before what sees it.
        if paren > at || !text[paren..].starts_with('(') {
            return None;
        }
        let line = text[..paren].rfind('\n').map_or(0, |n| n + 1);
        let head = &text[line..paren];
        let close = closing(text, paren)?;
        // Past the result or the supertypes, to the body.
        let body = |mut from: usize| {
            from += text[from..].len() - text[from..].trim_start().len();
            if let Some(ty) = text[from..].strip_prefix(':') {
                let skipped = ty.len() - ty.trim_start().len();
                from += 1 + skipped + type_text(ty.trim_start()).map_or(0, |(_, end)| end);
                from += text[from..].len() - text[from..].trim_start().len();
            }
            from
        };
        if cached_regex(r"\bfun\b[^(){}=]*$")?.is_match(head) {
            let from = body(close + 1);
            let to = if text[from..].starts_with('{') { closing(text, from).unwrap_or(text.len()) } else if let Some(e) = text[from..].strip_prefix('=') { signature::expression_end(text, text.len() - e.trim_start().len()) } else { close };
            return (paren < at && at <= to).then_some(paren);
        }
        if cached_regex(r"\b(?:class|constructor)\b[^(){}=]*(?:\([^()]*\)[^(){}=]*)*$")?.is_match(head) {
            // `: Base(x), Other {`.
            let rest = &text[close + 1..];
            // `constructor(a: Int) : this(a, 1)` has no body.
            let call = cached_regex(r"^\s*:\s*(?:this|super)\s*\(")?.find(rest).and_then(|m| closing(text, close + m.end()));
            let after = call.unwrap_or(close) + 1;
            let open = text[after..].find('{').filter(|o| !text[after..after + o].contains("\n\n") && !text[after..after + o].contains(';')).map(|o| after + o);
            let to = open.map_or(after - 1, |o| closing(text, o).unwrap_or(text.len()));
            if !(paren < at && at <= to) {
                return None;
            }
            // `class A(x: B) { val x = x.c() }`: what isn't a property is
            // seen where the class is initialized only, over the members.
            return match open.filter(|o| *o < at && !property && is_class_body(text, *o)) {
                Some(open) => is_initializer(text, open, blocks.iter().copied().filter(|b| *b > open).min().unwrap_or(at)).then_some(open + 2),
                None => Some(paren),
            };
        }
        if cached_regex(r"\bcontext\s*$")?.is_match(head) {
            return super::context_parameters::sees(text, i, at).then_some(paren);
        }
        // `when (val x = …) {`, `catch (e: IOException) {`.
        if !property && !head.trim_end().ends_with("catch") {
            return None;
        }
        let from = body(close + 1);
        let to = if text[from..].starts_with('{') { closing(text, from).unwrap_or(text.len()) } else { close };
        return (close < at && at <= to).then_some(paren);
    }
    if !property {
        return None;
    }
    // Not in its own initializer, nor before a local declaration of it.
    if i < at {
        let name_end = i + text[i..].find(|c: char| !is_word_char(c)).unwrap_or(0);
        if let Some(Value::Expression(range) | Value::Delegate(range)) = signature::value(text, name_end)
            && range.start <= at
            && at < range.end
        {
            return None;
        }
    }
    match brace {
        None => Some(0),
        Some(brace) => {
            let member = matches!(brace_kind(text, brace), Brace::Declaration) && is_class_body(text, brace);
            ((member || i < at) && blocks.contains(&brace)).then_some(brace + 1)
        }
    }
}

/// Whether `at`, right in the class body that `open` starts, is in what
/// makes an instance: a property's value or delegate, an `init` block.
fn is_initializer(text: &str, open: usize, at: usize) -> bool {
    let Some(re) = cached_regex(r"\b(?:val|var|fun|init|constructor|class|object|interface|[gs]et\s*\()") else { return false };
    let words: Vec<_> = re.find_iter(&text[open..at]).collect();
    let direct = |start: usize| unmatched_before(text, start, '{', '}') == Some(open) && unmatched_before(text, start, '(', ')').is_none_or(|p| p < open);
    words.into_iter().rev().find(|m| direct(open + m.start())).is_some_and(|m| matches!(m.as_str(), "val" | "var" | "init"))
}

/// Whether the brace at `brace` opens a class's body, not a function's.
pub(super) fn is_class_body(text: &str, brace: usize) -> bool {
    let head = text[..brace].trim_end();
    let from = head.rfind(['{', '}', ';']).map_or(0, |i| i + 1);
    let Some(re) = cached_regex(r"\b(fun|class|object|interface|init|get|set|constructor)\b") else { return false };
    // Not `"set-cookie"`.
    let in_code = |at: usize| {
        let line = head[..at].rfind('\n').map_or(0, |n| n + 1);
        nav::code_chars(&head[line..]).into_iter().any(|(i, _)| line + i == at)
    };
    let first = re.find_iter(&head[from..]).find(|m| m.as_str() != "constructor" && in_code(from + m.start())).map(|m| m.as_str());
    matches!(first, Some("class" | "object" | "interface"))
}

/// The name called that ends at `end`, and where it does without its type
/// arguments: `source<Int>`.
fn callee_ending(text: &str, end: usize) -> Option<(Segment, usize)> {
    let head = text[..end].trim_end();
    let (end, type_args) = if head.ends_with('>') && !head.ends_with("->") {
        let open = unmatched_before(text, head.len() - 1, '<', '>')?;
        (open, Some(text[open + 1..head.len() - 1].to_owned()))
    } else {
        (end, None)
    };
    let (Tail::Name(mut segment), _) = tail(text, end)? else { return None };
    segment.type_args = segment.type_args.or(type_args);
    Some((segment, end))
}

/// The call, its callee ending at `end`, that the lambda opened at `brace`
/// is passed to.
fn call_with(text: &str, brace: usize, end: usize, passed: &Passed) -> Option<Segment> {
    let (mut segment, end) = callee_ending(text, end)?;
    if matches!(passed, Passed::Trailing) {
        segment.lambda = Some(brace + 1..brace + 1);
    } else {
        segment.args = Some(end + 1..closing(text, end).unwrap_or(brace));
    }
    Some(segment)
}

/// What the lambda opened at `brace` is passed to: where the callee ends,
/// and as which argument.
fn passed_to(text: &str, brace: usize, kind: Brace) -> Option<(usize, Passed)> {
    match kind {
        Brace::Declaration => None,
        Brace::Lambda(_) => Some((brace, Passed::Trailing)),
        Brace::Other => {
            // `f(key = { … })`: inside a call's parentheses.
            let open = unmatched_before(text, brace, '(', ')')?;
            if unmatched_before(text, brace, '{', '}').is_some_and(|outer| outer > open) {
                return None;
            }
            let before = arguments(text, open + 1..brace + 1);
            let (name, range) = before.last()?;
            (range.start == brace).then(|| (open, name.clone().map_or(Passed::Position(before.len() - 1), Passed::Named)))
        }
    }
}

/// Where the symbol's name is in its file's text.
fn offset(text: &str, s: &Symbol) -> Option<usize> {
    let mut line = 0;
    for _ in 0..s.line {
        line += text[line..].find('\n')? + 1;
    }
    let mut units = 0;
    for (i, c) in text[line..].char_indices() {
        if units >= s.col as usize {
            return text[line + i..].starts_with(&s.name).then_some(line + i);
        }
        units += c.len_utf16();
    }
    None
}

/// Whether the file imports `path` by name.
fn is_imported(text: &str, path: &str) -> bool {
    text.match_indices(path).any(|(i, _)| text[..i].ends_with("import ") && text[i + path.len()..].starts_with(['\n', '\r']))
}

/// Whether `word` is one of the names in the type `ty`.
fn mentions(ty: &str, word: &str) -> bool {
    ty.split(|c: char| !is_word_char(c)).any(|w| w == word)
}

/// Binds the type parameters in `pattern` to what `actual` has there:
/// `List<T>` and `List<Topic>` → `T` = `Topic`.
pub(super) fn unify(pattern: &str, actual: &str, params: &[String], bound: &mut HashMap<String, String>) {
    let bare = pattern.trim().trim_end_matches('?').trim();
    if params.iter().any(|p| p == bare) {
        if !matches!(actual, "?" | "*" | "") {
            bound.entry(bare.to_owned()).or_insert_with(|| actual.trim_end_matches('?').to_owned());
        }
        return;
    }
    if signature::function_type(pattern).is_some() {
        return;
    }
    let (wants, has) = (parts(pattern).1, parts(actual).1);
    if wants.len() == has.len() {
        for (want, has) in wants.into_iter().zip(has) {
            unify(want, has, params, bound);
        }
    }
}

/// `ty` with its type parameters replaced by what they stand for; an
/// unknown one is `?`, or nothing when it is all there is.
pub(super) fn substitute(ty: &str, params: &[String], bound: &HashMap<String, String>) -> Option<String> {
    if params.is_empty() {
        return Some(ty.to_owned());
    }
    let mut out = String::with_capacity(ty.len());
    let mut rest = ty;
    while !rest.is_empty() {
        let end = rest.find(|c: char| !is_word_char(c)).unwrap_or(rest.len());
        if end == 0 {
            let c = rest.chars().next()?;
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let word = &rest[..end];
        match bound.get(word) {
            Some(ty) => out.push_str(ty),
            None if params.iter().any(|p| p == word) => out.push('?'),
            None => out.push_str(word),
        }
        rest = &rest[end..];
    }
    let out = out.replace("??", "?");
    (!out.starts_with('?')).then_some(out)
}

/// The type parameters `params` that `actual` gives a value where
/// `pattern` is written (`T` in `Iterable<T>`), and `text`s with them put in:
/// what isn't told stays as written, as completion shows a signature.
pub fn instantiate(pattern: &str, actual: &str, params: &[String], texts: &mut [&mut Option<String>]) {
    let mut bound = HashMap::new();
    unify(pattern, actual, params, &mut bound);
    bound.retain(|_, ty| is_complete(ty));
    if bound.is_empty() {
        return;
    }
    for text in texts.iter_mut().filter_map(|t| t.as_mut()) {
        *text = filled(text, &bound);
    }
}

/// `text` with what type parameters stand for in their place, those that
/// aren't `bound` as they are.
pub(super) fn filled(text: &str, bound: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let end = rest.find(|c: char| !is_word_char(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end.max(if end == 0 { c.len_utf8() } else { 0 }));
        // Not a parameter's name: `T: T`.
        match bound.get(word).filter(|_| !after.starts_with(": ")) {
            Some(ty) => out.push_str(ty),
            None => out.push_str(word),
        }
        rest = after;
    }
    out.replace("??", "?")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "package data

data class Topic(val id: String, val name: String?, val tags: List<String>)
data class Entity(val topic: Topic)

fun Entity.asTopic() = topic
fun Topic.asEntity(): Entity = Entity(this)

val sampleTopics = listOf(Topic(\"1\", null, emptyList()))

enum class Mode { ON, OFF }

interface Repository {
    val user: Flow<Topic>
    fun getTopics(
        ids: Set<String> = emptySet(),
        limit: Int = 1,
    ): Flow<
        List<Topic>,
        >
    fun getOne(id: String): Flow<Topic?>
}

open class Base {
    protected lateinit var repository: Repository
    val cached get() = sampleTopics.firstOrNull() ?: Topic(\"\", null, emptyList())
}

class Box<T>(val content: T) {
    fun load(): Result<T> = TODO()
}

fun <T, R> List<T>.convert(block: (index: Int, item: T) -> R): Map<T, R> = TODO()
fun <T> choose(from: List<T>, onPick: (T) -> Unit, title: () -> String) {}
@Composable fun TopicList(topics: List<Topic>, onClick: (Topic) -> Unit, content: @Composable () -> Unit) {}
";

    /// The type of the expression before the `|`.
    fn typed(text: &str) -> Option<String> {
        let (dir, index) = nav::tests::project(&[("data/Model.kt", MODEL)]);
        let at = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let found = full_type(&index, &text, at, 0);
        std::fs::remove_dir_all(&dir).ok();
        found
    }

    /// In a function of a class with a repository.
    fn local(body: &str) -> Option<String> {
        typed(&format!("class Model(private val repository: Repository, val box: Box<Topic>) : Base() {{\n    fun f(topics: List<Topic>) {{\n{body}\n    }}\n}}\n"))
    }

    #[test]
    fn a_local_has_its_initializers_type() {
        assert_eq!(local("val all = repository.getTopics(limit = 2).first()\nall|").as_deref(), Some("List<Topic>"));
        assert_eq!(local("val first = repository\n    .getTopics()\n    .map { it.first() }\nfirst|").as_deref(), Some("Flow<Topic>"));
        assert_eq!(local("val one = topics[0]\none|").as_deref(), Some("Topic"));
        assert_eq!(local("val name = topics.find { it.id == \"\" }?.name ?: \"none\"\nname|").as_deref(), Some("String"));
        assert_eq!(local("val ok = topics.size == 1 && x\nok|").as_deref(), Some("Boolean"));
        assert_eq!(local("val pair = topics.first() to 1\npair|").as_deref(), Some("Pair<Topic, Int>"));
        assert_eq!(local("val x = other as? Topic\nx|").as_deref(), Some("Topic?"));
        assert_eq!(local("val x = unknown()\nx|"), None);
        assert_eq!(local("val e = sampleTopics.map(Topic::asEntity)\ne|").as_deref(), Some("List<Entity>"));
        assert_eq!(local("val e = Mode.entries.first()\ne|").as_deref(), Some("Mode"));
        assert_eq!(local("val name = topics.find { it.id == \"\" }?.name\nname|").as_deref(), Some("String?"));
        assert_eq!(local("val first = topics.firstOrNull()!!\nfirst|").as_deref(), Some("Topic"));
        assert_eq!(local("val byId = topics.associateBy { it.id }\nbyId[\"\"]|").as_deref(), Some("Topic?"));
    }

    #[test]
    fn context_parameters_and_backing_fields() {
        assert_eq!(typed("context(repository: Repository, one: Topic)\nprivate fun f(a: Int) = repository.getTopics().first() + one|\n").as_deref(), Some("Topic"));
        assert_eq!(typed("context(repository: Repository)\nprivate val Topic.all get() = repository.getTopics()|\n").as_deref(), Some("Flow<List<Topic>>"));
        assert_eq!(typed("context(one: Topic)\nfun f() = 1\nfun g() = one|\n"), None);
        assert_eq!(typed("class A {\n    val all: Collection<Topic>\n        field = sampleTopics\n    fun f() = all|\n}\n").as_deref(), Some("List<Topic>"));
        assert_eq!(typed("class A {\n    val all: Collection<Topic>\n        field: List<Topic> = g()\n    fun f() = all|\n}\n").as_deref(), Some("List<Topic>"));
        assert_eq!(typed("class A {\n    var all: Collection<Topic>\n        set(value) {\n            field = sampleTopics\n        }\n    fun f() = all|\n}\n").as_deref(), Some("Collection<Topic>"));
    }

    #[test]
    fn a_delegate_gives_what_it_holds() {
        assert_eq!(local("val user by repository.user.collectAsStateWithLifecycle()\nuser|").as_deref(), Some("Topic"));
        assert_eq!(local("var topic by remember { mutableStateOf<Topic?>(null) }\ntopic|").as_deref(), Some("Topic?"));
        assert_eq!(local("var open by rememberSaveable { mutableStateOf(false) }\nopen|").as_deref(), Some("Boolean"));
        assert_eq!(local("val ids by lazy { topics.map { it.id } }\nids|").as_deref(), Some("List<String>"));
        assert_eq!(local("repository.getTopics().map<List<Topic>, Any>(::choose).onStart { }|").as_deref(), Some("Flow<Any>"));
        assert_eq!(local("topics.flatMap<Topic, CharSequence> { it.tags }|").as_deref(), Some("List<CharSequence>"));
        assert_eq!(local("val state = repository.user.stateIn(scope)\nstate.value|").as_deref(), Some("Topic"));
    }

    #[test]
    fn a_lambdas_parameter_is_what_its_function_passes() {
        assert_eq!(local("repository.getTopics().map { it.filter { it| } }").as_deref(), Some("Topic"));
        assert_eq!(local("repository.getTopics().map { it| }").as_deref(), Some("List<Topic>"));
        assert_eq!(local("topics.convert { i, topic -> topic| }").as_deref(), Some("Topic"));
        assert_eq!(local("topics.convert { i, topic -> i| }").as_deref(), Some("Int"));
        assert_eq!(local("choose(from = topics, onPick = { it| })").as_deref(), Some("Topic"));
        assert_eq!(local("topics.forEach {\n    choose(topics.map { t -> t.id }, { x -> x }) { it| }\n}").as_deref(), Some("Topic"), "title has no `it`");
        assert_eq!(local("TopicList(topics, onClick = { clicked -> clicked| }) {}").as_deref(), Some("Topic"));
        assert_eq!(local("items(topics, key = { it| }) { topic -> }").as_deref(), Some("Topic"));
        assert_eq!(local("itemsIndexed(items = topics) { i, topic -> topic| }").as_deref(), Some("Topic"));
        assert_eq!(local("topics.forEach { Column { it| } }").as_deref(), Some("Topic"), "a content lambda has no `it`");
        assert_eq!(local("combine(repository.user, repository.getTopics()) { user, all -> all| }").as_deref(), Some("List<Topic>"));
        assert_eq!(local("something { it| }"), None);
        // A flow's own `combine`, without `this.`.
        let own = |body: &str| typed(&format!("private fun Flow<Entity>.f(topics: Flow<Topic>) =\n    {body}\n"));
        assert_eq!(own("combine(topics) { mine, theirs -> mine| }").as_deref(), Some("Entity"));
        assert_eq!(own("combine(topics) { mine, theirs -> theirs| }").as_deref(), Some("Topic"));
        assert_eq!(own("combine(topics, repository.user) { mine, user -> mine| }").as_deref(), Some("Topic"), "the top-level one");
    }

    #[test]
    fn a_called_value_gives_what_its_invoke_returns() {
        let case = "class Load(private val id: Int) {\n    operator fun invoke(sort: Int = 0): List<Cell> = TODO()\n}\nclass Cell\n";
        let of = |code: &str| {
            let text = code.replacen('|', "", 1);
            let (_dir, index) = nav::tests::project(&[("Case.kt", case), ("Use.kt", &text)]);
            full_type(&index, &text, code.find('|').unwrap(), 0)
        };
        assert_eq!(of("class Screen(load: Load) {\n    val cells = load()|\n}\n").as_deref(), Some("List<Cell>"));
        assert_eq!(of("class Screen(private val load: Load) {\n    fun cells() = load(1)|\n}\n").as_deref(), Some("List<Cell>"));
        assert_eq!(of("fun f() {\n    val load = Load(1)\n    load()|\n}\n").as_deref(), Some("List<Cell>"));
        assert_eq!(of("fun f(make: (Int) -> Cell) {\n    make(1)|\n}\n").as_deref(), Some("Cell"));
    }

    #[test]
    fn a_cast_or_check_without_arguments_keeps_them() {
        let decl = "sealed interface Outcome<out R> {\n    data class Done<T>(val data: T) : Outcome<T>\n    data class Pair<K, V>(val key: K, val value: V) : Outcome<V>\n}\nclass Post\nfun load(): Outcome<Post> = TODO()\n";
        let of = |code: &str| {
            let text = code.replacen('|', "", 1);
            let (_dir, index) = nav::tests::project(&[("Outcome.kt", decl), ("Use.kt", &text)]);
            full_type(&index, &text, code.find('|').unwrap(), 0)
        };
        assert_eq!(of("fun f() {\n    (load() as Outcome.Done).data|\n}\n").as_deref(), Some("Post"));
        assert_eq!(of("fun f() {\n    (load() as? Outcome.Done)?.data|\n}\n").as_deref(), Some("Post?"));
        assert_eq!(of("fun f() {\n    val r = load()\n    if (r is Outcome.Done) {\n        r.data|\n    }\n}\n").as_deref(), Some("Post"));
        assert_eq!(of("fun f() {\n    when (val r = load()) {\n        is Outcome.Done -> r.data|\n        else -> 1\n    }\n}\n").as_deref(), Some("Post"));
        // Only what the supertype tells.
        assert_eq!(of("fun f() {\n    (load() as Outcome.Pair).value|\n}\n").as_deref(), Some("Post"));
        assert_eq!(of("fun f() {\n    (load() as Outcome.Pair).key|\n}\n"), None);
    }

    #[test]
    fn a_copy_is_of_the_same_type() {
        let data = "data class Cell<T>(val held: T, val next: Cell<T>?)\n";
        let (dir, index) = nav::tests::project(&[("Cell.kt", data), ("Other.kt", "fun walk() {\n    fun copy(): Int = 1\n}\nfun edit(block: Cell<Int>.(Int) -> Cell<Int>) {}\n")]);
        let of = |code: &str| full_type(&index, &code.replacen('|', "", 1), code.find('|').unwrap(), 0);
        assert_eq!(of("fun f(c: Cell<Int>) {\n    c.copy(next = c)|\n}\n").as_deref(), Some("Cell<Int>"));
        assert_eq!(of("fun f(c: Cell<Int>?) {\n    c?.copy(next = c).held|\n}\n").as_deref(), Some("Int"));
        assert_eq!(of("fun f(c: Cell<Int>) {\n    c.apply { copy(next = c)| }\n}\n").as_deref(), Some("Cell<Int>"));
        let target = |code: &str| {
            let text = code.replacen('|', "", 1);
            nav::definitions(&index, "Use.kt", Lang::Kotlin, &text, code.find('|').unwrap()).into_iter().map(|t| format!("{}:{}", t.path, t.name)).collect::<Vec<_>>()
        };
        assert_eq!(target("fun f(c: Cell<Int>) {\n    c.co|py(held = 1)\n}\n"), ["Cell.kt:Cell"]);
        assert_eq!(target("fun f(c: Cell<Int>) {\n    c.copy(he|ld = 1)\n}\n"), ["Cell.kt:held"]);
        assert_eq!(target("fun f() {\n    edit { it ->\n        co|py(held = it)\n    }\n}\n"), ["Cell.kt:Cell"]);
        // Another function's own isn't meant.
        assert_eq!(target("fun f(c: Unknown) {\n    c.co|py()\n}\n"), Vec::<String>::new());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_inherited_member_has_its_class_arguments() {
        let base = "open class Dao<K, T> {\n    fun load(id: K): T? = null\n    fun all(): List<T> = x\n    val state: StateFlow<T> = x\n    fun on(block: (T) -> Unit) {}\n    fun edit(block: T.() -> Unit) {}\n}\nabstract class Named<V> : Dao<String, V>()\nclass Row(val title: String)\nclass RowDao : Named<Row>()\nfun <T> Dao<String, T>.newest(): T = x\n";
        let (dir, index) = nav::tests::project(&[("Dao.kt", base), ("Main.kt", "class Main : Named<Row>()\n")]);
        let of = |code: &str| full_type(&index, &code.replacen('|', "", 1), code.find('|').unwrap(), 0);
        let local = |expr: &str| of(&format!("fun f(dao: RowDao) {{\n    {expr}\n}}\n"));
        assert_eq!(local("dao.load(\"\")|").as_deref(), Some("Row?"));
        assert_eq!(local("dao.all()|").as_deref(), Some("List<Row>"));
        assert_eq!(local("dao.all().first().title|").as_deref(), Some("String"));
        assert_eq!(local("dao.state|").as_deref(), Some("StateFlow<Row>"));
        assert_eq!(local("dao.on { it| }").as_deref(), Some("Row"));
        assert_eq!(local("dao.edit { title| }").as_deref(), Some("String"));
        assert_eq!(local("dao.newest()|").as_deref(), Some("Row"));
        assert_eq!(of("class Main : Named<Row>() {\n    fun f() {\n        all()|\n    }\n}\n").as_deref(), Some("List<Row>"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_functional_interface_gives_its_lambdas_parameters() {
        let view = "package a;\n\nimport java.util.function.*;\n\npublic class View {\n    public interface OnClickListener {\n        void onClick(View v);\n    }\n    public interface OnKeyListener {\n        boolean onKey(View v, int code, KeyEvent event);\n    }\n    public void setOnClickListener(OnClickListener l) {}\n    public void setOnKeyListener(OnKeyListener l) {}\n    public boolean post(Runnable action) { return true; }\n    public String getName() { return null; }\n}\n";
        let future = "package f;\n\npublic class Future<T> {\n    public <U> Future<U> thenApply(Function<? super T, ? extends U> fn) { return null; }\n    public Future<T> later(long time, Consumer<T> done) { return this; }\n    public T get() { return null; }\n}\n";
        let functions = "package f;\n\npublic interface Function<T, R> {\n    R apply(T t);\n}\n";
        let consumer = "package f;\n\npublic interface Consumer<T> {\n    void accept(T t);\n    default void andThen(Consumer<? super T> after) {}\n}\n";
        let task = "package k\n\nfun interface Task<T> {\n    fun run(value: T): Int\n}\nclass KeyEvent(val char: Char)\nclass Row(val title: String)\nfun <T> schedule(items: List<T>, task: Task<T>) {}\n";
        let (dir, index) = nav::tests::project(&[("a/View.java", view), ("f/Future.java", future), ("f/Function.java", functions), ("f/Consumer.java", consumer), ("k/Task.kt", task), ("java/lang/Runnable.java", "package java.lang;\n\npublic interface Runnable {\n    void run();\n}\n")]);
        let of = |expr: &str| {
            let code = format!("package k\n\nfun f(view: View, future: Future<Row>, rows: List<Row>) {{\n    {expr}\n}}\n");
            full_type(&index, &code.replacen('|', "", 1), code.find('|').unwrap(), 0)
        };
        assert_eq!(of("view.setOnClickListener { it| }").as_deref(), Some("View"));
        assert_eq!(of("view.setOnClickListener { v -> v.name| }").as_deref(), Some("String"));
        assert_eq!(of("view.setOnClickListener({ it| })").as_deref(), Some("View"));
        assert_eq!(of("view.setOnKeyListener { v, code, event ->\n        event.char|\n    }").as_deref(), Some("Char"));
        assert_eq!(of("view.setOnKeyListener { v, code, _ -> code| }").as_deref(), Some("Int"));
        assert_eq!(of("view.setOnClickListener(View.OnClickListener { it| })").as_deref(), Some("View"));
        assert_eq!(of("future.later(2) { it.title| }").as_deref(), Some("String"));
        assert_eq!(of("future.thenApply { it.title }|").as_deref(), Some("Future<String>"));
        assert_eq!(of("val c = Consumer<Row> { row -> row.title| }").as_deref(), Some("String"));
        assert_eq!(of("schedule(rows) { it.title| }").as_deref(), Some("String"));
        // No `it` in what takes nothing: the one around it.
        assert_eq!(of("rows.forEach { view.post { it| } }").as_deref(), Some("Row"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_lambdas_parameter_of_a_map_or_a_range() {
        assert_eq!(local("val counts = topics.associateWith { 1 }\n    counts.forEach { t, n -> t| }").as_deref(), Some("Topic"), "Java's");
        assert_eq!(local("val counts = topics.associateWith { 1 }\n    counts.forEach { t, n -> n| }").as_deref(), Some("Int"));
        assert_eq!(local("val counts = topics.associateWith { 1 }\n    counts.forEach { (t, n) -> n| }").as_deref(), Some("Int"));
        assert_eq!(local("(0 until 3).map { i -> i| }").as_deref(), Some("Int"));
        assert_eq!(local("(9 downTo 0 step 2).forEach { it| }").as_deref(), Some("Int"));
        assert_eq!(local("// Goes over them.\n    topics.forEach { it| }").as_deref(), Some("Topic"));
        assert_eq!(local("topics // All of them.\n        .first()|").as_deref(), Some("Topic"));
    }

    #[test]
    fn a_function_gives_its_return_type() {
        assert_eq!(local("Entity(topics[0]).asTopic()|").as_deref(), Some("Topic"), "its body's");
        assert_eq!(local("topics.convert { i, t -> t.tags }|").as_deref(), Some("Map<Topic, List<String>>"));
        assert_eq!(local("box.content|").as_deref(), Some("Topic"));
        assert_eq!(local("box.load()|").as_deref(), Some("Result<Topic>"));
        assert_eq!(local("cached|").as_deref(), Some("Topic"), "inherited");
        assert_eq!(typed("class Test : Base() {\n    fun f() {\n        repository|\n    }\n}\n").as_deref(), Some("Repository"), "inherited");
        assert_eq!(typed("fun f(box: Box<Topic>) {\n    with(box) {\n        load()|\n    }\n}\n").as_deref(), Some("Result<Topic>"), "of the scope's receiver");
        assert_eq!(local("val first = topics.first()\nfirst.apply { tags| }").as_deref(), Some("List<String>"), "of an inferred one");
    }

    /// Which overload's type counts: the arguments', not the first's.
    #[test]
    fn an_overloads_return_type() {
        let math = "fun big(a: UInt, b: UInt): UInt = a\nfun big(a: Int, b: Int): Int = a\nfun big(a: Float, b: Float): Float = a\nfun <T> Array<T>.unique(): Array<T> = this\nfun <T> Iterable<T>.unique(): Set<T> = TODO()\nfun Iterable<Int>.total(): Int = 0\nfun Iterable<Long>.total(): Long = 0\n";
        let (dir, index) = nav::tests::project(&[("Math.kt", math)]);
        let ty = |body: &str| {
            let text = format!("fun f(x: Float, longs: List<Long>) {{\n    {body}\n}}\n");
            full_type(&index, &text, text.find(body).unwrap() + body.len(), 0)
        };
        assert_eq!(ty("big(1f, x)").as_deref(), Some("Float"));
        assert_eq!(ty("big(1, 2)").as_deref(), Some("Int"));
        assert_eq!(ty("big(unknown(), other())"), None, "nothing tells");
        assert_eq!(ty("longs.unique()").as_deref(), Some("Set<Long>"));
        assert_eq!(ty("longs.total()").as_deref(), Some("Long"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_declaration_in_scope_counts() {
        let text = "fun a(item: Topic) = item.id\nfun b(item: Entity) {\n    item@\n    if (x) {\n        val item = 1\n    }\n}\nclass C(val item: String) {\n    fun c() = item#\n}\n";
        assert_eq!(typed(&text.replace('@', "|").replace('#', "")).as_deref(), Some("Entity"));
        assert_eq!(typed(&text.replace('#', "|").replace('@', "")).as_deref(), Some("String"));
        assert_eq!(typed("fun f(topics: List<Topic>) {\n    val topics = topics|.map { it.id }\n}\n").as_deref(), Some("List<Topic>"), "not its own initializer");
        assert_eq!(typed("fun f(size: Scope.(size: Topic) -> Int, size: Int) {\n    size|\n}\n").as_deref(), Some("Int"), "a function type's names declare nothing");
        assert_eq!(typed("fun f() {\n    for (i in 0 until 3) {\n        i|\n    }\n}\n").as_deref(), Some("Int"));
        assert_eq!(typed("fun f() {\n    try { } catch (e: IOException) {\n        e|\n    }\n}\n").as_deref(), Some("IOException"));
    }

    #[test]
    fn quick_doc_types_a_delegated_val() {
        let (dir, index) = nav::tests::project(&[("data/Model.kt", MODEL)]);
        for tail in ["\n    println(user)\n}\n", "\n}\n"] {
            let text = format!("fun f(repository: Repository) {{\n    val user by repository.user.collectAsState(){tail}");
            let receiver = |at: usize, name: &str| crate::index::type_info::receiver_type(&index, Lang::Kotlin, &text, at, name);
            let shown = crate::index::type_info::kotlin_local_definition(&text, text.find("user").unwrap(), &|_| Vec::new(), &receiver, &|_| None);
            assert_eq!(shown.as_deref(), Some("local val user: Topic"));
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn writes_types_with_their_imports() {
        let ui = "package ui\nimport data.Entity\nsealed interface State {\n    class Shown : State\n}\n";
        let (dir, index) = nav::tests::project(&[("data/Model.kt", MODEL), ("ui/State.kt", ui)]);
        let typed = |text: &str, what: &str| {
            let at = text.find(what).unwrap();
            type_of(&index, text, at..at + what.len()).map(|t| (t.ty, t.imports))
        };
        let text = "package app\nimport data.sampleTopics\nfun f(box: Box<Topic>, e: Entity) {\n    val a = sampleTopics.first()\n    val b = Box(1)\n    val c = e.asTopic().tags.size\n}\n";
        assert_eq!(typed(text, "sampleTopics.first()"), Some(("Topic".into(), vec!["data.Topic".into()])));
        assert_eq!(typed(text, "Box(1)"), None, "its type argument isn't known");
        assert_eq!(typed(text, "e.asTopic().tags.size"), Some(("Int".into(), vec![])));
        assert_eq!(imports(&index, ImportStyle::Kotlin, "package ui\nimport data.*\n", "Map<Topic, State.Shown>"), Vec::<String>::new());
        assert_eq!(imports(&index, ImportStyle::Kotlin, "package app\n", "Map<Topic, State.Shown>"), ["data.Topic", "ui.State"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn constructor_parameters_hide_members_where_the_class_is_made() {
        let text = "class Reader @Some constructor(\n    from: Source,\n    val kept: Source\n) : Base(from/*0*/) {\n    val header = \"set-cookie\"\n    val from: Buffer = from/*1*/.buffer()\n    val late by lazy { from/*2*/ }\n    val got get() = from/*3*/\n    \
                    init { from/*4*/ }\n    fun read() = from/*5*/\n    fun keep() = kept/*6*/\n    constructor(sink: Sink) : this(sink/*7*/, 1)\n}\n";
        let index = ProjectIndex::default();
        let types: Vec<_> = (0..8).map(|n| type_ending(&index, text, text.find(&format!("/*{n}*/")).unwrap()).unwrap()).collect();
        assert_eq!(types, ["Source", "Source", "Source", "Buffer", "Source", "Buffer", "Source", "Sink"]);
    }

    #[test]
    fn a_recursive_initializer_ends() {
        assert_eq!(typed("val a = b.x\nval b = a.y\nfun f() = a|\n"), None);
        assert_eq!(typed("fun f() = g()\nfun g() = f()|\n"), None);
    }

    #[test]
    fn a_checked_value_is_smart_cast() {
        let own = |body: &str| typed(&format!("class Shown(val found: Topic?) {{\n    fun f(topic: Topic?, topics: List<Topic>, state: Any) {{\n{body}\n    }}\n}}\n"));
        assert_eq!(own("topic|").as_deref(), Some("Topic?"));
        assert_eq!(own("if (topic != null) topic|").as_deref(), Some("Topic"));
        assert_eq!(own("topic ?: return\ntopic|").as_deref(), Some("Topic"));
        assert_eq!(own("if (found == null) return\nfound|").as_deref(), Some("Topic"));
        assert_eq!(own("val first = topics.firstOrNull() ?: return\nfirst|").as_deref(), Some("Topic"));
        assert_eq!(own("val first = topics.firstOrNull()\nfirst|").as_deref(), Some("Topic?"));
        assert_eq!(own("val first = topics.firstOrNull()\nif (first != null) first|").as_deref(), Some("Topic"));
        assert_eq!(own("state as Topic\nstate|").as_deref(), Some("Topic"));
        assert_eq!(own("val made = state as? Topic ?: return\nstate|").as_deref(), Some("Topic"));
        assert_eq!(own("if (topic is Any) topic|").as_deref(), Some("Topic"));
    }

    #[test]
    fn a_member_is_smart_cast_in_its_module_only() {
        let model = "package demo.model\n\nclass Holder(val topic: Topic?, var last: Topic?)\n\nclass Topic(val id: String?)\n";
        let ui = "package demo.ui\n\nfun shown() {}\n";
        let (dir, index) = nav::tests::project(&[("app/src/main/java/demo/model/Holder.kt", model), ("app/src/main/java/demo/ui/Shown.kt", ui), ("feed/src/main/java/demo/feed/Feed.kt", "package demo.feed\n")]);
        let ask = |package: &str, body: &str| {
            let text = format!("package {package}\n\nimport demo.model.Holder\n\nfun f(holder: Holder) {{\n{body}\n}}\n");
            let at = text.find('|').unwrap();
            full_type(&index, &text.replacen('|', "", 1), at, 0)
        };
        assert_eq!(ask("demo.ui", "holder.topic|").as_deref(), Some("Topic?"));
        assert_eq!(ask("demo.model", "if (holder.topic != null) holder.topic|").as_deref(), Some("Topic"));
        assert_eq!(ask("demo.ui", "if (holder.topic != null) holder.topic|").as_deref(), Some("Topic"));
        assert_eq!(ask("demo.feed", "if (holder.topic != null) holder.topic|").as_deref(), Some("Topic?"), "another module's");
        assert_eq!(ask("demo.ui", "if (holder.last != null) holder.last|").as_deref(), Some("Topic?"), "a var");
        assert_eq!(ask("demo.ui", "if (holder.topic?.id != null) holder.topic|").as_deref(), Some("Topic"));
        assert_eq!(ask("demo.ui", "if (holder.topic?.id != null) holder.topic.id|").as_deref(), Some("String"));
        let text = "package demo.ui\n\nfun f(holder: Holder) {\n    val topic = holder.topic ?: return\n    holder.topic\n}\n";
        let at = text.rfind("holder.topic").unwrap();
        assert_eq!(smart_cast_at(&index, text, at..at + 12), Some(("Topic".to_owned(), "Topic?".to_owned())));
        assert_eq!(smart_cast_at(&index, text, at..at + 6), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn branches_have_their_common_type() {
        let model = "sealed interface State {\n    data object Loading : State\n    data class Shown(val topics: List<Topic>) : State\n}\nabstract class Base\nclass Left : Base()\nclass Right : Base()\nsealed interface Another {\n    class Shown : Another\n}\nclass Topic(val id: String, val name: String?)\nfun pick(x: Boolean) =\n    if (x) Left()\n    else Right()\n";
        let (dir, index) = nav::tests::project(&[("Model.kt", model)]);
        let ask = |body: &str| {
            let text = format!("fun f(topic: Topic?, topics: List<Topic>, x: Boolean, n: Int) {{\n{body}\n}}\n");
            let at = text.rfind('|').unwrap();
            full_type(&index, &format!("{}{}", &text[..at], &text[at + 1..]), at, 0)
        };
        assert_eq!(ask("val a = if (x) \"one\" else \"two\"\na|").as_deref(), Some("String"));
        assert_eq!(ask("val a = if (x) 1 else null\na|").as_deref(), Some("Int?"));
        assert_eq!(ask("val a = if (topic != null) topic else return\na|").as_deref(), Some("Topic"));
        assert_eq!(ask("val a = if (x) topic?.name else \"\"\na|").as_deref(), Some("String?"));
        assert_eq!(ask("val a = when {\n    x -> State.Loading\n    else -> State.Shown(topics)\n}\na|").as_deref(), Some("State"));
        assert_eq!(ask("val a = when (n) {\n    1 -> Left()\n    2 -> error(\"no\")\n    else -> Right()\n}\na|").as_deref(), Some("Base"));
        assert_eq!(ask("val a = if (x) topics else emptyList()\na|").as_deref(), Some("List<Topic>"));
        assert_eq!(ask("val a = if (x) topics else topics.toMutableList()\na|").as_deref(), Some("List<Topic>"));
        assert_eq!(ask("val a = try {\n    topics.first()\n} catch (e: Exception) {\n    null\n}\na|").as_deref(), Some("Topic?"));
        assert_eq!(ask("val a = State.Loading\na|").as_deref(), Some("State.Loading"));
        assert_eq!(ask("val a = if (x) 1 else \"\"\na|"), None);
        assert_eq!(ask("val a =\n    if (x) 1\n    else 2\na|").as_deref(), Some("Int"));
        assert_eq!(ask("val a = when (n) {\n    1 -> topic\n    else -> null\n} ?: return\na|").as_deref(), Some("Topic"));
        assert_eq!(ask("(if (x) topics else null)|").as_deref(), Some("List<Topic>?"));
        assert_eq!(ask("pick(x)|").as_deref(), Some("Base"));
        assert_eq!(ask("val a = topics.map { if (x) it.id else \"\" }\na|").as_deref(), Some("List<String>"));
        assert_eq!(ask("val a = topics.map { t ->\n    log()\n    when (n) {\n        1 -> t\n        else -> t\n    }\n}\na|").as_deref(), Some("List<Topic>"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn nested_classes_are_told_by_the_one_they_are_in() {
        let dialog = "package w\n\nclass Dialog {\n    class Builder : Base() {\n        fun title(s: String): Builder = this\n        fun entries(): List<Entry> = TODO()\n    }\n    open class Base {\n        fun reset(): Builder = TODO()\n    }\n    class Entry\n    fun interface Listener { fun on(e: Entry) }\n    fun listen(l: Listener) {}\n}\n";
        let request = "package w\n\nclass Request {\n    class Builder : Dialog.Builder()\n    class Entry\n    class Box<T>(val value: T)\n    fun newBuilder(): Builder = TODO()\n    val last: Entry? = null\n}\nclass Entry\nclass First {\n    data class Shown(val of: Entry)\n    data class Entry(val n: Int)\n}\nclass Second {\n    data class Shown(val of: String)\n}\nfun Request.Entry.shown(): Request.Entry = this\nfun Dialog.Entry.shown() = 1\nfun make() = Dialog.Builder().entries()\n";
        let (dir, index) = nav::tests::project(&[("w/Dialog.kt", dialog), ("w/Request.kt", request)]);
        let ask = |imports: &str, body: &str| {
            let text = format!("package a\n\n{imports}\n\nfun f(r: Request, d: Dialog) {{\n{body}\n}}\n");
            let at = text.rfind('|').unwrap();
            full_type(&index, &format!("{}{}", &text[..at], &text[at + 1..]), at, 0).unwrap_or_default()
        };
        let all = "import w.*";
        assert_eq!(ask(all, "Dialog.Builder()|"), "Dialog.Builder");
        assert_eq!(ask(all, "w.Dialog.Builder().title(\"\")|"), "Dialog.Builder");
        assert_eq!(ask(all, "Dialog.Builder().title(\"\").reset()|"), "Dialog.Builder");
        assert_eq!(ask(all, "Dialog.Builder().entries()|"), "List<Dialog.Entry>");
        assert_eq!(ask(all, "r.newBuilder()|"), "Request.Builder");
        assert_eq!(ask(all, "r.newBuilder().title(\"\")|"), "Dialog.Builder");
        assert_eq!(ask(all, "r.last|"), "Request.Entry?");
        assert_eq!(ask(all, "r.last!!.shown()|"), "Request.Entry");
        assert_eq!(ask(all, "Dialog.Builder().entries().first().shown()|"), "Int");
        assert_eq!(ask(all, "d.listen { it|"), "Dialog.Entry");
        assert_eq!(ask(all, "Request.Box<Request.Entry>(x)|"), "Request.Box<Request.Entry>");
        assert_eq!(ask(all, "Entry()|"), "Entry");
        assert_eq!(ask("import w.*\nimport w.Request.Entry", "Entry()|"), "Request.Entry");
        assert_eq!(ask("import w.*\nimport w.Request.Entry", "listOf<Entry>()|"), "List<Request.Entry>");
        assert_eq!(ask(all, "val (of) = Second.Shown(\"\")\nof|"), "String");
        assert_eq!(ask(all, "val (of) = First.Shown(e)\nof|"), "First.Entry");
        assert_eq!(ask("import w.*\nimport w.Dialog.*", "val e = r as Builder\ne|"), "Dialog.Builder");
        assert_eq!(nav::with_supers(&index, "Request.Builder".to_owned()), ["Request.Builder", "Dialog.Builder", "Dialog.Base"]);
        // Written with no more than the place needs.
        let written = |text: &str| {
            let at = text.find("make()").unwrap();
            let ty = type_of(&index, text, at..at + 6).unwrap();
            (ty.ty, ty.imports)
        };
        assert_eq!(written("package a\n\nimport w.make\n\nval a = make()\n"), ("List<Dialog.Entry>".to_owned(), vec!["w.Dialog".to_owned()]));
        assert_eq!(written("package a\n\nimport w.make\nimport w.Dialog.Entry\n\nval a = make()\n"), ("List<Entry>".to_owned(), vec![]));
        std::fs::remove_dir_all(&dir).ok();
    }
}
