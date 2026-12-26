//! Type hierarchy over the built-in index, for the editor gutter's
//! implementation markers as IntelliJ draws them: "Is implemented in" /
//! "Is overridden in" next to an interface, a class with subclasses or a
//! method with overrides, and "Implements" / "Overrides" next to a method
//! that implements or overrides one in a supertype.
//!
//! The index keeps supertypes by simple name; where a Java or Kotlin name
//! is ambiguous, the file's package and imports pick the class it means,
//! as the compiler does. Elsewhere names match by simple name.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::domain::imports::{self, Header};
use crate::domain::overrides::{may_override, parameter_type};

use super::anonymous::{self, Anonymous};
use super::kotlin_signature::type_params;
use super::lang::Lang;
use super::nav::Target;
use super::store::{FileEntry, ProjectIndex};
use super::symbols::{Declared, Symbol, SymbolKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    /// An interface (or abstract member) with implementations: green I↓.
    Implemented,
    /// A class with subclasses, a method with overrides: blue O↓.
    Overridden,
    /// Implements an interface member: green I↑.
    Implementing,
    /// Overrides a superclass member: blue O↑.
    Overriding,
    /// Android's related files: a class's layouts, a layout's classes.
    Related,
}

impl MarkKind {
    pub fn goes_down(self) -> bool {
        matches!(self, MarkKind::Implemented | MarkKind::Overridden)
    }
}

#[derive(Clone, Debug)]
pub struct GutterMark {
    /// 0-based line of the declaration's name.
    pub line: u32,
    pub kind: MarkKind,
    /// The declaration's name, for the popup title.
    pub name: String,
    /// Its parameter types, "(Bundle?)", for a function; filled from the
    /// file's text.
    pub signature: String,
    /// Where the marker leads: implementations, or the super declaration.
    pub targets: Vec<Target>,
}

impl GutterMark {
    /// IntelliJ's popup title, Kotlin's wording in a Kotlin file:
    /// "Choose Implementation of onCreate(Bundle?) (6 found)".
    pub fn title(&self, kotlin: bool) -> String {
        let types = self.targets.first().is_some_and(|t| t.label.split(' ').next().is_some_and(|k| k != "method" && k != "function" && k != "property" && k != "field"));
        let name = format!("{}{}", self.name, self.signature);
        let n = self.targets.len();
        let what = match self.kind {
            MarkKind::Implemented if types => "Choose Implementation of",
            MarkKind::Overridden if types => "Choose Subclass of",
            MarkKind::Implemented => "Choose Implementation of",
            MarkKind::Overridden if kotlin => "Choose Implementation of",
            MarkKind::Overridden => "Choose Overriding Method of",
            MarkKind::Implementing | MarkKind::Overriding => "Choose Super Method of",
            MarkKind::Related => return "Go to Related Files".to_owned(),
        };
        format!("{what} {name} ({n} found)")
    }
}

/// "(Bundle?, Int)": the parameter types of the function named `name` whose
/// declaration starts on `line`.
pub fn signature(text: &str, line: u32, name: &str) -> String {
    let Some(start) = (if line == 0 { Some(0) } else { text.match_indices('\n').nth(line as usize - 1).map(|(i, _)| i + 1) }) else { return String::new() };
    let rest = &text[start..];
    let Some(at) = rest.find(&format!("{name}(")).or_else(|| rest.find(&format!("{name} ("))).filter(|i| *i < rest.find('\n').unwrap_or(rest.len())) else { return String::new() };
    let open = start + at + rest[at..].find('(').unwrap_or(0);
    let bytes = text.as_bytes();
    let (mut depth, mut end) = (0i32, open);
    for (i, b) in bytes.iter().enumerate().skip(open) {
        match b {
            b'(' | b'<' | b'[' | b'{' => depth += 1,
            b')' | b'>' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
            _ => {}
        }
        if i - open > 2000 {
            return String::new();
        }
    }
    if end <= open {
        return String::new();
    }
    // Split at top-level commas.
    let inner = &text[open + 1..end];
    let mut params = Vec::new();
    let (mut depth, mut from) = (0i32, 0usize);
    for (i, c) in inner.char_indices() {
        match c {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                params.push(&inner[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    params.push(&inner[from..]);
    let types: Vec<String> = params
        .iter()
        .map(|p| p.split('=').next().unwrap_or(p).trim())
        .filter(|p| !p.is_empty())
        .map(|p| {
            // Drop annotations.
            let p = p.split_whitespace().filter(|w| !w.starts_with('@')).collect::<Vec<_>>().join(" ");
            match p.split_once(':') {
                // Kotlin / Swift / TS: `name: Type`.
                Some((_, ty)) => ty.trim().to_owned(),
                // Java / C: `final Type name`.
                None => {
                    let words: Vec<&str> = p.split_whitespace().filter(|w| !matches!(*w, "final" | "const" | "vararg")).collect();
                    match words.len() {
                        0 => String::new(),
                        1 => words[0].to_owned(),
                        n => words[..n - 1].join(" "),
                    }
                }
            }
        })
        .collect();
    format!("({})", types.join(", "))
}

const LIMIT: usize = 500;

fn is_abstract(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Interface | SymbolKind::Protocol | SymbolKind::Trait)
}

/// Types that can have subtypes.
fn is_class_like(kind: SymbolKind) -> bool {
    kind.is_type() && kind != SymbolKind::TypeAlias
}

fn is_member(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Method | SymbolKind::Function | SymbolKind::Property | SymbolKind::Field)
}

fn last_segment(container: &str) -> &str {
    container.rsplit('.').next().unwrap_or(container)
}

fn owner_of(s: &Symbol) -> Option<&str> {
    s.container.as_deref().map(last_segment)
}

fn target(path: &str, entry: &FileEntry, s: &Symbol) -> Target {
    let container = if is_anonymous(s) {
        entry.anonymous.iter().find(|a| (a.class.line, a.class.col) == (s.line, s.col)).and_then(Anonymous::container)
    } else {
        entry.anonymous_of(s).map(Anonymous::member_container).or_else(|| s.container.clone())
    };
    Target {
        path: path.to_owned(),
        line: s.line,
        col: s.col,
        name: s.name.clone(),
        label: format!("{} · {}", s.kind.label(), entry.lang.name()),
        container,
    }
}

fn is_anonymous(s: &Symbol) -> bool {
    s.detail.as_deref() == Some(anonymous::DETAIL)
}

/// The members of a class, one of `entry`'s, anonymous too.
fn members_of<'a>(entry: &'a FileEntry, class: &Symbol) -> Vec<&'a Symbol> {
    if is_anonymous(class) {
        let own = entry.anonymous.iter().find(|a| (a.class.line, a.class.col) == (class.line, class.col));
        return own.into_iter().flat_map(|a| &a.members).filter_map(|at| entry.symbols.get(*at as usize)).filter(|m| is_member(m.kind)).collect();
    }
    let within: HashSet<u32> = entry.anonymous.iter().flat_map(|a| a.members.iter().copied()).collect();
    entry.symbols.iter().enumerate().filter(|(at, m)| is_member(m.kind) && owner_of(m) == Some(class.name.as_str()) && !within.contains(&(*at as u32))).map(|(_, m)| m).collect()
}

type Decl<'a> = (&'a str, &'a FileEntry, &'a Symbol);

fn is_jvm(path: &str) -> bool {
    path.ends_with(".java") || path.ends_with(".kt") || path.ends_with(".kts")
}

/// A file's text, for its package, imports and qualified supertypes; the
/// first 512 KB.
fn read_text(index: &ProjectIndex, path: &str) -> Option<String> {
    use std::io::Read;
    let full = if ProjectIndex::is_external(path) { std::path::PathBuf::from(path) } else { index.root.join(path) };
    let mut buf = Vec::new();
    std::fs::File::open(full).ok()?.take(512 * 1024).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Which declaration a type name in a file means. Headers are read only
/// for names more than one class carries, and once per file.
struct Scopes<'a> {
    index: &'a ProjectIndex,
    read: &'a dyn Fn(&str) -> Option<String>,
    /// Each file's header, and its text for qualifiers.
    headers: HashMap<String, Option<(Header, String)>>,
    /// Class-like declarations per name, with their qualified names; none
    /// when the name is unique.
    decls: HashMap<String, (Vec<Decl<'a>>, Vec<String>)>,
    /// What a name means where it is used: (file, line of the naming type,
    /// name).
    meant: HashMap<(String, Option<u32>, String), Option<Vec<Decl<'a>>>>,
    /// A method's parameter types and the type parameters in its reach, per
    /// (file, line, column).
    params: HashMap<(String, u32, u32), Option<Signature>>,
}

/// A method's parameter types, and the generic names they may use.
type Signature = (Vec<String>, Vec<String>);

impl<'a> Scopes<'a> {
    fn new(index: &'a ProjectIndex, read: &'a dyn Fn(&str) -> Option<String>) -> Self {
        Scopes { index, read, headers: HashMap::new(), decls: HashMap::new(), meant: HashMap::new(), params: HashMap::new() }
    }

    fn header(&mut self, path: &str) -> Option<&Header> {
        if !self.headers.contains_key(path) {
            let header = (self.read)(path).map(|text| (imports::header(&text), text));
            self.headers.insert(path.to_owned(), header);
        }
        self.headers.get(path)?.as_ref().map(|(h, _)| h)
    }

    /// The signature of the Kotlin or Java method `method`; none for other
    /// members or when the text can't tell.
    fn signature(&mut self, path: &str, method: &Symbol) -> Option<Signature> {
        if !is_jvm(path) || !matches!(method.kind, SymbolKind::Method | SymbolKind::Function) {
            return None;
        }
        let key = (path.to_owned(), method.line, method.col);
        if let Some(known) = self.params.get(&key) {
            return known.clone();
        }
        self.header(path);
        let text = self.headers.get(path).and_then(|h| h.as_ref()).map(|(_, text)| text.as_str());
        let signature = text.and_then(|text| read_signature(self.index, path, text, method));
        self.params.insert(key, signature.clone());
        signature
    }

    /// Whether a Java or Kotlin member takes part in overriding: not a
    /// private one, a Java field or static, or a member of a companion
    /// object that has no supertypes of its own (`TAG` is in every class).
    fn overridable(&mut self, path: &str, member: &Symbol) -> bool {
        if !is_jvm(path) {
            return true;
        }
        let java = path.ends_with(".java");
        if java && member.kind == SymbolKind::Field {
            return false;
        }
        let Some(text) = (self.read)(path) else { return true };
        if super::overloads::modified(&text, member, "private") {
            return false;
        }
        if java { !super::overloads::modified(&text, member, "static") } else { !in_plain_companion(&text, member) }
    }

    /// Whether `below`, named like `above`, can override it: not when their
    /// parameters tell them apart as overloads.
    fn overrides(&mut self, below: (&str, &Symbol), above: (&str, &Symbol)) -> bool {
        let (Some(sub), Some(sup)) = (self.signature(below.0, below.1), self.signature(above.0, above.1)) else { return true };
        let generics: Vec<String> = sub.1.iter().chain(&sup.1).cloned().collect();
        may_override(&sub.0, &sup.0, &generics)
    }

    /// The declarations `name` means in the file at `from`, named by the
    /// type declared on line `by` there; `None` when it can't tell, or
    /// there is only one.
    fn meant(&mut self, from: &str, by: Option<u32>, name: &str) -> Option<Vec<Decl<'a>>> {
        if !is_jvm(from) {
            return None;
        }
        let key = (from.to_owned(), by, name.to_owned());
        if let Some(meant) = self.meant.get(&key) {
            return meant.clone();
        }
        let meant = self.through_alias(from, by, name).or_else(|| self.resolve(from, by, name));
        self.meant.insert(key, meant.clone());
        meant
    }

    /// The classes meant by an alias: `name` is a `typealias` of them, or
    /// the type on line `by` wrote an alias (typed or imported) for `name`.
    fn through_alias(&mut self, from: &str, by: Option<u32>, name: &str) -> Option<Vec<Decl<'a>>> {
        let index = self.index;
        if index.symbols_named(name).all(|(_, _, s)| !is_class_like(s.kind)) {
            let (path, _, alias) = index.symbols_named(name).find(|(_, _, s)| s.kind == SymbolKind::TypeAlias && !s.supers.is_empty())?;
            let target = alias.supers[0].clone();
            // (Not through `typealias A = a.A`.)
            if target == name {
                return None;
            }
            let meant = self.meant(path, Some(alias.line), &target);
            return meant.or_else(|| Some(index.symbols_named(&target).filter(|(_, _, s)| is_class_like(s.kind)).collect()));
        }
        // With namesakes only: the file says which one by the alias it wrote.
        let line = by?;
        if index.symbols_named(name).filter(|(_, _, s)| is_class_like(s.kind)).nth(1).is_none() {
            return None;
        }
        self.header(from)?;
        let (header, text) = self.headers.get(from)?.as_ref()?;
        let head: String = text.lines().skip(line as usize).take(20).collect::<Vec<_>>().join("\n");
        let head = head.split('{').next().unwrap_or("");
        let words: Vec<String> = head.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_owned).collect();
        if words.iter().any(|w| w == name) {
            return None;
        }
        let imported = header.imports.iter().find(|(alias, qualified)| words.contains(alias) && qualified.rsplit('.').next() == Some(name)).map(|(_, qualified)| qualified.clone());
        if let Some(qualified) = imported {
            let found = index.symbols_named(name).filter(|(_, _, s)| is_class_like(s.kind));
            return Some(found.filter(|(p, _, s)| self.qualified(p, s) == qualified).collect());
        }
        let typed = words.iter().find_map(|w| index.symbols_named(w).find(|(_, _, s)| s.kind == SymbolKind::TypeAlias && s.supers.first().is_some_and(|t| t == name)));
        let (path, _, alias) = typed?;
        self.meant(path, Some(alias.line), name)
    }

    /// A class's qualified name.
    fn qualified(&mut self, path: &str, class: &Symbol) -> String {
        let package = if is_jvm(path) { self.header(path).map(|h| h.package.clone()) } else { None };
        [package.as_deref().unwrap_or(""), class.container.as_deref().unwrap_or(""), &class.name].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(".")
    }

    fn resolve(&mut self, from: &str, by: Option<u32>, name: &str) -> Option<Vec<Decl<'a>>> {
        if !self.decls.contains_key(name) {
            let found: Vec<Decl<'a>> = self.index.symbols_named(name).filter(|(_, _, s)| is_class_like(s.kind)).collect();
            let (mut decls, mut qualified) = (Vec::new(), Vec::new());
            if found.len() > 1 {
                for d in found {
                    let package = if is_jvm(d.0) { self.header(d.0).map(|h| h.package.clone()) } else { None };
                    qualified.push(match package {
                        None => String::new(),
                        Some(p) => [p.as_str(), d.2.container.as_deref().unwrap_or(""), name].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("."),
                    });
                    decls.push(d);
                }
            }
            self.decls.insert(name.to_owned(), (decls, qualified));
        }
        if self.decls[name].0.len() < 2 {
            return None;
        }
        // `Job.Factory`: the index keeps only the last name. A qualified one
        // tells over the file's own namesake.
        let qualifiers = match by {
            Some(line) => {
                self.header(from);
                self.headers.get(from).and_then(|h| h.as_ref()).map(|(_, text)| imports::qualifiers(text, line, name)).unwrap_or_default()
            }
            None => Vec::new(),
        };
        if !qualifiers.is_empty() {
            let (decls, qualified) = &self.decls[name];
            let (header, _) = self.headers[from].as_ref()?;
            let mut picked: Vec<usize> = qualifiers.iter().flat_map(|q| imports::resolve_qualified(header, q, name, qualified)).collect();
            picked.dedup();
            if !picked.is_empty() {
                return Some(picked.into_iter().map(|i| decls[i]).collect());
            }
        }
        // The file's own class first; not the naming type itself.
        let here: Vec<Decl<'a>> = self.decls[name].0.iter().filter(|d| d.0 == from && Some(d.2.line) != by).copied().collect();
        if !here.is_empty() {
            return Some(here);
        }
        self.header(from)?;
        let (decls, qualified) = &self.decls[name];
        let (header, _) = self.headers[from].as_ref()?;
        // One the header doesn't point at is a library's or the JDK's, not
        // any of these.
        let picked = if qualifiers.is_empty() { imports::resolve(header, name, qualified).unwrap_or_default() } else { Vec::new() };
        Some(picked.into_iter().map(|i| decls[i]).collect())
    }

    /// Whether `name`, a supertype of the type on line `by` in the file at
    /// `from`, can mean the declaration at `path`:`line`.
    fn refers_to(&mut self, from: &str, by: u32, name: &str, path: &str, line: u32) -> bool {
        self.meant(from, Some(by), name).is_none_or(|decls| decls.iter().any(|(p, _, s)| *p == path && s.line == line))
    }
}

/// Whether the Kotlin member is right in a companion object without
/// supertypes. Read off the braces: parsing each candidate's file is slow.
fn in_plain_companion(text: &str, member: &Symbol) -> bool {
    let Some(at) = crate::domain::rename::offset_of(text, member.line, member.col) else { return false };
    let Some(from) = text[..at].rfind("companion object") else { return false };
    let Some(open) = text[from..at].find('{').map(|i| from + i) else { return false };
    let depth = text[open..at].bytes().try_fold(0i32, |depth, b| {
        let depth = depth + (b == b'{') as i32 - (b == b'}') as i32;
        (depth > 0).then_some(depth)
    });
    depth == Some(1) && !text[from..open].contains(':')
}

/// `method`'s parameter types from its file's text, with the type
/// parameters of it and its classes, and the type aliases it names.
fn read_signature(index: &ProjectIndex, path: &str, text: &str, method: &Symbol) -> Option<Signature> {
    let at = crate::domain::rename::offset_of(text, method.line, method.col)?;
    let kotlin = !path.ends_with(".java");
    let types: Vec<String> = crate::domain::parameter_info::parameters(text, at)?.iter().map(|p| parameter_type(p, kotlin)).collect();
    // `fun <T> f`, `<T> void f`, and `<T>` after each enclosing class's name.
    let mut generics = Vec::new();
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut lists = Vec::new();
    if let Some(open) = text[line..at].find('<') {
        lists.push(line + open);
    }
    if let Some(entry) = index.file(path) {
        for class in entry.symbols.iter().filter(|c| is_class_like(c.kind) && c.line <= method.line && method.line <= c.end_line) {
            if let Some(name) = crate::domain::rename::offset_of(text, class.line, class.col).filter(|at| text[*at..].starts_with(&class.name)) {
                lists.push(name + class.name.len());
            }
        }
    }
    for open in lists {
        if let Some(list) = text.get(open..).filter(|rest| rest.starts_with('<')) {
            generics.extend(type_params(list).0.iter().filter_map(|p| p.split_whitespace().next().map(str::to_owned)));
        }
    }
    let aliases = types
        .iter()
        .flat_map(|ty| ty.split(|c: char| !(c.is_alphanumeric() || c == '_')))
        .filter(|word| index.symbols_named(word).any(|(_, _, s)| s.kind == SymbolKind::TypeAlias))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    generics.extend(aliases);
    Some((types, generics))
}

/// Every project type extending `name` (declared at `decl`, when known),
/// directly or further down, those without a name too.
fn subtypes<'a>(scopes: &mut Scopes<'a>, name: &str, decl: Option<(&str, u32)>) -> Vec<Decl<'a>> {
    let index = scopes.index;
    let mut out = Vec::new();
    let mut seen: HashSet<(&str, u32)> = HashSet::new();
    let mut queue = VecDeque::from([(name.to_owned(), decl.map(|(p, l)| (p.to_owned(), l)))]);
    while let Some((parent, decl)) = queue.pop_front() {
        for (path, entry, s) in index.subtypes_of(&parent) {
            if !is_class_like(s.kind) || seen.contains(&(path, s.line)) {
                continue;
            }
            if decl.as_ref().is_some_and(|(p, l)| !scopes.refers_to(path, s.line, &parent, p, *l)) {
                continue;
            }
            seen.insert((path, s.line));
            out.push((path, entry, s));
            queue.push_back((s.name.clone(), Some((path.to_owned(), s.line))));
            if out.len() >= LIMIT {
                return out;
            }
        }
        // Nothing extends an anonymous class.
        for (path, entry, a) in index.anonymous_subtypes_of(&parent) {
            if decl.as_ref().is_some_and(|(p, l)| !scopes.refers_to(path, a.class.line, &parent, p, *l)) {
                continue;
            }
            out.push((path, entry, &a.class));
            if out.len() >= LIMIT {
                return out;
            }
        }
    }
    out
}

/// As IntelliJ lists them: the project's before libraries', by class
/// name, then location.
fn sort(targets: &mut [Target]) {
    targets.sort_by(|a, b| {
        // The project's first, then libraries'.
        let key = |t: &Target| (ProjectIndex::is_external(&t.path), t.container.clone().unwrap_or_default(), t.name.clone(), t.path.clone(), t.line);
        key(a).cmp(&key(b))
    });
}

/// Members of the types below one type, by member name, built once per
/// type and shared by all of its members.
type MembersBelow<'a> = HashMap<&'a str, Vec<(&'a str, &'a FileEntry, &'a Symbol)>>;

/// The members named `name` with each owner, built once per member name:
/// walking up the supertypes then looks each one up instead of scanning
/// every namesake again.
type ByOwner<'a> = HashMap<&'a str, Vec<(&'a str, &'a FileEntry, &'a Symbol)>>;

/// Per supertype: whether it is abstract, and its own supertypes with the
/// file and line naming them.
struct Parent {
    is_abstract: bool,
    supers: Vec<(String, String, Option<u32>)>,
}

/// The gutter markers of a file, from its current text and symbols.
/// Every Kotlin and Java class of the project inheriting from the class
/// `name` declared at `path`, directly or further down: what Rename inheritors offers
/// (`ClassInheritorsSearch`, deep).
pub fn inheritors(index: &ProjectIndex, name: &str, path: &str) -> Vec<Target> {
    let read = |p: &str| read_text(index, p);
    let mut scopes = Scopes::new(index, &read);
    let line = index.file(path).and_then(|e| e.symbols.iter().find(|s| is_class_like(s.kind) && s.name == name)).map(|s| s.line);
    subtypes(&mut scopes, name, line.map(|line| (path, line)))
        .into_iter()
        .filter(|(path, _, s)| !is_anonymous(s) && !ProjectIndex::is_external(path) && (path.ends_with(".kt") || path.ends_with(".java")))
        .map(|(path, entry, s)| target(path, entry, s))
        .collect()
}

pub fn gutter_marks(index: &ProjectIndex, path: &str, text: &str, declared: &Declared) -> Vec<GutterMark> {
    let read = |p: &str| if p == path { Some(text.to_owned()) } else { read_text(index, p) };
    marks_with(index, path, declared, None, &read)
}

/// The marks of `only` one of the symbols, by position, or of all.
fn marks_with(index: &ProjectIndex, path: &str, declared: &Declared, only: Option<usize>, read: &dyn Fn(&str) -> Option<String>) -> Vec<GutterMark> {
    let symbols = &declared.symbols;
    let nameless: HashMap<u32, &Symbol> = declared.anonymous.iter().flat_map(|a| a.members.iter().map(|m| (*m, &a.class))).collect();
    let mut out = Vec::new();
    let mut scopes = Scopes::new(index, read);
    // Subtypes per type (name and line: a file can have two of a name),
    // shared by the type and its members.
    let mut below: HashMap<(String, Option<u32>), Vec<Decl>> = HashMap::new();
    let mut members_below: HashMap<(String, Option<u32>), MembersBelow> = HashMap::new();
    let mut by_owner: HashMap<&str, ByOwner> = HashMap::new();
    let mut parents: HashMap<(String, Vec<String>), Parent> = HashMap::new();
    let types_here: HashMap<&str, &Symbol> = symbols.iter().filter(|s| is_class_like(s.kind)).map(|s| (s.name.as_str(), s)).collect();

    for (at, s) in symbols.iter().enumerate() {
        if only.is_some_and(|only| only != at) {
            continue;
        }
        if is_class_like(s.kind) {
            let subs = below.entry((s.name.clone(), Some(s.line))).or_insert_with(|| subtypes(&mut scopes, &s.name, Some((path, s.line))));
            let mut targets: Vec<Target> = subs.iter().map(|(p, e, sub)| target(p, e, sub)).collect();
            // A Rust trait is implemented by `impl Trait for T` blocks, known
            // by their methods: one entry per implementing type.
            if s.kind == SymbolKind::Trait {
                let mut types = HashSet::new();
                for (p, e, m) in index.subtypes_of(&s.name) {
                    if is_member(m.kind) && types.insert((p.to_owned(), m.container.clone())) {
                        let mut t = target(p, e, m);
                        t.name = owner_of(m).unwrap_or(&m.name).to_owned();
                        t.container = None;
                        targets.push(t);
                    }
                }
            }
            if !targets.is_empty() {
                sort(&mut targets);
                let kind = if is_abstract(s.kind) { MarkKind::Implemented } else { MarkKind::Overridden };
                out.push(GutterMark { line: s.line, kind, name: s.name.clone(), signature: String::new(), targets });
            }
            continue;
        }
        if !is_member(s.kind) || s.kind == SymbolKind::Field && s.supers.is_empty() {
            continue;
        }
        let Some(owner) = owner_of(s) else { continue };
        let nameless = nameless.get(&(at as u32)).copied();
        // The one around the member: `CreateCallLink` can be both a row and
        // a row's id in one file.
        let around = || symbols.iter().filter(|t| is_class_like(t.kind) && t.name == owner && t.line <= s.line && s.line <= t.end_line).max_by_key(|t| t.line);
        let owner_type = nameless.or_else(around).or_else(|| types_here.get(owner).copied());
        let line = owner_type.map(|t| t.line);
        let abstract_owner = owner_type.is_some_and(|t| is_abstract(t.kind));

        // Down: the same member in subtypes (Rust: in impls of the trait);
        // an anonymous class has none.
        let members = (nameless.is_none()).then(|| members_below.entry((owner.to_owned(), line)).or_insert_with(|| {
            let subs = below.entry((owner.to_owned(), line)).or_insert_with(|| subtypes(&mut scopes, owner, line.map(|line| (path, line))));
            let mut members: MembersBelow = HashMap::new();
            for (p, _, sub) in subs.iter() {
                let Some(entry) = index.file(p) else { continue };
                for m in members_of(entry, sub) {
                    members.entry(m.name.as_str()).or_default().push((p, entry, m));
                }
            }
            if owner_type.is_some_and(|t| t.kind == SymbolKind::Trait) {
                for (p, e, m) in index.subtypes_of(owner) {
                    if is_member(m.kind) {
                        members.entry(m.name.as_str()).or_default().push((p, e, m));
                    }
                }
            }
            members
        }));
        let mut targets: Vec<Target> = members.and_then(|members| members.get(s.name.as_str())).into_iter().flatten().filter(|(p, _, m)| scopes.overrides((p, m), (path, s)) && scopes.overridable(p, m)).map(|(p, e, m)| target(p, e, m)).collect();
        if !targets.is_empty() && scopes.overridable(path, s) {
            sort(&mut targets);
            let kind = if s.decl || abstract_owner { MarkKind::Implemented } else { MarkKind::Overridden };
            out.push(GutterMark { line: s.line, kind, name: s.name.clone(), signature: String::new(), targets });
        }

        // Up: the nearest supertype declaring the same member.
        let mut queue: VecDeque<(String, String, Option<u32>)> = owner_type
            .into_iter()
            .flat_map(|t| t.supers.iter().map(|n| (n.clone(), path.to_owned(), Some(t.line))))
            .chain(s.supers.iter().map(|n| (n.clone(), path.to_owned(), None)))
            .collect();
        if queue.is_empty() {
            continue;
        }
        let namesakes = by_owner.entry(s.name.as_str()).or_insert_with(|| {
            let mut map: ByOwner = HashMap::new();
            for (p, e, m) in index.symbols_named(&s.name) {
                if is_member(m.kind) && e.anonymous_of(m).is_none() {
                    if let Some(owner) = owner_of(m) {
                        map.entry(owner).or_default().push((p, e, m));
                    }
                }
            }
            map
        });
        // The types walked, by name and the declarations it means there: the
        // `Job.Factory` above `class Factory` is another type than it.
        let mut seen: HashSet<(String, Vec<String>)> = HashSet::new();
        if nameless.is_none() {
            seen.insert((owner.to_owned(), Vec::new()));
            seen.extend(line.map(|line| (owner.to_owned(), vec![format!("{path}:{line}")])));
        }
        let mut found: Vec<(Target, bool)> = Vec::new();
        while let Some((parent, from, by)) = queue.pop_front() {
            let meant = scopes.meant(&from, by, &parent);
            let key = (parent.clone(), meant.as_ref().map(|d| d.iter().map(|(p, _, s)| format!("{p}:{}", s.line)).collect()).unwrap_or_default());
            if !seen.insert(key.clone()) || seen.len() > 64 {
                continue;
            }
            let info = parents.entry(key).or_insert_with(|| {
                let mut info = Parent { is_abstract: false, supers: Vec::new() };
                let decls: Vec<Decl> = match &meant {
                    Some(decls) => decls.clone(),
                    None => index.symbols_named(&parent).filter(|(_, _, t)| is_class_like(t.kind)).collect(),
                };
                for (p, _, t) in decls {
                    info.is_abstract |= is_abstract(t.kind);
                    info.supers.extend(t.supers.iter().map(|n| (n.clone(), p.to_owned(), Some(t.line))));
                }
                info
            });
            let inside = |p: &str, m: &Symbol| meant.as_ref().is_none_or(|decls| decls.iter().any(|(dp, _, d)| *dp == p && d.line <= m.line && m.line <= d.end_line));
            let named = meant.as_ref().and_then(|decls| decls.first()).map_or(parent.as_str(), |d| d.2.name.as_str());
            for (p, e, m) in namesakes.get(named).into_iter().flatten() {
                if !(*p == path && m.line == s.line) && inside(p, m) && scopes.overrides((path, s), (p, m)) && scopes.overridable(p, m) {
                    found.push((target(p, e, m), m.decl || info.is_abstract));
                }
            }
            if !found.is_empty() {
                break;
            }
            queue.extend(info.supers.iter().cloned());
        }
        if !found.is_empty() && scopes.overridable(path, s) {
            let kind = if found.iter().any(|(_, implements)| *implements) { MarkKind::Implementing } else { MarkKind::Overriding };
            out.push(GutterMark { line: s.line, kind, name: s.name.clone(), signature: String::new(), targets: found.into_iter().map(|(t, _)| t).collect() });
        }
    }
    out
}

/// What Go to Super Method (Ctrl+U) starts from, as IntelliJ names the
/// action and its chooser by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuperOf {
    Method,
    Property,
    Class,
}

impl SuperOf {
    /// The editor menu's Go To item: IntelliJ's GotoSuperMethod, Kotlin's
    /// Super Property / Super Class, Java's Super Class or Interface.
    pub fn menu_text(self, kotlin: bool) -> &'static str {
        match self {
            SuperOf::Property if kotlin => "Super Property",
            SuperOf::Class if kotlin => "Super Class",
            SuperOf::Class => "Super Class or Interface",
            _ => "Super Method",
        }
    }

    /// The chooser's title when there are several.
    pub fn title(self, kotlin: bool) -> &'static str {
        match (self, kotlin) {
            (SuperOf::Class, true) => "Choose Super Class or Interface",
            (SuperOf::Property, true) => "Choose Super Property",
            (_, true) => "Choose Super Function",
            (SuperOf::Class, false) => "Choose super class or interface",
            (_, false) => "Choose super method",
        }
    }
}

/// The innermost member or type around a line, what Go to Super Method
/// starts from.
pub fn enclosing(symbols: &[Symbol], line: u32) -> Option<(&Symbol, SuperOf)> {
    let s = symbols
        .iter()
        .filter(|s| (is_member(s.kind) || is_class_like(s.kind)) && s.line <= line && line <= s.end_line.max(s.line))
        .min_by_key(|s| (s.end_line.max(s.line) - s.line, std::cmp::Reverse(s.line)))?;
    let of = match s.kind {
        SymbolKind::Method | SymbolKind::Function => SuperOf::Method,
        SymbolKind::Property | SymbolKind::Field => SuperOf::Property,
        _ => SuperOf::Class,
    };
    Some((s, of))
}

/// Go to Super Method (Ctrl+U) at a line, as IntelliJ's GotoSuperAction:
/// from a member, what it overrides or implements (the gutter's I↑ / O↑);
/// from a type, the types it extends or implements, as listed. Empty when
/// there is none.
pub fn super_targets(index: &ProjectIndex, path: &str, text: &str, declared: &Declared, line: u32) -> Option<(SuperOf, Vec<Target>)> {
    let (s, of) = enclosing(&declared.symbols, line)?;
    let read = |p: &str| if p == path { Some(text.to_owned()) } else { read_text(index, p) };
    if of == SuperOf::Class {
        let mut scopes = Scopes::new(index, &read);
        let mut targets: Vec<Target> = Vec::new();
        for name in &s.supers {
            let decls: Vec<Decl> = match scopes.meant(path, Some(s.line), name) {
                Some(decls) => decls,
                None => declaration(index, name, None).into_iter().collect(),
            };
            for (p, e, t) in decls {
                if !(p == path && t.line == s.line) && !targets.iter().any(|x| x.path == p && x.line == t.line) {
                    targets.push(target(p, e, t));
                }
            }
        }
        return Some((of, targets));
    }
    // The gutter's upward marks.
    let at = declared.symbols.iter().position(|t| std::ptr::eq(t, s))?;
    let targets = marks_with(index, path, declared, Some(at), &read)
        .into_iter()
        .find(|m| m.line == s.line && m.name == s.name && !m.kind.goes_down())
        .map(|m| m.targets)
        .unwrap_or_default();
    Some((of, targets))
}

/// Type Hierarchy's (Ctrl+H) three views, as IntelliJ's toolbar switches
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeView {
    /// The superclass chain down to the type, then its subtypes.
    Type,
    /// The type, and everything it extends or implements.
    Supertypes,
    /// The type, and everything extending it.
    Subtypes,
}

/// A type in the hierarchy: its declaration (none for a type outside the
/// project and its libraries) and the types under it.
#[derive(Clone, Debug)]
pub struct TypeNode {
    pub name: String,
    pub target: Option<Target>,
    pub symbol: Option<Symbol>,
    pub kotlin: bool,
    pub children: Vec<TypeNode>,
    /// In a Method Hierarchy: whether the type defines the method, and
    /// where.
    pub method: Option<(MethodMark, Option<Target>)>,
    /// A Kotlin / Java type's package (empty: the default package),
    /// IntelliJ's "(com.example)" after the name.
    pub package: Option<String>,
}

/// Method Hierarchy's (Ctrl+Shift+H) marks, IntelliJ's legend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodMark {
    /// The type defines the method: +.
    Defined,
    /// It doesn't, and inherits it: −.
    Inherited,
    /// It doesn't, but should: a concrete class under an abstract one: !.
    ShouldDefine,
}

/// A type's declaration as (file, line), to tell namesakes apart.
pub type At = (String, u32);

/// The declaration named `name` that a hierarchy at `offset` of this file
/// is for: the one declared on that line, the one Go to Declaration finds,
/// else the one around the caret. None when none of them says.
pub fn declaration_at(index: &ProjectIndex, path: &str, lang: Lang, text: &str, offset: usize, name: &str) -> Option<At> {
    let (line, _) = super::nav::position(text, offset);
    let declared = super::symbols::declared(lang, text).symbols;
    let named = || declared.iter().filter(|s| is_class_like(s.kind) && s.name == name);
    if let Some(s) = named().find(|s| s.line == line) {
        return Some((path.to_owned(), s.line));
    }
    let used = super::nav::definitions(index, path, lang, text, offset)
        .into_iter()
        .find(|t| index.symbols_named(name).any(|(p, _, s)| is_class_like(s.kind) && p == t.path && s.line == t.line));
    used.map(|t| (t.path, t.line)).or_else(|| named().filter(|s| s.line <= line && line <= s.end_line).max_by_key(|s| s.line).map(|s| (path.to_owned(), s.line)))
}

/// The line of the class named `name` around `line` of the file.
pub fn class_around(index: &ProjectIndex, path: &str, line: u32, name: &str) -> Option<u32> {
    let around = |s: &&Symbol| is_class_like(s.kind) && s.name == name && (s.line..=s.end_line).contains(&line);
    index.file(path)?.symbols.iter().filter(around).map(|s| s.line).max()
}

/// The declarations above the class declared on `line` of the file, those
/// its supertypes mean rather than every class of their names. The class
/// may be one without a name.
pub fn declarations_above(index: &ProjectIndex, path: &str, line: u32) -> HashSet<At> {
    let read = |p: &str| index.read_text(p);
    let mut scopes = Scopes::new(index, &read);
    let mut out = HashSet::new();
    let Some((path, entry)) = index.files.get_key_value(path) else { return out };
    let classes = entry.symbols.iter().filter(|s| is_class_like(s.kind)).chain(entry.anonymous.iter().map(|a| &a.class));
    let mut queue: Vec<Decl> = classes.filter(|s| s.line == line).map(|s| (path.as_str(), entry, s)).collect();
    while let Some(class) = queue.pop() {
        for parent in &class.2.supers {
            let Some(above) = parent_declaration(&mut scopes, class, parent) else { continue };
            if out.len() < 64 && out.insert((above.0.to_owned(), above.2.line)) {
                queue.push(above);
            }
        }
    }
    out
}

/// A type's declaration: the one at `at`, else the project's first, then
/// the libraries'.
fn declaration<'a>(index: &'a ProjectIndex, name: &str, at: Option<&At>) -> Option<Decl<'a>> {
    let all = || index.symbols_named(name).filter(|(_, _, s)| is_class_like(s.kind));
    at.and_then(|(path, line)| all().find(|(p, _, s)| p == path && s.line == *line)).or_else(|| all().next())
}

/// The declaration the supertype `parent` of `class` means; none for one
/// that isn't indexed.
fn parent_declaration<'a>(scopes: &mut Scopes<'a>, class: Decl<'a>, parent: &str) -> Option<Decl<'a>> {
    match scopes.meant(class.0, Some(class.2.line), parent) {
        Some(meant) => meant.first().copied(),
        None => declaration(scopes.index, parent, None),
    }
}

fn type_node(name: &str, decl: Option<Decl>) -> TypeNode {
    TypeNode {
        name: name.to_owned(),
        target: decl.map(|(p, e, s)| target(p, e, s)),
        symbol: decl.map(|(_, _, s)| s.clone()),
        kotlin: decl.is_some_and(|(_, e, _)| e.lang == Lang::Kotlin),
        children: Vec::new(),
        method: None,
        package: None,
    }
}

fn subtype_tree<'a>(scopes: &mut Scopes<'a>, name: &str, decl: Option<Decl<'a>>, seen: &mut HashSet<(&'a str, u32)>, budget: &mut usize) -> Vec<TypeNode> {
    let index = scopes.index;
    let mut found: Vec<Decl> = Vec::new();
    for (p, e, s) in index.subtypes_of(name) {
        if is_class_like(s.kind) && !found.iter().any(|(fp, _, fs)| *fp == p && fs.line == s.line) {
            found.push((p, e, s));
        }
    }
    found.extend(index.anonymous_subtypes_of(name).map(|(p, e, a)| (p, e, &a.class)));
    if let Some((path, _, class)) = decl {
        found.retain(|(p, _, s)| scopes.refers_to(p, s.line, name, path, class.line));
    }
    found.sort_by(|a, b| (ProjectIndex::is_external(a.0), &a.2.name).cmp(&(ProjectIndex::is_external(b.0), &b.2.name)));
    let mut out = Vec::new();
    for (p, e, s) in found {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let mut node = type_node(&s.name, Some((p, e, s)));
        if !is_anonymous(s) && seen.insert((p, s.line)) {
            node.children = subtype_tree(scopes, &s.name, Some((p, e, s)), seen, budget);
        }
        out.push(node);
    }
    out
}

fn supertype_tree<'a>(scopes: &mut Scopes<'a>, class: Decl<'a>, seen: &mut HashSet<(&'a str, u32)>, budget: &mut usize) -> Vec<TypeNode> {
    let mut out = Vec::new();
    for parent in &class.2.supers {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let decl = parent_declaration(scopes, class, parent);
        let mut node = type_node(decl.map_or(parent.as_str(), |d| d.2.name.as_str()), decl);
        if let Some(d) = decl.filter(|d| seen.insert((d.0, d.2.line))) {
            node.children = supertype_tree(scopes, d, seen, budget);
        }
        out.push(node);
    }
    out
}

/// A type's superclass: the first supertype that isn't an interface (one
/// not found counts, as Kotlin lists the class first).
fn superclass<'a>(scopes: &mut Scopes<'a>, class: Decl<'a>) -> Option<(String, Option<Decl<'a>>)> {
    if is_abstract(class.2.kind) {
        return None;
    }
    class.2.supers.iter().map(|p| (p.clone(), parent_declaration(scopes, class, p))).find(|(_, d)| d.is_none_or(|(_, _, s)| !is_abstract(s.kind)))
}

/// Reads each Kotlin / Java type's package from its file, once a file.
fn fill_packages(index: &ProjectIndex, node: &mut TypeNode, read: &mut HashMap<String, Option<String>>) {
    if let Some(path) = node.target.as_ref().map(|t| t.path.clone()).filter(|p| is_jvm(p)) {
        node.package = read.entry(path.clone()).or_insert_with(|| read_text(index, &path).map(|t| crate::domain::debugger::package_of(&t))).clone();
    }
    for c in &mut node.children {
        fill_packages(index, c, read);
    }
}

/// The hierarchy of the type named `name`, declared at `at` when known, in
/// one of the three views.
pub fn type_hierarchy(index: &ProjectIndex, name: &str, at: Option<At>, view: TypeView) -> TypeNode {
    let read = |p: &str| read_text(index, p);
    let mut scopes = Scopes::new(index, &read);
    let decl = declaration(index, name, at.as_ref());
    let mut seen: HashSet<(&str, u32)> = decl.iter().map(|(p, _, s)| (*p, s.line)).collect();
    let mut budget = LIMIT;
    let mut node = type_node(name, decl);
    match view {
        TypeView::Supertypes => node.children = decl.map(|d| supertype_tree(&mut scopes, d, &mut seen, &mut budget)).unwrap_or_default(),
        TypeView::Subtypes => node.children = subtype_tree(&mut scopes, name, decl, &mut seen, &mut budget),
        TypeView::Type => {
            node.children = subtype_tree(&mut scopes, name, decl, &mut seen, &mut budget);
            let mut at = decl;
            let mut up_to: HashSet<(&str, u32)> = decl.iter().map(|(p, _, s)| (*p, s.line)).collect();
            while let Some((parent, above)) = at.and_then(|d| superclass(&mut scopes, d)) {
                if above.is_some_and(|d| !up_to.insert((d.0, d.2.line))) {
                    break;
                }
                let mut up = type_node(&parent, above);
                up.children = vec![node];
                node = up;
                at = above;
            }
            // A class's chain starts at Any (Kotlin) / Object (Java), as
            // IntelliJ shows it; an interface's doesn't.
            let class = node.symbol.as_ref().is_some_and(|s| !is_abstract(s.kind) && s.kind != SymbolKind::Enum);
            let root = if node.kotlin { "Any" } else { "Object" };
            if class && node.name != root {
                let mut top = type_node(root, declaration(index, root, None));
                top.children = vec![node];
                node = top;
            }
        }
    }
    fill_packages(index, &mut node, &mut HashMap::new());
    node
}

/// The member `method` of the type named `owner`.
fn member_of<'a>(index: &'a ProjectIndex, owner: &str, method: &str) -> Option<(&'a str, &'a FileEntry, &'a Symbol)> {
    index.symbols_named(method).find(|(_, e, m)| is_member(m.kind) && owner_of(m) == Some(owner) && e.anonymous_of(m).is_none())
}

/// The member `method` declared in this class itself.
fn member_in<'a>(index: &'a ProjectIndex, (path, entry, class): Decl<'a>, method: &str) -> Option<Decl<'a>> {
    // Elsewhere members can be outside the type's lines (`impl`, categories).
    if !is_jvm(path) {
        return member_of(index, &class.name, method);
    }
    let inside = |m: &&Symbol| m.name == method && is_member(m.kind) && owner_of(m) == Some(class.name.as_str()) && (class.line..=class.end_line).contains(&m.line) && entry.anonymous_of(m).is_none();
    entry.symbols.iter().find(inside).map(|m| (path, entry, m))
}

/// The member `method` of a hierarchy's type.
fn member_of_node<'a>(index: &'a ProjectIndex, node: &TypeNode, method: &str) -> Option<(&'a str, &'a FileEntry, &'a Symbol)> {
    let (Some(class), Some(at)) = (&node.symbol, &node.target) else { return member_of(index, &node.name, method) };
    let (path, entry) = index.files.get_key_value(&at.path)?;
    if !is_anonymous(class) {
        let class = entry.symbols.iter().find(|s| (s.line, s.col) == (class.line, class.col))?;
        return member_in(index, (path.as_str(), entry, class), method);
    }
    members_of(entry, class).into_iter().find(|m| m.name == method).map(|m| (path.as_str(), entry, m))
}

fn mark_method(index: &ProjectIndex, node: &mut TypeNode, method: &str, must_define: bool) {
    let concrete = node.symbol.as_ref().is_some_and(|s| !is_abstract(s.kind) && s.detail.as_deref() != Some("abstract"));
    let (mark, must_define) = match member_of_node(index, node, method) {
        Some((p, e, m)) => {
            node.method = Some((MethodMark::Defined, Some(target(p, e, m))));
            // An interface's or abstract member: subclasses must define it.
            let abstract_member = m.decl && !concrete;
            return node.children.iter_mut().for_each(|c| mark_method(index, c, method, abstract_member));
        }
        None if must_define && concrete => (MethodMark::ShouldDefine, false),
        None => (MethodMark::Inherited, must_define),
    };
    node.method = Some((mark, None));
    for c in &mut node.children {
        mark_method(index, c, method, must_define);
    }
}

/// The Method Hierarchy of `method` in the type named `owner`, declared at
/// `at` when known: from the topmost supertype declaring it, every subtype,
/// each marked.
pub fn method_hierarchy(index: &ProjectIndex, owner: &str, at: Option<At>, method: &str) -> TypeNode {
    let read = |p: &str| read_text(index, p);
    let mut scopes = Scopes::new(index, &read);
    let mut name = owner.to_owned();
    let mut top = declaration(index, owner, at.as_ref());
    let mut seen: HashSet<(String, Option<(&str, u32)>)> = HashSet::new();
    'up: while let Some(from) = top {
        let mut queue: VecDeque<(Decl, String)> = from.2.supers.iter().map(|p| (from, p.clone())).collect();
        while let Some((class, parent)) = queue.pop_front() {
            let Some(decl) = parent_declaration(&mut scopes, class, &parent) else { continue };
            if seen.len() > 64 || !seen.insert((parent.clone(), Some((decl.0, decl.2.line)))) {
                continue;
            }
            if member_in(index, decl, method).is_some() {
                name = decl.2.name.clone();
                top = Some(decl);
                continue 'up;
            }
            queue.extend(decl.2.supers.iter().map(|p| (decl, p.clone())));
        }
        break;
    }
    let mut node = type_node(&name, top);
    let mut seen: HashSet<(&str, u32)> = top.iter().map(|(p, _, s)| (*p, s.line)).collect();
    let mut budget = LIMIT;
    node.children = subtype_tree(&mut scopes, &name, top, &mut seen, &mut budget);
    mark_method(index, &mut node, method, false);
    fill_packages(index, &mut node, &mut HashMap::new());
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::lang::Lang;
    use crate::index::symbols;

    fn index_of(files: &[(&str, Lang, &str)]) -> ProjectIndex {
        let mut index = ProjectIndex::default();
        for (path, lang, text) in files {
            let Declared { symbols, anonymous } = symbols::declared(*lang, text);
            let entry = FileEntry { lang: *lang, mtime: 0, size: 0, symbols, bridges: Vec::new(), anonymous };
            index.insert_for_test(path, entry);
        }
        index
    }

    fn declared(index: &ProjectIndex, path: &str) -> Declared {
        let entry = &index.files[path];
        Declared { symbols: entry.symbols.clone(), anonymous: entry.anonymous.clone() }
    }

    fn marks(index: &ProjectIndex, path: &str) -> Vec<(u32, MarkKind, Vec<String>)> {
        marks_with(index, path, &declared(index, path), None, &|_| None)
            .into_iter()
            .map(|m| (m.line, m.kind, m.targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect()))
            .collect()
    }

    #[test]
    fn follows_type_and_import_aliases() {
        let files = [
            ("base.kt", "package a\ninterface OnEvent {\n    fun fire()\n}\nopen class Base {\n    open fun go() {}\n}\ntypealias Listener = OnEvent\ntypealias Handler = (Int) -> Unit\n"),
            ("t.kt", "package a\nclass T : Listener {\n    override fun fire() {}\n}\n"),
            ("i.kt", "package b\nimport a.Base as Root\nclass I : Root() {\n    override fun go() {}\n}\n"),
            // Namesakes of both, which neither means.
            ("other.kt", "package c\nopen class Base {\n    open fun go() {}\n}\ninterface OnEvent {\n    fun fire()\n}\n"),
            // An alias whose name is also a class's: what extends it isn't below OnEvent.
            ("own.kt", "package d\ntypealias Sink = a.OnEvent\n"),
            ("sink.kt", "package e\nopen class Sink\nclass S : Sink() {\n    fun fire() {}\n}\n"),
        ];
        let mut index = index_of(&files.map(|(path, text)| (path, Lang::Kotlin, text)));
        // Namesakes are told apart by their files' packages and imports.
        index.root = std::env::temp_dir().join(format!("junction-alias-supers-{}", std::process::id()));
        std::fs::create_dir_all(&index.root).unwrap();
        for (path, text) in files {
            std::fs::write(index.root.join(path), text).unwrap();
        }
        let root = index.root.clone();
        let read = move |path: &str| std::fs::read_to_string(root.join(path)).ok();
        let marks = |index: &ProjectIndex, path: &str| -> Vec<(u32, Vec<String>)> {
            marks_with(index, path, &declared(index, path), None, &read).into_iter().map(|m| (m.line, m.targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect())).collect()
        };
        let supers = |index: &ProjectIndex, path: &str, line: u32| {
            let text = read(path).unwrap();
            super_targets(index, path, &text, &declared(index, path), line).map(|(of, targets)| (of, targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect::<Vec<_>>()))
        };
        let at = |path: &str, line: u32| format!("{path}:{line}");
        let down = marks(&index, "base.kt");
        let below = |line: u32| down.iter().find(|m| m.0 == line).map(|m| m.1.clone()).unwrap_or_default();
        assert_eq!(below(1), [at("t.kt", 1)]);
        assert_eq!(below(2), [at("t.kt", 2)]);
        assert_eq!(below(4), [at("i.kt", 2)]);
        assert_eq!(below(5), [at("i.kt", 3)]);
        assert_eq!(marks(&index, "other.kt"), []);
        assert_eq!(supers(&index, "t.kt", 1), Some((SuperOf::Class, vec![at("base.kt", 1)])));
        assert_eq!(supers(&index, "t.kt", 2), Some((SuperOf::Method, vec![at("base.kt", 2)])));
        assert_eq!(supers(&index, "i.kt", 2), Some((SuperOf::Class, vec![at("base.kt", 4)])));
        assert_eq!(supers(&index, "i.kt", 3), Some((SuperOf::Method, vec![at("base.kt", 5)])));
        let _ = std::fs::remove_dir_all(&index.root);
    }

    fn supers(index: &ProjectIndex, path: &str, line: u32) -> Option<(SuperOf, Vec<String>)> {
        super_targets(index, path, "", &declared(index, path), line).map(|(of, targets)| (of, targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect()))
    }

    #[test]
    fn a_supertype_of_the_same_name_is_still_above() {
        let job = "package jobs;\npublic abstract class Job {\n  public interface Factory {\n    Job create();\n  }\n}\n";
        let noop = "package app\nimport jobs.Job\nclass NoOp {\n  class Factory : Job.Factory {\n    override fun create(): Job = TODO()\n  }\n}\n";
        let rows = "package app\nsealed class Row {\n  abstract val id: Id\n  sealed class Id {\n    data object Link : Id()\n  }\n  data object Link : Row() {\n    override val id: Id = Id.Link\n  }\n}\n";
        let index = index_of(&[("jobs/Job.java", Lang::Java, job), ("app/NoOp.kt", Lang::Kotlin, noop), ("app/Row.kt", Lang::Kotlin, rows)]);
        let read = |p: &str| [("jobs/Job.java", job), ("app/NoOp.kt", noop), ("app/Row.kt", rows)].iter().find(|(path, _)| *path == p).map(|(_, t)| t.to_string());
        let up = |path: &str, line: u32| {
            marks_with(&index, path, &declared(&index, path), None, &read)
                .into_iter()
                .filter(|m| m.line == line && !m.kind.goes_down())
                .flat_map(|m| m.targets.into_iter().map(|t| (t.path, t.line)))
                .collect::<Vec<_>>()
        };
        assert_eq!(up("app/NoOp.kt", 4), [("jobs/Job.java".to_owned(), 3)]);
        assert_eq!(up("app/Row.kt", 7), [("app/Row.kt".to_owned(), 2)]);
    }

    #[test]
    fn a_qualified_supertype_past_the_constructor_arguments() {
        let sheet = "package app\nclass Sheet {\n  interface Callback {\n    fun onDone()\n  }\n}\n";
        let screen = "package app\nclass Screen :\n  Base(\n    layoutId = 1\n  ),\n  Sheet.Callback {\n  override fun onDone() = Unit\n  interface Callback {\n    fun onDone()\n  }\n}\n";
        let index = index_of(&[("app/Sheet.kt", Lang::Kotlin, sheet), ("app/Screen.kt", Lang::Kotlin, screen)]);
        let read = |p: &str| Some(if p == "app/Sheet.kt" { sheet } else { screen }.to_string());
        let up: Vec<(String, u32)> = marks_with(&index, "app/Screen.kt", &declared(&index, "app/Screen.kt"), None, &read)
            .into_iter()
            .filter(|m| m.line == 6 && !m.kind.goes_down())
            .flat_map(|m| m.targets.into_iter().map(|t| (t.path, t.line)))
            .collect();
        assert_eq!(up, [("app/Sheet.kt".to_owned(), 3)]);
    }

    #[test]
    fn hierarchies_tell_namesakes_apart() {
        let job = "package app;\npublic class Job {\n  public interface Factory {\n    void create();\n  }\n}\n";
        let view = "package app;\npublic class View {\n  public interface Factory {\n    void create();\n  }\n}\n";
        let a = "package app\nclass A : Job.Factory {\n  override fun create() {}\n}\n";
        let b = "package app\nclass B : View.Factory {\n  override fun create() {}\n}\n";
        let mut index = index_of(&[("app/Job.java", Lang::Java, job), ("app/View.java", Lang::Java, view), ("app/A.kt", Lang::Kotlin, a), ("app/B.kt", Lang::Kotlin, b)]);
        // The headers come from the files.
        let root = std::env::temp_dir().join(format!("junction-hierarchy-{}", std::process::id()));
        std::fs::create_dir_all(root.join("app")).unwrap();
        for (path, text) in [("app/Job.java", job), ("app/View.java", view), ("app/A.kt", a), ("app/B.kt", b)] {
            std::fs::write(root.join(path), text).unwrap();
        }
        index.root = root.clone();

        let renamed: Vec<String> = inheritors(&index, "Factory", "app/View.java").into_iter().map(|t| t.name).collect();
        assert_eq!(renamed, ["B"]);
        let below = |n: &TypeNode| n.children.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        let factory = Some(("app/View.java".to_owned(), 2));
        assert_eq!(below(&type_hierarchy(&index, "Factory", factory.clone(), TypeView::Subtypes)), ["B"]);
        let up = type_hierarchy(&index, "B", None, TypeView::Supertypes);
        assert_eq!(up.children[0].target.as_ref().unwrap().path, "app/View.java");
        let methods = method_hierarchy(&index, "B", None, "create");
        assert_eq!(methods.target.as_ref().unwrap().path, "app/View.java");
        assert_eq!(below(&methods), ["B"]);
        assert_eq!(below(&method_hierarchy(&index, "Factory", factory, "create")), ["B"]);
        // What Ctrl+H means: a use, the declaration, or the class around.
        let at = |path: &str, lang, text: &str, on: &str, name: &str| declaration_at(&index, path, lang, text, text.find(on).unwrap(), name);
        assert_eq!(at("app/B.kt", Lang::Kotlin, b, "Factory {", "Factory"), Some(("app/View.java".to_owned(), 2)));
        assert_eq!(at("app/View.java", Lang::Java, view, "Factory {", "Factory"), Some(("app/View.java".to_owned(), 2)));
        assert_eq!(at("app/View.java", Lang::Java, view, "create", "Factory"), Some(("app/View.java".to_owned(), 2)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn constants_and_private_members_override_nothing() {
        let base = "package app;\npublic class Base {\n  protected static final String TAG = \"b\";\n  private final int size = 1;\n  public static Base create() { return null; }\n}\n";
        let sub = "package app\nopen class Sub : Base() {\n  private val size = 2\n  companion object {\n    val TAG = \"s\"\n    fun create() = Sub()\n  }\n}\n";
        let leaf = "package app\nclass Leaf : Sub() {\n  companion object {\n    val TAG = \"l\"\n  }\n}\n";
        let index = index_of(&[("app/Base.java", Lang::Java, base), ("app/Sub.kt", Lang::Kotlin, sub), ("app/Leaf.kt", Lang::Kotlin, leaf)]);
        let files = [("app/Base.java", base), ("app/Sub.kt", sub), ("app/Leaf.kt", leaf)];
        let read = |p: &str| files.iter().find(|(path, _)| *path == p).map(|(_, t)| t.to_string());
        for (path, _) in files {
            let marked: Vec<String> = marks_with(&index, path, &declared(&index, path), None, &read)
                .into_iter()
                .filter(|m| !matches!(m.name.as_str(), "Base" | "Sub" | "Leaf"))
                .map(|m| m.name)
                .collect();
            assert_eq!(marked, Vec::<String>::new(), "{path}");
        }
    }

    #[test]
    fn overloads_override_by_their_parameter_types() {
        let a = "interface Repo<T> {\n    fun load()\n    fun load(id: Int)\n    fun save(item: T)\n    fun find(name: String)\n}\nopen class Base : Repo<String> {\n    override fun load() {}\n    override fun save(item: String) {}\n    override fun find(name: String) {}\n    open fun find(id: Int) {}\n}\nclass Impl : Base() {\n    override fun load(id: Int) {}\n}\n";
        let j = "class J implements Repo<Integer> {\n    public void load(int id) {}\n    public void find(java.lang.String name) {}\n}\n";
        let index = index_of(&[("A.kt", Lang::Kotlin, a), ("J.java", Lang::Java, j)]);
        let read = |p: &str| Some(if p == "A.kt" { a.to_owned() } else { j.to_owned() });
        let marks: Vec<(u32, MarkKind, Vec<String>)> = marks_with(&index, "A.kt", &declared(&index, "A.kt"), None, &read)
            .into_iter()
            .filter(|m| !m.signature.is_empty() || m.name != "Repo" && m.name != "Base")
            .map(|m| (m.line, m.kind, m.targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect()))
            .collect();
        let at = |line: u32, down: bool| marks.iter().find(|m| m.0 == line && m.1.goes_down() == down).map(|m| m.2.clone()).unwrap_or_default();
        assert_eq!(at(1, true), ["A.kt:7"]);
        assert_eq!(at(2, true), ["A.kt:13", "J.java:1"]);
        assert_eq!(at(3, true), ["A.kt:8"]);
        assert_eq!(at(4, true), ["A.kt:9", "J.java:2"]);
        assert!(at(10, true).is_empty() && at(10, false).is_empty());
        // Impl's load(Int) implements the interface's, not Base's load().
        assert_eq!(at(13, false), ["A.kt:2"]);
        assert!(at(7, true).is_empty());
    }

    #[test]
    fn finds_every_inheritor_for_rename() {
        let index = index_of(&[
            ("TopicsRepository.kt", Lang::Kotlin, "interface TopicsRepository\n"),
            ("Offline.kt", Lang::Kotlin, "open class OfflineFirstTopicsRepository : TopicsRepository\nclass CachedTopicsRepository : OfflineFirstTopicsRepository()\n"),
            ("Fake.java", Lang::Java, "class FakeTopicsRepository implements TopicsRepository {}\n"),
        ]);
        let mut names: Vec<_> = inheritors(&index, "TopicsRepository", "TopicsRepository.kt").into_iter().map(|t| t.name).collect();
        names.sort();
        assert_eq!(names, ["CachedTopicsRepository", "FakeTopicsRepository", "OfflineFirstTopicsRepository"]);
    }

    #[test]
    fn go_to_super_from_members_and_types() {
        let index = index_of(&[
            ("Shape.kt", Lang::Kotlin, "interface Shape {\n    fun area(): Double\n    val name: String\n}\ninterface Named\nopen class Base : Shape, Named {\n    override fun area() = 1.0\n    override val name = \"b\"\n}\n"),
            ("Square.kt", Lang::Kotlin, "class Square : Base() {\n    override fun area(): Double {\n        val x = 2.0\n        return x\n    }\n    fun own() = 1\n}\n"),
        ]);
        // In a function's body: the function it overrides, the nearest one.
        assert_eq!(supers(&index, "Square.kt", 3), Some((SuperOf::Method, vec!["Shape.kt:6".to_owned()])));
        assert_eq!(supers(&index, "Shape.kt", 6), Some((SuperOf::Method, vec!["Shape.kt:1".to_owned()])));
        assert_eq!(supers(&index, "Shape.kt", 7), Some((SuperOf::Property, vec!["Shape.kt:2".to_owned()])));
        // On a type: its supertypes, as listed.
        assert_eq!(supers(&index, "Square.kt", 0), Some((SuperOf::Class, vec!["Shape.kt:5".to_owned()])));
        assert_eq!(supers(&index, "Shape.kt", 5), Some((SuperOf::Class, vec!["Shape.kt:0".to_owned(), "Shape.kt:4".to_owned()])));
        // Nothing above.
        assert_eq!(supers(&index, "Square.kt", 5), Some((SuperOf::Method, vec![])));
        assert_eq!(supers(&index, "Shape.kt", 0), Some((SuperOf::Class, vec![])));
        assert_eq!(SuperOf::Class.title(true), "Choose Super Class or Interface");
        assert_eq!(SuperOf::Class.menu_text(false), "Super Class or Interface");
    }

    #[test]
    fn kotlin_interface_and_overrides() {
        let index = index_of(&[
            ("Shape.kt", Lang::Kotlin, "interface Shape {\n    fun area(): Double\n}\nopen class Base : Shape {\n    override fun area() = 1.0\n}\n"),
            ("Square.kt", Lang::Kotlin, "class Square : Base() {\n    override fun area() = 2.0\n}\n"),
        ]);
        assert_eq!(
            marks(&index, "Shape.kt"),
            [
                (0, MarkKind::Implemented, vec!["Shape.kt:3".to_owned(), "Square.kt:0".to_owned()]),
                (1, MarkKind::Implemented, vec!["Shape.kt:4".to_owned(), "Square.kt:1".to_owned()]),
                (3, MarkKind::Overridden, vec!["Square.kt:0".to_owned()]),
                (4, MarkKind::Overridden, vec!["Square.kt:1".to_owned()]),
                (4, MarkKind::Implementing, vec!["Shape.kt:1".to_owned()]),
            ]
        );
        assert_eq!(marks(&index, "Square.kt"), [(1, MarkKind::Overriding, vec!["Shape.kt:4".to_owned()])]);
    }

    #[test]
    fn imports_pick_the_supertype() {
        // Two classes called Base; each subclass imports one of them.
        let files = [
            ("a/Base.kt", Lang::Kotlin, "package a\n\nopen class Base {\n    open fun run() {}\n}\n"),
            ("b/Base.java", Lang::Java, "package b;\n\npublic class Base {\n    public void run() {}\n}\n"),
            ("c/One.kt", Lang::Kotlin, "package c\n\nimport a.Base\n\nclass One : Base() {\n    override fun run() {}\n}\n"),
            ("c/Two.java", Lang::Java, "package c;\n\nimport b.*;\n\nclass Two extends Base {\n    public void run() {}\n}\n"),
            ("b/Three.java", Lang::Java, "package b;\n\nclass Three extends Base {}\n"),
        ];
        let index = index_of(&files);
        let texts: HashMap<&str, &str> = files.iter().map(|(p, _, t)| (*p, *t)).collect();
        let marks = |path: &str| {
            marks_with(&index, path, &declared(&index, path), None, &|p| texts.get(p).map(|t| t.to_string()))
                .into_iter()
                .map(|m| (m.line, m.targets.iter().map(|t| t.path.clone()).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        };
        assert_eq!(marks("a/Base.kt"), [(2, vec!["c/One.kt".to_owned()]), (3, vec!["c/One.kt".to_owned()])]);
        assert_eq!(marks("b/Base.java"), [(2, vec!["b/Three.java".to_owned(), "c/Two.java".to_owned()]), (3, vec!["c/Two.java".to_owned()])]);
        assert_eq!(marks("c/One.kt"), [(5, vec!["a/Base.kt".to_owned()])]);
        assert_eq!(marks("c/Two.java"), [(5, vec!["b/Base.java".to_owned()])]);

        // `class Factory : Job.Factory`: nested classes of one name.
        let files = [
            ("j/Job.kt", Lang::Kotlin, "package j\n\nabstract class Job {\n    interface Factory\n}\n"),
            ("k/Other.kt", Lang::Kotlin, "package k\n\nclass Other {\n    interface Factory\n}\n"),
            ("w/Work.kt", Lang::Kotlin, "package w\n\nimport j.Job\n\nclass Work : Job() {\n    class Factory : Job.Factory\n}\n"),
        ];
        let index = index_of(&files);
        let texts: HashMap<&str, &str> = files.iter().map(|(p, _, t)| (*p, *t)).collect();
        let marks = |path: &str| {
            marks_with(&index, path, &declared(&index, path), None, &|p| texts.get(p).map(|t| t.to_string())).into_iter().map(|m| (m.line, m.targets.len())).collect::<Vec<_>>()
        };
        assert_eq!(marks("j/Job.kt"), [(2, 1), (3, 1)]);
        assert_eq!(marks("k/Other.kt"), []);
    }

    #[test]
    fn java_swift_cpp_rust() {
        let java = index_of(&[("A.java", Lang::Java, "interface I { void run(); }\nclass A extends java.util.Base<String> implements I, J<X> { public void run() {} }\n")]);
        assert_eq!(java.files["A.java"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["Base", "I", "J"]);
        assert_eq!(marks(&java, "A.java").len(), 3);

        let swift = index_of(&[("a.swift", Lang::Swift, "protocol P { func go() }\nclass A: NSObject, P {\n    func go() {}\n}\n")]);
        assert_eq!(swift.files["a.swift"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["NSObject", "P"]);
        assert_eq!(marks(&swift, "a.swift").iter().map(|m| m.1).collect::<Vec<_>>(), [MarkKind::Implemented, MarkKind::Implemented, MarkKind::Implementing]);

        let cpp = index_of(&[("a.h", Lang::Cpp, "class B { public: virtual void f() = 0; };\nclass A : public B, private ns::C<int> { public: void f() override; };\n")]);
        assert_eq!(cpp.files["a.h"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["B", "C"]);

        let rust = index_of(&[("a.rs", Lang::Rust, "trait Shape { fn area(&self) -> f64; }\nstruct Sq;\nimpl Shape for Sq {\n    fn area(&self) -> f64 { 1.0 }\n}\n")]);
        assert_eq!(
            marks(&rust, "a.rs"),
            [
                (0, MarkKind::Implemented, vec!["a.rs:3".to_owned()]),
                (0, MarkKind::Implemented, vec!["a.rs:3".to_owned()]),
                (3, MarkKind::Implementing, vec!["a.rs:0".to_owned()]),
            ]
        );
    }

    #[test]
    fn dart_ts_python_objc() {
        let dart = index_of(&[("a.dart", Lang::Dart, "abstract class I { void m(); }\nclass A extends B with M implements I, J<T> { void m() {} }\n")]);
        assert_eq!(dart.files["a.dart"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["B", "M", "I", "J"]);
        let ts = index_of(&[("a.ts", Lang::TypeScript, "class A extends B<T> implements I { m() {} }\ninterface I extends K, L { m(): void }\n")]);
        assert_eq!(ts.files["a.ts"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["B", "I"]);
        assert_eq!(ts.files["a.ts"].symbols.iter().find(|s| s.name == "I").unwrap().supers, ["K", "L"]);
        let py = index_of(&[("a.py", Lang::Python, "class A(B, mod.C):\n    def m(self): pass\n")]);
        assert_eq!(py.files["a.py"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["B", "C"]);
        let objc = index_of(&[("a.m", Lang::ObjC, "@interface A : NSObject <P, Q>\n@end\n@protocol P <R>\n@end\n")]);
        assert_eq!(objc.files["a.m"].symbols.iter().find(|s| s.name == "A").unwrap().supers, ["NSObject", "P", "Q"]);
        assert_eq!(objc.files["a.m"].symbols.iter().find(|s| s.name == "P").unwrap().supers, ["R"]);
    }

    #[test]
    fn type_hierarchy_views() {
        let index = index_of(&[
            ("Shape.kt", Lang::Kotlin, "interface Shape\nopen class Base : Shape\nopen class Square : Base(), Comparable<Square>\nclass Tile : Square()\nclass Disc : Base()\n"),
        ]);
        fn show(n: &TypeNode, depth: usize, out: &mut Vec<String>) {
            out.push(format!("{}{}{}", "  ".repeat(depth), n.name, if n.target.is_some() { "" } else { "?" }));
            for c in &n.children {
                show(c, depth + 1, out);
            }
        }
        let lines = |view| {
            let mut out = Vec::new();
            show(&type_hierarchy(&index, "Square", None, view), 0, &mut out);
            out
        };
        assert_eq!(lines(TypeView::Type), ["Any?", "  Base", "    Square", "      Tile"]);
        assert_eq!(lines(TypeView::Supertypes), ["Square", "  Base", "    Shape", "  Comparable?"]);
        assert_eq!(lines(TypeView::Subtypes), ["Square", "  Tile"]);
        let mut out = Vec::new();
        show(&type_hierarchy(&index, "Shape", None, TypeView::Type), 0, &mut out);
        assert_eq!(out, ["Shape", "  Base", "    Disc", "    Square", "      Tile"]);
    }

    #[test]
    fn method_hierarchy_marks() {
        let index = index_of(&[(
            "Shape.kt",
            Lang::Kotlin,
            "interface Shape {\n    fun area(): Double\n}\nabstract class Base : Shape\nopen class Square : Base() {\n    override fun area() = 1.0\n}\nclass Tile : Square()\nclass Disc : Base()\n",
        )]);
        fn show(n: &TypeNode, out: &mut Vec<String>) {
            let mark = match n.method {
                Some((MethodMark::Defined, _)) => "+",
                Some((MethodMark::Inherited, _)) => "-",
                Some((MethodMark::ShouldDefine, _)) => "!",
                None => "?",
            };
            out.push(format!("{mark}{}", n.name));
            n.children.iter().for_each(|c| show(c, out));
        }
        let mut out = Vec::new();
        show(&method_hierarchy(&index, "Square", None, "area"), &mut out);
        assert_eq!(out, ["+Shape", "-Base", "!Disc", "+Square", "-Tile"]);
    }
}

