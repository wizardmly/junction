//! Code completion: what a candidate is, how a typed prefix matches it and
//! how candidates rank, after IntelliJ's `CamelHumpMatcher` and its
//! completion sorting (prefix matches first, then nearer scopes).

use std::ops::Range;

/// What a candidate names; the popup shows its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CandidateKind {
    Keyword,
    Local,
    Parameter,
    Class,
    Interface,
    Enum,
    EnumMember,
    TypeAlias,
    Function,
    Method,
    Constructor,
    Field,
    Property,
    Constant,
    Module,
    Macro,
    /// Names for the parameters of the lambda that starts there: picked,
    /// it's `topic -> `. Its type is theirs.
    LambdaParameters,
}

impl CandidateKind {
    pub fn is_type(self) -> bool {
        matches!(self, CandidateKind::Class | CandidateKind::Interface | CandidateKind::Enum | CandidateKind::TypeAlias)
    }

    pub fn is_callable(self) -> bool {
        matches!(self, CandidateKind::Function | CandidateKind::Method | CandidateKind::Constructor | CandidateKind::Macro)
    }
}

/// Where a candidate comes from, nearest first: IntelliJ lists locals,
/// then members of the class being edited, then the rest of the project,
/// then libraries; keywords sort among them by match only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    Local,
    Member,
    /// A member of a type above the one that is `this`.
    BaseMember,
    /// A Kotlin extension on the type that is `this`, then on one above it.
    ThisExtension,
    BaseThisExtension,
    File,
    Project,
    Library,
    /// A Kotlin extension on the value's own type, then one on a type above
    /// it (`CallableWeigher`).
    Extension,
    BaseExtension,
    /// What every value has (Kotlin's `Any` members and the standard
    /// library's extensions on any type): after the type's own members.
    AnyValue,
    /// An extension the file has yet to import (`NotImportedWeigher`).
    UnimportedExtension,
    Keyword,
}

/// What picking an override writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overriding {
    /// Where what it replaces starts: `override fun ` as far as typed.
    pub from: usize,
    /// The declaration, indented for where it goes.
    pub code: String,
    /// The classes its signature names, qualified.
    pub imports: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub kind: CandidateKind,
    pub scope: Scope,
    /// The declaring type or namespace, shown greyed after the name.
    pub owner: Option<String>,
    /// The package or module, shown at the right (IntelliJ's "type text").
    pub location: Option<String>,
    /// The qualified name to import when the candidate is picked, when the
    /// file does not see it yet.
    pub import: Option<String>,
    /// For a type nested in another, the top-level one it is in, qualified;
    /// `location` is the one right around it.
    pub outer: Option<String>,
    /// How a type or function from another file is seen by its name alone:
    /// 0 for a function that is, up to [`Self::SEEN`] for a type that is
    /// more or less directly, beyond when it isn't.
    pub distance: u8,
    /// How often a library's class is meant ([`popularity`]).
    pub popularity: i8,
    /// What its icon tells apart beyond the kind.
    pub flavor: Flavor,
    /// A member's parameters, greyed after its name (IntelliJ's "tail
    /// text"): `(topicId: String, isChecked: Boolean)`.
    pub tail: Option<String>,
    /// A member's type or return type, at the right; empty when its
    /// declaration was read but leaves the type to inference.
    pub type_text: Option<String>,
    /// Where the code model found its declaration (file, line), for
    /// [CodeModel::describe].
    pub source: Option<(String, u32)>,
    /// The call with a lambda alone: picked, it's `let { | }`.
    pub lambda: bool,
    /// The tail for a call with a lambda alone (` { block: (T) -> R } for
    /// T in kotlin`), when the function can be called so: it is listed
    /// for that besides (`createLookupWithTrailingLambda`).
    pub trailing: Option<String>,
    /// What that lambda's parameters are named, where they are.
    pub lambda_names: Vec<Option<String>>,
    /// For an extension, the type it takes the value as (`Iterable<Topic>`):
    /// its signature is shown for that.
    pub receiver: Option<String>,
    /// `@Deprecated`: struck through, after the rest.
    pub deprecated: bool,
    /// Other names it is found by: a property's getter and setter.
    pub aliases: Vec<String>,
    /// A member of a supertype that picking it writes as an override.
    pub overriding: Option<Box<Overriding>>,
}

/// What a Kotlin declaration's icon tells apart beyond its kind, as
/// IntelliJ's `KotlinIconProvider` draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flavor {
    /// A `val` (`Some(true)`) or `var` (`Some(false)`).
    pub read_only: Option<bool>,
    pub suspend: bool,
    pub is_abstract: bool,
    pub extension: bool,
}

impl Candidate {
    /// The [`Self::distance`] of what is seen by its name alone, at most.
    pub const SEEN: u8 = 5;

    pub fn new(name: impl Into<String>, kind: CandidateKind, scope: Scope) -> Self {
        Self { name: name.into(), kind, scope, owner: None, location: None, import: None, outer: None, distance: 0, popularity: 0, flavor: Flavor::default(), tail: None, type_text: None, source: None, lambda: false, trailing: None, lambda_names: Vec::new(), receiver: None, deprecated: false, aliases: Vec::new(), overriding: None }
    }
}

/// How much sooner a JDK class is meant than any library's
/// (`KnownElementWeigher`): `java.util.Date` than `java.sql.Date`; in
/// Kotlin, some of Kotlin's own go before these (`PreferKotlinxLibrariesWeigher`).
pub fn popularity(qualified: &str, kotlin: bool) -> i8 {
    const POPULAR: &[&str] = &[
        "java.lang.String", "java.lang.Class", "java.lang.System", "java.lang.Runnable", "java.lang.Exception", "java.lang.Throwable", "java.lang.RuntimeException", "java.util.ArrayList", "java.util.HashMap", "java.util.HashSet",
    ];
    let package = qualified.rsplit_once('.').map_or("", |(package, _)| package);
    match qualified {
        "kotlinx.coroutines.flow.Flow" if kotlin => 9,
        _ if kotlin && package == "kotlinx.datetime" => 9,
        "java.lang.Object" => 5,
        // IntelliJ learns this one from what is picked.
        "java.util.Map.Entry" | "kotlin.collections.Map.Entry" => 3,
        _ if POPULAR.contains(&qualified) => 8,
        _ if package == "java.util" => 7,
        _ if package == "java.lang" => 6,
        _ if qualified.starts_with("java.lang") => 5,
        _ if qualified.starts_with("java.util") => 4,
        _ if package == "javax.swing" => 3,
        _ if qualified.starts_with("java.") => 2,
        _ if qualified.starts_with("javax.") => 1,
        _ => 0,
    }
}

/// The members every Kotlin value has, whatever its type: `Any`'s, among
/// those of the types above it, and the standard library's extensions on any `T` (`let`, `apply`, `also`…), as
/// IntelliJ lists them after the type's own members. The tail and type as
/// IntelliJ's lookup shows them (`let(block: (Topic) -> R) for T in
/// kotlin`, `R`), for a value of the type `ty` when it is known.
pub fn kotlin_any_members(ty: Option<&str>) -> Vec<Candidate> {
    // (name, kind, its parameter or parameters, type, a lambda, where)
    const MEMBERS: &[(&str, CandidateKind, &str, &str, bool, &str)] = &[
        ("equals", CandidateKind::Method, "other: Any?", "Boolean", false, ""),
        ("hashCode", CandidateKind::Method, "", "Int", false, ""),
        ("toString", CandidateKind::Method, "", "String", false, ""),
        ("also", CandidateKind::Function, "block: (T) -> Unit", "T", true, " for T in kotlin"),
        ("apply", CandidateKind::Function, "block: T.() -> Unit", "T", true, " for T in kotlin"),
        ("let", CandidateKind::Function, "block: (T) -> R", "R", true, " for T in kotlin"),
        ("run", CandidateKind::Function, "block: T.() -> R", "R", true, " for T in kotlin"),
        ("runCatching", CandidateKind::Function, "block: T.() -> R", "Result<R>", true, " for T in kotlin"),
        ("takeIf", CandidateKind::Function, "predicate: (T) -> Boolean", "T?", true, " for T in kotlin"),
        ("takeUnless", CandidateKind::Function, "predicate: (T) -> Boolean", "T?", true, " for T in kotlin"),
        ("to", CandidateKind::Function, "that: B", "Pair<T, B>", false, " for A in kotlin"),
        ("javaClass", CandidateKind::Property, "", "Class<T>", false, " for T in kotlin.jvm"),
    ];
    let of = |text: &str| match ty {
        Some(ty) => text.split_inclusive(|c: char| !c.is_alphanumeric()).map(|word| word.strip_prefix('T').filter(|rest| rest.chars().count() < 2).map_or(word.to_owned(), |rest| format!("{ty}{rest}"))).collect(),
        None => text.replace("Pair<T,", "Pair<A,"),
    };
    MEMBERS
        .iter()
        .map(|&(name, kind, params, ty, lambda, place)| {
            let extension = !place.is_empty();
            let params = of(params);
            let mut c = Candidate::new(name, kind, if extension { Scope::AnyValue } else { Scope::Library });
            c.tail = Some(if kind == CandidateKind::Property { place.to_owned() } else { format!("({params}){place}") });
            c.trailing = lambda.then(|| format!(" {{ {params} }}{place}"));
            c.type_text = Some(of(ty));
            c.flavor.extension = extension;
            c.flavor.read_only = (kind == CandidateKind::Property).then_some(true);
            c
        })
        .collect()
}

/// What a Kotlin enum `E` has beyond its declaration (`kotlin.Enum`'s
/// members and the compiler's): through a value `name`, `ordinal`,
/// `compareTo`, in `scope` (after the enum's own members); through its
/// name `entries`, `valueOf`, `values`, in `scope` too.
pub fn kotlin_enum_members(name: &str, type_access: bool, scope: Scope) -> Vec<Candidate> {
    let members: Vec<(&str, CandidateKind, String, String)> = if type_access {
        vec![
            ("entries", CandidateKind::Property, String::new(), format!("EnumEntries<{name}>")),
            ("valueOf", CandidateKind::Method, "(value: String)".to_owned(), name.to_owned()),
            ("values", CandidateKind::Method, "()".to_owned(), format!("Array<{name}>")),
        ]
    } else {
        vec![
            ("name", CandidateKind::Property, String::new(), "String".to_owned()),
            ("ordinal", CandidateKind::Property, String::new(), "Int".to_owned()),
            ("compareTo", CandidateKind::Method, format!("(other: {name})"), "Int".to_owned()),
        ]
    };
    members
        .into_iter()
        .map(|(member, kind, tail, ty)| {
            let mut c = Candidate::new(member, kind, scope);
            c.owner = Some(name.to_owned());
            c.tail = (!tail.is_empty()).then_some(tail);
            c.type_text = Some(ty);
            c.flavor.read_only = (kind == CandidateKind::Property).then_some(true);
            c
        })
        .collect()
}

/// What the text around the caret asks for. Built by the code model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeContext {
    /// The identifier part already typed before the caret, as a range of
    /// the text; the picked candidate replaces it.
    pub prefix: Range<usize>,
    /// `x.|`: the candidates are members. `receivers` are the receiver's
    /// type and its supertypes, nearest first, when known.
    pub member_access: bool,
    pub receivers: Vec<String>,
    /// For a Kotlin value, those with their type arguments where they are
    /// known (`List<Topic>`, `Collection<Topic>`…); a class's name is one
    /// when it is an object or has a companion object. Empty for others.
    pub value_types: Vec<String>,
    /// `Type.|`: the receiver is a type's name, not a value, so its
    /// class-level members are the ones offered (Kotlin's companion,
    /// Java's static).
    pub type_access: bool,
    /// `x::|`, Kotlin's and Java's: a member is named, not called.
    pub reference: Option<Reference>,
    /// The classes around the caret and those above them: whose `protected`
    /// members a value has there. None when it has all.
    pub inherited: Option<Vec<String>>,
    /// The classes of the file around the caret, each with those it is in
    /// (`Outer.Inner`): whose `private` members a value has there. None when
    /// it has all of the file's.
    pub classes: Option<Vec<String>>,
    /// For a doc comment: Java's members as they are declared, not as
    /// Kotlin's properties.
    pub as_declared: bool,
    /// A type's name goes there, in Kotlin.
    pub in_type: bool,
    /// A declaration starts there, where no value is used: in Kotlin only
    /// keywords are listed, in Java types too.
    pub declaration: bool,
    /// In a comment or a string: no popup.
    pub in_comment_or_string: bool,
    /// The file's package (JVM) or module, for auto-import.
    pub package: Option<String>,
    /// Qualified names the file imports (`a.b.C`, or `a.b.*`).
    pub imports: Vec<String>,
    /// Packages every file sees without an import (`java.lang`, `kotlin`…).
    pub implicit_packages: Vec<String>,
}

/// What a callable reference goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reference {
    /// `value::|`
    Value,
    /// `Type::|`: its instance members and the class-level ones.
    Type,
    /// Java's `Type[]::|`: its constructor.
    Array,
    /// `::|`
    Nothing,
}

/// What can be written at a place in a KDoc or Javadoc comment.
#[derive(Clone, Debug)]
pub enum DocPlace {
    /// `@pa|`, `{@li|`.
    Tags { replace: Range<usize>, tags: Vec<DocTag> },
    /// `@param na|`: those not described yet.
    Parameters { replace: Range<usize>, names: Vec<Candidate> },
    /// `[A.b|]`, `{@link A#b|}`, `@see A|`.
    Reference {
        /// The last name.
        replace: Range<usize>,
        /// Where the whole of it starts.
        start: usize,
        /// Code that means the same, by class where the members of several
        /// are seen.
        codes: Vec<DocCode>,
        /// `A` of `A#b`.
        qualifier: Option<String>,
        /// Only types can stand there.
        types: bool,
        /// Exceptions first: `@throws`.
        exceptions: bool,
        /// Those of what the comment is about, which a link sees.
        parameters: Vec<Candidate>,
        /// Plain text so far: picked, it goes in a `{@link}`.
        link: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocTag {
    pub name: String,
    /// What it is about follows.
    pub space: bool,
}

/// A file with code in it, and the caret in that.
#[derive(Clone, Debug)]
pub struct DocCode {
    pub text: String,
    pub caret: usize,
}

/// See [CodeModel::implicit_members].
#[derive(Default)]
pub struct ImplicitMembers {
    pub members: Vec<Candidate>,
    /// Every `this` around is known: no other type's extension applies.
    pub known: bool,
}

/// See [CodeModel::lambda_names].
pub struct LambdaNames {
    pub names: Vec<Candidate>,
    /// Nothing else can stand there: `{ index, | }`, `{ to| -> }`.
    pub only: bool,
}

/// The code model the completion use case reads: the editor's file, the
/// project and its libraries. Implemented by the index adapter.
pub trait CodeModel {
    /// The context at `offset` of the file being edited.
    fn context(&self, text: &str, offset: usize) -> CodeContext;
    /// Locals and parameters visible at `offset`.
    fn locals(&self, text: &str, offset: usize) -> Vec<Candidate>;
    /// Declarations of the file being edited (its own members first).
    fn file_symbols(&self, text: &str, offset: usize) -> Vec<Candidate>;
    /// The file's classes that take the name of the one they are in there.
    fn nested_types(&self, _text: &str, _offset: usize) -> Vec<Candidate> {
        Vec::new()
    }
    /// The members of the context's receivers, nearest type first: through
    /// the type's name when `type_access` (`Repo.`), else through a value
    /// (`repo.`).
    fn members(&self, ctx: &CodeContext) -> Vec<Candidate>;
    /// The `wanted` project and library declarations whose names match
    /// `prefix`, some `limit` of them.
    fn declarations(&self, prefix: &str, limit: usize, wanted: &dyn Fn(&Candidate) -> bool) -> Vec<Candidate>;
    /// The declarations matching `prefix` that the file imports by name or
    /// has in its package, however many others there are.
    fn seen_declarations(&self, _prefix: &str, _ctx: &CodeContext) -> Vec<Candidate> {
        Vec::new()
    }
    /// The Kotlin extensions that apply to the context's value and whose
    /// names match what is typed; each one's `import` is what the file must
    /// import unless it sees that already.
    fn extensions(&self, _text: &str, _ctx: &CodeContext) -> Vec<Candidate> {
        Vec::new()
    }
    /// What the implied `this` of the place has beyond what the file
    /// declares: inherited members, those of a lambda's receiver, and the
    /// extensions of these.
    fn implicit_members(&self, _text: &str, _ctx: &CodeContext) -> ImplicitMembers {
        ImplicitMembers::default()
    }
    /// Where a lambda's parameters can be named, what to call them, the
    /// best first.
    fn lambda_names(&self, _text: &str, _ctx: &CodeContext) -> Option<LambdaNames> {
        None
    }
    /// What can be written at `offset`, if that is in a doc comment;
    /// `explicit` when asked for.
    fn doc_place(&self, _text: &str, _offset: usize, _explicit: bool) -> Option<DocPlace> {
        None
    }
    /// The qualified name of the type `c`, if known.
    fn qualified_type(&self, _c: &Candidate) -> Option<String> {
        None
    }
    /// The only type called `name`, qualified, unless `ctx` sees one.
    fn unseen_type(&self, _name: &str, _ctx: &CodeContext) -> Option<String> {
        None
    }
    /// Whether the type can be thrown.
    fn is_exception(&self, _name: &str) -> bool {
        false
    }
    /// The members of its supertypes that the class around `word` can
    /// override there, and in Java its fields' accessors.
    fn overridables(&self, _text: &str, _word: Range<usize>) -> Vec<Candidate> {
        Vec::new()
    }
    /// The language's keywords that match the word typed at `word` and can
    /// be written there.
    fn keywords(&self, text: &str, word: Range<usize>) -> Vec<&'static str>;
    /// Fills the tail and type text of the candidates the list shows, the
    /// ones not described yet (reading their declarations costs), and drops
    /// what turns out not to be reachable (another file's private one).
    fn describe(&self, _candidates: &mut Vec<Candidate>) {}
    /// Fills the types of the listed locals whose declarations leave them
    /// to inference; `word` is the word being completed.
    fn infer_locals(&self, _text: &str, _word: Range<usize>, _candidates: &mut [Candidate]) {}
}

/// Settings › Editor › General › Code Completion › Match case (IntelliJ's
/// `COMPLETION_CASE_SENSITIVE`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchCase {
    Off,
    /// Android Studio's default.
    #[default]
    FirstLetter,
    AllLetters,
}

/// The setting every completion list goes by; set when settings load.
static MATCH_CASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

pub fn set_match_case(match_case: MatchCase) {
    MATCH_CASE.store(match_case as u8, std::sync::atomic::Ordering::Relaxed);
}

fn match_case() -> MatchCase {
    match MATCH_CASE.load(std::sync::atomic::Ordering::Relaxed) {
        0 => MatchCase::Off,
        2 => MatchCase::AllLetters,
        _ => MatchCase::FirstLetter,
    }
}

/// How well `name` matches the typed `prefix`, IntelliJ-style, or `None`.
/// The first letter must match; every next typed letter continues the
/// current word or starts a later one ("gTV" → "getTextView"). Exact case
/// and plain prefixes score higher.
pub fn match_score(prefix: &str, name: &str) -> Option<i32> {
    score_in(match_case(), prefix, name)
}

fn score_in(mode: MatchCase, prefix: &str, name: &str) -> Option<i32> {
    if prefix.is_empty() {
        return Some(0);
    }
    let p: Vec<char> = prefix.chars().collect();
    let n: Vec<char> = name.chars().collect();
    let same = |a: char, b: char| if mode == MatchCase::AllLetters { a == b } else { a.eq_ignore_ascii_case(&b) };
    let first = *n.first()?;
    if !same(first, p[0]) {
        return None;
    }
    // "First letter only": `s` does not complete `String`, nor `S` `size`.
    if mode == MatchCase::FirstLetter && (p[0].is_uppercase() || p[0].is_lowercase()) && p[0].is_uppercase() != first.is_uppercase() {
        return None;
    }
    if name.starts_with(prefix) {
        return Some(1000 - (n.len() as i32 - p.len() as i32).min(100) + if name.len() == prefix.len() { 200 } else { 0 });
    }
    if mode != MatchCase::AllLetters && name.to_lowercase().starts_with(&prefix.to_lowercase()) {
        return Some(800 - (n.len() as i32 - p.len() as i32).min(100));
    }
    // Camel humps: each typed letter continues the word or starts a new one.
    let starts: Vec<bool> = (0..n.len())
        .map(|i| i == 0 || n[i].is_uppercase() && !n[i - 1].is_uppercase() || n[i - 1] == '_' || n[i].is_ascii_digit() && !n[i - 1].is_ascii_digit())
        .collect();
    let (mut ni, mut humps) = (0usize, 0);
    for (pi, &c) in p.iter().enumerate() {
        let continues = ni < n.len() && same(n[ni], c) && (pi == 0 || !c.is_uppercase() || starts[ni]);
        if continues {
            ni += 1;
            continue;
        }
        let next = (ni..n.len()).find(|&i| starts[i] && same(n[i], c))?;
        humps += 1;
        ni = next + 1;
    }
    Some(500 - humps * 10 - (n.len() as i32 - p.len() as i32).min(100))
}

/// The candidates matching `prefix`, best first, without duplicates (the
/// same name and kind from a farther scope).
pub fn rank(prefix: &str, candidates: Vec<Candidate>, limit: usize) -> Vec<Candidate> {
    let mut scored: Vec<(i32, Candidate)> = candidates
        .into_iter()
        .filter_map(|c| {
            let score = std::iter::once(&c.name).chain(&c.aliases).filter_map(|name| match_score(prefix, name)).max()?;
            // A keyword shows only once typed out far enough to mean it.
            (c.scope != Scope::Keyword || prefix.len() >= 1).then_some((score, c))
        })
        .collect();
    // Within the same match quality, what needs no import goes first
    // (`NotImportedWeigher`, `ExplicitlyImportedWeigher`), then the nearer
    // scope, the JDK's common classes (IntelliJ's "proximity"); then shorter
    // names (while typing), then alphabetical.
    let band = |s: i32| s / 100;
    scored.sort_by(|a, b| {
        band(b.0)
            .cmp(&band(a.0))
            .then(a.1.deprecated.cmp(&b.1.deprecated))
            .then(a.1.distance.cmp(&b.1.distance))
            .then(a.1.scope.cmp(&b.1.scope))
            .then(b.1.popularity.cmp(&a.1.popularity))
            .then(b.0.cmp(&a.0))
            .then(if prefix.is_empty() { std::cmp::Ordering::Equal } else { a.1.name.len().cmp(&b.1.name.len()) })
            .then(a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
    });
    let mut seen = std::collections::HashSet::new();
    scored
        .into_iter()
        .map(|(_, c)| c)
        // A callable's overloads are told apart once described.
        .filter(|c| seen.insert((c.name.clone(), c.kind.is_callable(), c.kind.is_type(), c.owner.clone(), c.location.clone(), c.tail.clone(), c.source.clone().filter(|_| c.kind.is_callable()))))
        .take(limit)
        .collect()
}

/// The `ranked` candidates of a Java file with what a longer name starts
/// with next to that, whatever its own place (`LiftShorterItemsClassifier`):
/// `List` after `Listener`, a class of the project before the longer one
/// (`LiftShorterClasses`).
pub fn lift_shorter(ranked: Vec<Candidate>) -> Vec<Candidate> {
    let mut named: std::collections::HashMap<String, Vec<usize>> = Default::default();
    for (i, c) in ranked.iter().enumerate() {
        named.entry(c.name.clone()).or_default().push(i);
    }
    let mut left: Vec<Option<Candidate>> = ranked.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(left.len());
    for i in 0..left.len() {
        let Some(longer) = left[i].take() else { continue };
        // Its overloads stay together.
        let mut run = vec![longer];
        for next in left[i + 1..].iter_mut() {
            if next.as_ref().is_some_and(|c| c.name != run[0].name) {
                break;
            }
            run.extend(next.take());
        }
        let longer = &run[0];
        let starts = longer.name.char_indices().skip(1).filter_map(|(end, _)| named.get(&longer.name[..end]));
        let mut shorter: Vec<usize> = starts.flatten().copied().collect();
        shorter.sort_unstable();
        let shorter = shorter.into_iter().filter_map(|i| left[i].take());
        let is_type = longer.kind.is_type();
        let (before, after): (Vec<_>, Vec<_>) = shorter.partition(|c| is_type && c.kind.is_type() && matches!(c.scope, Scope::File | Scope::Project));
        out.extend(before);
        out.extend(run);
        out.extend(after);
    }
    out
}

/// The described candidates as the list shows them: one that can be called
/// with a lambda alone twice; one that a nearer one of the same name and
/// parameter types hides not at all (`ShadowedCallablesFilter`): an
/// overridden member, `Iterable<T>.last()` on a list, which `List<T>.last()`
/// goes before. The overloads of a name by how many parameters they have,
/// the lambda call first (`PreferFewerParametersWeigher`,
/// `TrailingLambdaWeigher`).
pub fn overloads(ranked: Vec<Candidate>) -> Vec<Candidate> {
    // By name and parameter types: whether a member has them.
    let mut seen: std::collections::HashMap<(String, Option<Vec<String>>), bool> = Default::default();
    let mut imported = std::collections::HashSet::new();
    // Each with how many parameters it has.
    let mut out: Vec<(usize, Candidate)> = Vec::with_capacity(ranked.len());
    for c in ranked {
        let types = c.kind.is_callable().then(|| c.tail.as_deref().map(parameter_types)).flatten();
        let arity = types.as_ref().map_or(0, Vec::len);
        // A callable whose declaration wasn't read may be any overload.
        if !c.kind.is_type() && (types.is_some() || !c.kind.is_callable()) && !matches!(c.scope, Scope::Local | Scope::Keyword) {
            let place = c.receiver.as_ref().and(c.location.clone().or(c.owner.clone())).or(c.import.clone());
            let key = (c.name.clone(), types);
            // One yet to be imported goes before the package's other names
            // once it is; not before a member.
            let hidden = match c.scope {
                Scope::UnimportedExtension => seen.get(&key) == Some(&true) || !imported.insert((key, place)),
                _ if c.receiver.is_none() && c.import.is_some() => !imported.insert((key, place)),
                _ => match seen.entry(key) {
                    std::collections::hash_map::Entry::Occupied(_) => true,
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(c.receiver.is_none());
                        false
                    }
                },
            };
            if hidden {
                continue;
            }
        }
        if let Some(tail) = c.trailing.clone() {
            out.push((arity, Candidate { tail: Some(tail), lambda: true, ..c.clone() }));
        }
        out.push((arity, c));
    }
    let same = |(_, a): &(usize, Candidate), (_, b): &(usize, Candidate)| a.name == b.name && a.scope == b.scope && a.kind == b.kind;
    for run in out.chunk_by_mut(same) {
        run.sort_by_key(|(arity, c)| (*arity, !c.lambda));
    }
    out.into_iter().map(|(_, c)| c).collect()
}

/// The types of the parameters a tail, `(a: Int, f: (A, B) -> C) for T in
/// p` or Java's `(int a, List<B> b)`, lists.
pub fn parameter_types(tail: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(list) = tail.strip_prefix('(') else { return out };
    let mut depth = 0;
    let mut from = 0;
    let mut before = ' ';
    for (i, c) in list.char_indices() {
        let end = depth == 0 && c == ')';
        if end || depth == 0 && c == ',' {
            let parameter = list[from..i].trim();
            let java = || parameter.rsplit_once(' ').filter(|(_, name)| name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$'))).map(|(ty, _)| ty);
            let ty = parameter.split_once(": ").map(|(_, ty)| ty).or_else(java).unwrap_or(parameter).trim_end_matches(" = ...");
            if !parameter.is_empty() {
                out.push(format!("{}{ty}", if parameter.starts_with("vararg ") { "vararg " } else { "" }));
            }
            from = i + 1;
        }
        if end {
            break;
        }
        match c {
            '(' | '<' | '[' => depth += 1,
            '>' if before == '-' => {}
            ')' | '>' | ']' => depth -= 1,
            _ => {}
        }
        before = c;
    }
    out
}

/// A language server's completions in the popup's order, as indices into
/// `items` (label, filter text, sort text): those matching the typed
/// `prefix`, better matches first and, within the same match quality, in
/// the server's own order (it knows which are locals and which need an
/// import); items whose label isn't what they filter by (rust-analyzer's
/// `iter().le` for `le`) after the rest. At most `limit`.
pub fn order_server(prefix: &str, items: &[(&str, &str, &str)], limit: usize) -> Vec<usize> {
    let mut scored: Vec<(bool, i32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, (label, filter, _))| Some((!label.starts_with(filter), match_score(prefix, filter)? / 100, i)))
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(items[a.2].2.cmp(items[b.2].2)).then(a.2.cmp(&b.2)));
    scored.into_iter().map(|(_, _, i)| i).take(limit).collect()
}

/// A snippet's text without its tab stops (`${1:x}` → `x`, `${2|a,b|}` →
/// `a`, `$1` and `$0` dropped, `\$` → `$`), and where the first tab stop
/// is (else `$0`), for the caret.
pub fn plain_snippet(snippet: &str) -> (String, Option<usize>) {
    let chars: Vec<char> = snippet.chars().collect();
    let mut out = String::new();
    // (tab stop number, where it is in `out`)
    let mut stops: Vec<(u32, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c != '$' {
            out.push(c);
            i += 1;
            continue;
        }
        let digits = |from: usize| chars[from..].iter().take_while(|c| c.is_ascii_digit()).count();
        let n = digits(i + 1);
        if n > 0 {
            stops.push((chars[i + 1..i + 1 + n].iter().collect::<String>().parse().unwrap_or(0), out.len()));
            i += 1 + n;
            continue;
        }
        let m = if chars.get(i + 1) == Some(&'{') { digits(i + 2) } else { 0 };
        if m == 0 {
            out.push(c);
            i += 1;
            continue;
        }
        let number = chars[i + 2..i + 2 + m].iter().collect::<String>().parse().unwrap_or(0);
        // The placeholder's text, through its closing brace.
        let mut j = i + 2 + m;
        let mut depth = 1;
        let mut inner = String::new();
        while j < chars.len() {
            match chars[j] {
                '\\' if j + 1 < chars.len() => {
                    inner.push('\\');
                    inner.push(chars[j + 1]);
                    j += 1;
                }
                '{' => {
                    depth += 1;
                    inner.push('{');
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    inner.push('}');
                }
                c => inner.push(c),
            }
            j += 1;
        }
        stops.push((number, out.len()));
        let text = match (inner.strip_prefix(':'), inner.strip_prefix('|')) {
            (Some(text), _) => plain_snippet(text).0,
            (_, Some(choices)) => choices.split([',', '|']).next().unwrap_or("").to_owned(),
            _ => String::new(),
        };
        out.push_str(&text);
        i = j + 1;
    }
    let caret = stops.iter().filter(|(n, _)| *n > 0).min_by_key(|(n, _)| *n).or_else(|| stops.iter().find(|(n, _)| *n == 0)).map(|(_, at)| *at);
    (out, caret)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shorter_name_follows_the_longer_one() {
        let of = |name: &str, kind: CandidateKind| Candidate::new(name, kind, Scope::Library);
        let method = |tail: &str| Candidate { tail: Some(tail.into()), ..of("shortenAll", CandidateKind::Method) };
        let ranked = vec![method("(a)"), method("(a, b)"), of("short", CandidateKind::Keyword), of("Short", CandidateKind::Class)];
        // Not between the longer one's overloads; case counts.
        let out: Vec<_> = lift_shorter(ranked).into_iter().map(|c| c.name).collect();
        assert_eq!(out, ["shortenAll", "shortenAll", "short", "Short"]);
    }

    #[test]
    fn orders_server_items() {
        let items = [("print", "print", "09.9999.print"), ("price", "price", "09.0001.price"), ("Path", "Path", "12.0001.Path"), ("xprice", "xprice", "09.0000"), ("pr", "pr", "10")];
        // The exact match, then the server's order among prefix matches.
        assert_eq!(order_server("pr", &items, 10), [4, 1, 0]);
        assert_eq!(order_server("", &items, 2), [3, 1]);
        // Match case: `P` is only the capital's.
        assert_eq!(order_server("P", &items, 10), [2]);
        // A derived item goes after the plain ones.
        let items = [("iter().le", "le", "0"), ("len", "len", "1"), ("le", "le", "2")];
        assert_eq!(order_server("le", &items, 10), [2, 1, 0]);
    }

    #[test]
    fn reads_snippets() {
        assert_eq!(plain_snippet("greet(${1:name})$0"), ("greet(name)".to_owned(), Some(6)));
        assert_eq!(plain_snippet("foo($0)"), ("foo()".to_owned(), Some(4)));
        assert_eq!(plain_snippet("for ${1:x} in ${2|a,b|} {\n\t$0\n}"), ("for x in a {\n\t\n}".to_owned(), Some(4)));
        assert_eq!(plain_snippet("cost \\$5 ${1:a${2:b}}"), ("cost $5 ab".to_owned(), Some(8)));
        assert_eq!(plain_snippet("plain"), ("plain".to_owned(), None));
    }

    #[test]
    fn camel_humps_like_intellij() {
        assert!(match_score("gTV", "getTextView").is_some());
        assert!(match_score("getTV", "getTextView").is_some());
        // Match case: first letter only.
        assert!(match_score("tv", "TextView").is_none());
        assert!(match_score("gtv", "getTextView").is_some());
        assert!(match_score("Size", "size").is_none());
        assert!(score_in(MatchCase::Off, "tv", "TextView").is_some());
        assert!(score_in(MatchCase::AllLetters, "gtv", "getTextView").is_none());
        assert!(score_in(MatchCase::AllLetters, "gTV", "getTextView").is_some());
        assert!(match_score("TV", "TextView").is_some());
        assert!(match_score("xy", "TextView").is_none());
        // The first letter must match.
        assert!(match_score("View", "TextView").is_none());
        // Exact case beats any case, which beats humps.
        assert!(match_score("Str", "String") > score_in(MatchCase::Off, "str", "String"));
        assert!(score_in(MatchCase::Off, "str", "String") > match_score("SB", "StringBuilder"));
    }

    #[test]
    fn overloads_by_their_parameters() {
        assert!(parameter_types("() for List<T> in kotlin").is_empty());
        assert!(parameter_types(" for List<T> in kotlin").is_empty());
        assert_eq!(parameter_types("(f: (A, B) -> C) for List<T> in kotlin"), ["(A, B) -> C"]);
        assert_eq!(parameter_types("(a: Map<K, V>, f: (A) -> C, vararg c: Int = ...) (kotlin)"), ["Map<K, V>", "(A) -> C", "vararg Int"]);
        assert_eq!(parameter_types("(Map<K, V> map, int[] a, Object... rest)"), ["Map<K, V>", "int[]", "Object..."]);
        let c = |tail: &str, trailing: Option<&str>| Candidate { tail: Some(tail.to_owned()), trailing: trailing.map(str::to_owned), ..Candidate::new("first", CandidateKind::Function, Scope::Library) };
        let shown: Vec<String> = overloads(vec![c("(p: () -> Int)", Some(" { p: () -> Int }")), c("()", None), c("()", None)]).into_iter().filter_map(|c| c.tail).collect();
        assert_eq!(shown, ["()", " { p: () -> Int }", "(p: () -> Int)"]);
    }

    #[test]
    fn nearer_scopes_first() {
        let c = |name: &str, scope| Candidate::new(name, CandidateKind::Field, scope);
        let ranked = rank("co", vec![c("count", Scope::Library), c("context", Scope::Project), c("cost", Scope::Local), c("xx", Scope::Local)], 10);
        let names: Vec<&str> = ranked.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["cost", "context", "count"]);
    }
}
