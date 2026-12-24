//! Which nested class a simple name means where it is written: the
//! `Builder` that `Dialog.Builder`'s methods return is that one, not the
//! others a project and its libraries have. Types are strings here, so a
//! nested class is told by its path: `Builder` → `Dialog.Builder`.

use super::java_interop::is_kotlin_own;
use super::lang::Lang;
use super::nav::{in_jvm_package, is_word_char, owned_by};
use super::store::{FileEntry, ProjectIndex};
use super::symbols::Symbol;
use crate::domain::imports;

/// Where a type is written.
pub(super) struct Place<'p> {
    /// None for the file being typed.
    pub path: Option<&'p str>,
    pub text: &'p str,
    pub symbols: &'p [Symbol],
    pub around: Vec<Around>,
}

/// A class around a place.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Around {
    /// One the file declares: `Dialog.Builder`.
    Declared(String),
    /// What an anonymous one extends.
    Extending(String),
}

/// The declared classes `container` and those it is in, innermost first.
pub(super) fn chain(container: Option<&str>) -> Vec<Around> {
    let mut out = Vec::new();
    let mut at = container.filter(|c| !c.is_empty());
    while let Some(class) = at {
        out.push(Around::Declared(class.to_owned()));
        at = class.rsplit_once('.').map(|(outer, _)| outer);
    }
    out
}

/// Leaves, of the classes a Java file may mean by `class`, those it can: a
/// nested one is named with its class ([`qualified`]), and `List` isn't
/// Kotlin's.
pub fn named_by_java(class: &str, found: &mut Vec<(&str, &FileEntry, &Symbol)>) {
    if !class.contains('.') && found.iter().any(|f| f.2.container.is_none()) {
        found.retain(|f| f.2.container.is_none());
    }
    if found.iter().any(|f| !is_kotlin_own(f.0)) {
        found.retain(|f| !is_kotlin_own(f.0));
    }
}

/// Whether any class has a nested one called `name`.
pub(super) fn any(index: &ProjectIndex, own: &[Symbol], name: &str) -> bool {
    containers(index, own, name).next().is_some()
}

/// The classes that have a nested one called `name`.
fn containers<'a>(index: &'a ProjectIndex, own: &'a [Symbol], name: &'a str) -> impl Iterator<Item = &'a str> {
    let nested = |s: &'a Symbol| if s.kind.is_type() { s.container.as_deref() } else { None };
    let indexed = index.symbols_named(name).filter(|(_, e, _)| matches!(e.lang, Lang::Java | Lang::Kotlin)).filter_map(move |(_, _, s)| nested(s));
    own.iter().filter(move |s| s.name == name).filter_map(nested).chain(indexed)
}

/// The class whose nested one `name` means at `place`; None for one that
/// isn't nested, or can't be told. `above` gives a class and its
/// supertypes.
pub(super) fn outer(index: &ProjectIndex, place: &Place, name: &str, above: &dyn Fn(&str) -> Vec<String>) -> Option<String> {
    let own: &[Symbol] = if place.path.is_none() { place.symbols } else { &[] };
    let known: Vec<&str> = containers(index, own, name).collect();
    if known.is_empty() {
        return None;
    }
    let of = |class: &str| known.iter().find(|c| owned_by(Some(c), class)).map(|c| (*c).to_owned());
    // As the language has it: a class around, its nested ones, what it
    // inherits; then the next one out.
    for around in &place.around {
        let (class, inherited) = match around {
            Around::Declared(class) => {
                let (outer, last) = class.rsplit_once('.').map_or((None, class.as_str()), |(outer, last)| (Some(outer), last));
                if last == name {
                    return outer.map(str::to_owned);
                }
                if place.symbols.iter().any(|s| s.kind.is_type() && s.name == name && s.container.as_deref() == Some(class)) {
                    return Some(class.clone());
                }
                (class, 1)
            }
            Around::Extending(class) => (class, 0),
        };
        let found = above(class).iter().skip(inherited).map(|t| t.split('<').next().unwrap_or(t)).filter(|t| *t != "Object").find_map(of);
        if found.is_some() {
            return found;
        }
    }
    if place.symbols.iter().any(|s| s.kind.is_type() && s.name == name && s.container.is_none()) {
        return None;
    }
    let header = imports::header(place.text);
    if let Some((_, qualified)) = header.imports.iter().find(|(n, _)| n == name) {
        return class_path(qualified).rsplit_once('.').map(|(outer, _)| outer.to_owned());
    }
    let package = header.package.replace('.', "/");
    if index.symbols_named(name).any(|(path, _, s)| s.kind.is_type() && s.container.is_none() && in_jvm_package(path, &package)) {
        return None;
    }
    header.wildcards.iter().map(|w| class_path(w)).filter(|c| !c.is_empty()).find_map(of)
}

/// `a.b.Dialog.Builder` → `Dialog.Builder`.
pub(super) fn class_path(qualified: &str) -> &str {
    let mut rest = qualified;
    while rest.starts_with(|c: char| c.is_ascii_lowercase()) {
        rest = rest.split_once('.').map_or("", |(_, rest)| rest);
    }
    rest
}

/// `ty` with the paths of the nested classes it names, by the class each
/// is in: `List<Entry>` → `List<Dialog.Entry>`.
pub(super) fn qualified(ty: &str, outer: &dyn Fn(&str) -> Option<String>) -> String {
    each_class(ty, |path, out| {
        let head = path.split('.').next().unwrap_or(path);
        if let Some(outer) = outer(head) {
            out.push_str(&outer);
            out.push('.');
        }
        out.push_str(path);
    })
}

/// `ty` as it is written where `outer` tells what a name means:
/// `Dialog.Entry` is `Entry` in `Dialog`.
pub(super) fn shortened(ty: &str, outer: &dyn Fn(&str) -> Option<String>) -> String {
    each_class(ty, |path, out| {
        let mut at = path.len();
        while let Some(dot) = path[..at].rfind('.') {
            let (class, rest) = (&path[..dot], &path[dot + 1..]);
            if outer(rest.split('.').next().unwrap_or(rest)).is_some_and(|o| owned_by(Some(&o), class)) {
                return out.push_str(rest);
            }
            at = dot;
        }
        out.push_str(path);
    })
}

/// `ty` as it is shown, a nested class by its own name alone (IntelliJ's
/// presentable text): `Set<Map.Entry<K, V>>` → `Set<Entry<K, V>>`.
pub fn presentable(ty: &str) -> String {
    // Not a package on its own, ` (a.b)`, nor a constant, `Level.APP`.
    let is_class = |name: &&str| name.starts_with(char::is_uppercase) && name.contains(char::is_lowercase);
    each_class(ty, |path, out| out.push_str(path.rsplit('.').next().filter(is_class).unwrap_or(path)))
}

/// Rewrites each dotted name in `ty`.
fn each_class(ty: &str, mut write: impl FnMut(&str, &mut String)) -> String {
    let mut out = String::with_capacity(ty.len() + 16);
    let mut rest = ty;
    while let Some(c) = rest.chars().next() {
        if !is_word_char(c) {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let end = rest.find(|c: char| !is_word_char(c) && c != '.').unwrap_or(rest.len());
        // `T...`.
        let path = rest[..end].trim_end_matches('.');
        write(path, &mut out);
        rest = &rest[path.len()..];
        let dots = rest.len() - rest.trim_start_matches('.').len();
        out.push_str(&rest[..dots]);
        rest = &rest[dots..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_the_classes_of_a_type() {
        let outer = |name: &str| match name {
            "Entry" | "Builder" => Some("Dialog".to_owned()),
            "Action" => Some("Notice.Compat".to_owned()),
            _ => None,
        };
        for (written, path) in [("List<Entry>", "List<Dialog.Entry>"), ("Action.Builder[]", "Notice.Compat.Action.Builder[]"), ("Map<String, Builder>...", "Map<String, Dialog.Builder>..."), ("Map.Entry<K, V>", "Map.Entry<K, V>"), ("int", "int")] {
            assert_eq!(qualified(written, &outer), path);
            assert_eq!(shortened(path, &outer), written);
        }
        assert_eq!(shortened("Request.Entry", &outer), "Request.Entry");
        assert_eq!(presentable("Set<java.util.Map.Entry<K, V>> all"), "Set<Entry<K, V>> all");
        assert_eq!(presentable("(String... more) (com.app)"), "(String... more) (com.app)");
        assert_eq!(presentable("Level value() default Level.APP"), "Level value() default Level.APP");
        assert_eq!(class_path("a.b.Dialog.Builder"), "Dialog.Builder");
        assert_eq!(class_path("a.b"), "");
    }
}
