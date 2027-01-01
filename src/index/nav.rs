//! Navigation over the built-in index: Go to Declaration and Find Usages.
//! Language servers answer first when available (see `lsp`); this is the
//! fallback and the cross-language part no single server knows.

use super::symbols::NodeAt;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::bridge::Role;
use crate::domain::completion::Reference;
use super::lang::Lang;
use super::store::ProjectIndex;
use super::{nested_types, super_types};
use super::symbols::{Symbol, SymbolKind};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    /// Relative to the project root.
    pub path: String,
    /// 0-based line and UTF-16 column.
    pub line: u32,
    pub col: u32,
    pub name: String,
    /// "method · Kotlin", "JNI", …
    pub label: String,
    pub container: Option<String>,
}

pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The identifier around a byte offset, and its byte range.
pub fn word_at(text: &str, offset: usize) -> Option<(String, std::ops::Range<usize>)> {
    let offset = offset.min(text.len());
    let mut start = offset;
    while start > 0 {
        let prev = text[..start].chars().next_back()?;
        if !is_word_char(prev) {
            break;
        }
        start -= prev.len_utf8();
    }
    let mut end = offset;
    while end < text.len() {
        let next = text[end..].chars().next()?;
        if !is_word_char(next) {
            break;
        }
        end += next.len_utf8();
    }
    (start < end && !text[start..end].chars().next()?.is_ascii_digit()).then(|| (text[start..end].to_owned(), start..end))
}

/// [word_at] in a file of this language: in Kotlin, a name in backticks
/// (`` `loads the user` ``) is one, whatever is in it; the range is inside
/// the backticks.
pub fn name_at(lang: impl Into<Option<Lang>>, text: &str, offset: usize) -> Option<(String, std::ops::Range<usize>)> {
    let kotlin = lang.into() == Some(Lang::Kotlin);
    let quoted = kotlin.then(|| quoted_at(text, offset)).flatten();
    let found = quoted.map(|range| (text[range.clone()].to_owned(), range)).or_else(|| word_at(text, offset));
    let (word, range) = found?;
    if !kotlin || !word.contains('$') {
        return Some((word, range));
    }
    // `"$first$last"`: the name in a template.
    let at = (offset + usize::from(text[offset..].starts_with('$'))).clamp(range.start, range.end) - range.start;
    let start = word[..at].rfind('$').map_or(0, |i| i + 1);
    let end = word[at..].find('$').map_or(word.len(), |i| at + i);
    (start < end).then(|| (word[start..end].to_owned(), range.start + start..range.start + end))
}

/// The Kotlin name in backticks that `offset` is in, or at one of the
/// backticks of, without them; not in a comment or string.
fn quoted_at(text: &str, offset: usize) -> Option<std::ops::Range<usize>> {
    let offset = offset.min(text.len());
    let line = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
    let mut ticks = text[line..end].match_indices('`').map(|(i, _)| line + i);
    let (open, close) = std::iter::from_fn(|| Some((ticks.next()?, ticks.next()?))).find(|&(open, close)| open <= offset && offset <= close + 1)?;
    let before = &text[line..open];
    let prose = before.contains("//") || before.trim_start().starts_with(['*']) || before.contains("/*") || before.matches('"').count() % 2 == 1;
    // Markdown in a raw string: "`${path.get()}`". The JVM takes no name with
    // these characters, and one doesn't start with a `$`.
    let name = &text[open + 1..close];
    let markdown = name.starts_with('$') || name.contains("${") || name.contains(['.', ';', '/', '[', ']', '<', '>', ':', '\\']);
    (!prose && !name.is_empty() && !markdown).then_some(open + 1..close)
}

/// Whether `at` is right after the backtick that opens a Kotlin name.
fn after_open_quote(text: &str, at: usize) -> bool {
    text[..at].ends_with('`') && {
        let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
        text[line..at].matches('`').count() % 2 == 1
    }
}

/// Past the backtick that closes the name ending at `end`, if one does.
pub(super) fn after_name(text: &str, end: usize) -> usize {
    if text[end..].starts_with('`') { end + 1 } else { end }
}

/// Where the name that starts at `at`, right after a backtick or not, ends.
pub(super) fn name_end(text: &str, at: usize) -> usize {
    let quoted = after_open_quote(text, at).then(|| text[at..].find(['`', '\n'])).flatten();
    at + quoted.or_else(|| text[at..].find(|c: char| !is_word_char(c))).unwrap_or(text.len() - at)
}

/// (0-based line, UTF-16 column) of a byte offset.
pub fn position(text: &str, offset: usize) -> (u32, u32) {
    let before = &text[..offset.min(text.len())];
    // Counted in bytes, many at a time: asked for every name a file colors.
    let newlines = |chunk: &[u8]| usize::from(chunk.iter().map(|&b| u8::from(b == b'\n')).sum::<u8>());
    let line = before.as_bytes().chunks(255).map(newlines).sum::<usize>() as u32;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[line_start..].encode_utf16().count() as u32)
}

pub fn symbol_target(path: &str, lang: Lang, s: &super::symbols::Symbol) -> Target {
    Target {
        path: path.to_owned(),
        line: s.line,
        col: s.col,
        name: s.name.clone(),
        label: format!("{} · {}", s.kind.label(), lang.name()),
        container: s.container.clone(),
    }
}

/// The other side of a bridge site at `offset` (JNI, C ABI, FFI, Swift /
/// Objective-C), or nothing when the identifier there isn't one.
pub fn bridge_definitions(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Vec<Target> {
    let lang = index.files.get(path).map(|e| e.lang);
    let Some((word, range)) = name_at(lang, text, offset) else { return Vec::new() };
    let (line, col) = position(text, range.start);
    let entry = index.files.get(path);
    if let Some(entry) = entry {
        let sites: Vec<_> = entry.bridges.iter().filter(|b| b.line == line && b.col == col && b.name == word).collect();
        let mut out = Vec::new();
        for site in &sites {
            let want = match site.role {
                Role::Import => Role::Export,
                Role::Export => Role::Import,
            };
            for (other_path, other_entry, other) in index.bridges_keyed(&site.key) {
                if other.role != want || (other_path == path && other.line == line) {
                    continue;
                }
                // A RegisterNatives entry stands for its C function.
                if let Some(via) = &other.via {
                    if let Some(s) = other_entry.symbols.iter().find(|s| &s.name == via && !s.decl) {
                        out.push(symbol_target(other_path, other_entry.lang, s));
                        continue;
                    }
                }
                out.push(Target {
                    path: other_path.to_owned(),
                    line: other.line,
                    col: other.col,
                    name: other.name.clone(),
                    label: format!("{} · {}", other.label(), other_entry.lang.name()),
                    container: None,
                });
            }
        }
        return dedup(out);
    }
    Vec::new()

}

/// Go to Declaration for the identifier at `offset` in `path`.
pub fn definitions(index: &ProjectIndex, path: &str, lang: Lang, text: &str, offset: usize) -> Vec<Target> {
    let found = definitions_until(index, path, lang, text, offset, &mut |_| false);
    // `with(binding) { titleText }`: a view's name, when nothing declares it.
    if found.is_empty() && matches!(lang, Lang::Java | Lang::Kotlin) {
        return super::view_binding::at(index, path, text, offset, true).into_iter().map(|(_, t)| t).collect();
    }
    found
}

/// [`definitions`], without choosing between overloads when what is left
/// before that is `enough`: which one is called takes the types of the
/// arguments.
pub(super) fn definitions_until(index: &ProjectIndex, path: &str, lang: Lang, text: &str, offset: usize, enough: &mut dyn FnMut(&[&Target]) -> bool) -> Vec<Target> {
    let Some((word, range)) = name_at(lang, text, offset) else { return Vec::new() };
    if lang == Lang::Kotlin && crate::domain::rename::is_kotlin_keyword(&word) && !after_open_quote(text, range.start) {
        return Vec::new();
    }
    let (line, col) = position(text, range.start);

    // 1. A bridge site: jump to the other side.
    let bridged = bridge_definitions(index, path, text, offset);
    if !bridged.is_empty() {
        return bridged;
    }
    let jvm = matches!(lang, Lang::Java | Lang::Kotlin);
    if jvm && let Some((_, found)) = super::doc_links::at(index, path, lang, text, offset) {
        return found;
    }
    if jvm && (super::java_interop::is_prose(text, lang, offset) || lang == Lang::Kotlin && super::java_interop::is_modifier(text, &range)) {
        return Vec::new();
    }
    // `binding.titleText`, `ActivityMainBinding`: generated from a layout.
    if jvm {
        let views = super::view_binding::at(index, path, text, range.start, false);
        if !views.is_empty() {
            return views.into_iter().map(|(_, t)| t).collect();
        }
    }
    if lang == Lang::Kotlin {
        let aliased = aliased_import(index, text, &word, range.start);
        if !aliased.is_empty() {
            return aliased;
        }
    }

    // `f(x = 1)`: f's parameter, not another `x`.
    if lang == Lang::Kotlin && let Some(found) = super::special::named_argument(index, path, text, range.start) {
        return found;
    }

    // 2. Symbols with this name in the languages this one can see.
    let family = lang.family();
    let mut candidates: Vec<(i32, Target)> = Vec::new();
    // Kinds of the candidates, by position: (type, constructor).
    let mut kinds: Vec<(bool, bool)> = Vec::new();
    let mut on_definition = false;
    let facts = super::file_facts::of(lang, text);
    let included = matches!(lang, Lang::C | Lang::Cpp | Lang::ObjC).then(|| included_hints(index, facts.hints().to_vec()));
    let hints = included.as_deref().unwrap_or(facts.hints());
    // `x.name`: the type of `x` picks among same-named members.
    let as_type = used_as_type(lang, text, range.start, range.end);
    let call = text[after_name(text, range.end)..].trim_start().starts_with('(');
    // The receiver's type and its supertypes, nearest first.
    let infix = (lang == Lang::Kotlin && !as_type).then(|| super::overloads::infix(text, &range)).flatten();
    let on_left = infix.and_then(|(left, _)| super::kotlin_types::type_ending(index, text, left)).map(|ty| super::kotlin_types::class_name(&ty));
    // `(a + b).toLong()`, `names[0].length`.
    let unnamed = || {
        let value = lang == Lang::Kotlin && text[..code_before(text, range.start)].ends_with('.') && qualifier(text, range.start).is_none();
        value.then(|| super::kotlin_types::receiver_type(index, text, range.start)).flatten().map(|ty| super::kotlin_types::class_name(&ty))
    };
    // `import a.b.Name` is a path of packages and classes, never a value:
    // no type to work out.
    let imported = jvm.then(|| import_qualifier(text, range.start)).flatten();
    let typed = || match imported {
        // A companion's members are indexed as its class's.
        Some(qualifier) => qualifier.strip_suffix(".Companion").unwrap_or(qualifier).rsplit('.').next().filter(|class| class.starts_with(char::is_uppercase)).map(str::to_owned),
        None => on_left.or_else(|| receiver_type(index, lang, text, range.start, 0)).or_else(unnamed),
    };
    let mut receivers: Vec<String> = match typed() {
        Some(receiver) => with_supers(index, receiver),
        None if imported.is_some() => Vec::new(),
        None => match qualifier(text, range.start) {
            // `this.x`, `super.x`, `self.x`; `this` in `x.apply { … }` is `x`.
            Some((q, at)) if q.chars().all(is_word_char) && range.start - at <= q.len() + 3 => match (q == "this" && lang == Lang::Kotlin).then(|| super::implicit_receivers::at(index, lang, text, at).into_iter().next()).flatten().filter(|r| !r.class) {
                Some(receiver) => super::implicit_receivers::chain(index, &receiver.ty),
                None => super::special::receivers(index, lang, text, &q, at),
            },
            Some(_) => Vec::new(),
            // An unqualified member call or property: `this` is implied
            // (a member shadows a top-level declaration of its name), the
            // receiver of the innermost lambda first.
            None if !as_type && word.starts_with(|c: char| c.is_lowercase()) => super::implicit_receivers::classes(index, lang, text, range.start),
            None => Vec::new(),
        },
    };
    // `load()`, `this.load()`: what the class around it, anonymous too, has.
    let before = &text[..code_before(text, range.start)];
    let accessed = before.ends_with('.') || before.ends_with("::");
    let implied = !accessed || qualifier(text, range.start).is_some_and(|(q, at)| q == "this" && !text[..code_before(text, at)].ends_with('.'));
    // `Any?` has extensions of these names.
    let mut nullable = false;
    if lang == Lang::Kotlin && accessed && !receivers.is_empty() && matches!(word.as_str(), "equals" | "hashCode" | "toString") {
        let end = before.trim_end_matches(['.', '?', '!', ':']).len();
        match super::kotlin_types::type_ending(index, text, end) {
            Some(ty) if ty.ends_with('?') && !before.ends_with("?.") => {
                receivers.clear();
                nullable = word != "equals";
            }
            None if !before.ends_with("?.") => {}
            _ => receivers.push("Any".into()),
        }
    }
    // `topic.copy(…)`, which the compiler writes: the data class.
    if lang == Lang::Kotlin
        && word == "copy"
        && call
        && let Some(class) = receivers.iter().find_map(|ty| super::data_class::of(index, ty))
    {
        return vec![symbol_target(class.path, lang, class.symbol)];
    }
    let usage = super::java_interop::Use::new(index, lang, text, &range, &receivers);
    for (p, e, s) in index.symbols_named(&word) {
        if !family.contains(&e.lang) || jvm && p != path && s.container.is_none() && e.is_local(s) {
            continue;
        }
        if nullable && s.container.is_some() {
            continue;
        }
        if p == path && s.line == line && s.col == col {
            on_definition = true;
            continue;
        }
        let mut score = 0;
        if p == path {
            score += 100;
        } else if !ProjectIndex::is_external(p) {
            score += PROJECT;
        } else {
            // A library symbol: the file's imports and the types it
            // mentions decide, since the index knows no types.
            if hinted(p, hints, jvm) {
                score += IMPORTED;
            }
            if s.container.as_deref().and_then(|c| c.rsplit('.').next()).is_some_and(|c| facts.mentions(c)) {
                score += 25;
            }
        }
        // Java reaches a companion's `@JvmStatic` members by the class's name.
        let companion = |r: &str| lang == Lang::Java && e.lang == Lang::Kotlin && s.container.as_deref().and_then(|c| c.strip_suffix(".Companion")).is_some_and(|c| owned_by(Some(c), r));
        // A member of an anonymous class is one inside that class only.
        let holder = if jvm { e.holding_member(s) } else { None };
        let here = holder.is_some_and(|m| implied && p == path && m.line <= line && line <= m.end_line);
        if here && !receivers.is_empty() {
            score += RECEIVER * 201;
        } else if lang == Lang::Kotlin && e.lang == Lang::Java && !receivers.is_empty() && s.container.is_some() && !s.kind.is_type() && super::java_interop::is_private(index, p, s) {
            continue;
        } else if let Some(depth) = receivers.iter().position(|r| owned_by(s.container.as_deref(), r) || companion(r)).filter(|_| holder.is_none()) {
            score += RECEIVER * (200 - depth.min(199) as i32);
        } else if jvm && ProjectIndex::is_external(p) && (holder.is_some() && p != path || !usage.reaches(p, e, s)) {
            continue;
        }
        if as_type && s.kind.is_type() {
            score += 15;
        }
        if e.lang == lang {
            score += 40;
        }
        if !s.decl {
            score += 20;
        }
        score += shared_prefix(p, path) as i32;
        kinds.push((s.kind.is_type(), s.kind == super::symbols::SymbolKind::Constructor));
        candidates.push((score, symbol_target(p, e.lang, s)));
    }
    // `context.resources`: Java's `getResources()`.
    if lang == Lang::Kotlin && !call && !as_type && !receivers.is_empty() && (word.starts_with("is") || !candidates.iter().any(|(score, _)| *score >= RECEIVER)) {
        let accessors = java_accessors(index, text, &word, range.end, &receivers);
        if !accessors.is_empty() {
            return accessors;
        }
    }
    // The JDK's `String` and Kotlin's are both in the libraries.
    if jvm && !receivers.is_empty() {
        let members: Vec<&Target> = candidates.iter().filter(|(score, _)| *score >= RECEIVER).map(|(_, t)| t).collect();
        let dropped = super::java_interop::foreign(index, lang, &receivers, &word, &members);
        if !dropped.is_empty() {
            let mut stays = candidates.iter().map(|(_, t)| !dropped.contains(t)).collect::<Vec<_>>().into_iter();
            kinds.retain(|_| stays.next().unwrap_or(true));
            candidates.retain(|(_, t)| !dropped.contains(t));
        }
    }
    // `list.add(…)` is a member of that type only: none of another class's,
    // also when the type's own class isn't on this machine.
    if lang == Lang::Java && !receivers.is_empty() && accessed && !candidates.iter().any(|(score, _)| *score >= RECEIVER) {
        // `UtilsKt.format(…)`: a Kotlin file's functions.
        let class = receivers[0].rsplit('.').next().unwrap_or_default();
        let keep: Vec<bool> = candidates.iter().zip(&kinds).map(|((_, t), kind)| kind.0 || t.container.is_none() && is_facade(index, &t.path, class)).collect();
        let mut kept = keep.iter();
        candidates.retain(|_| *kept.next().unwrap_or(&true));
        let mut kept = keep.iter();
        kinds.retain(|_| *kept.next().unwrap_or(&true));
        if candidates.is_empty() {
            return super::java_types::accessed(index, path, text, range.start, &word);
        }
    }
    // On a definition, IntelliJ shows its other declarations (header ↔
    // source); a C definition with a counterpart elsewhere goes there.
    if candidates.is_empty() && on_definition {
        return Vec::new();
    }
    // Only prototypes here: the implementation may live across the C ABI
    // (Rust #[no_mangle], Swift @_cdecl, Go //export…).
    if !candidates.is_empty() {
        let all_decls = index.symbols_named(&word).filter(|(_, e, _)| family.contains(&e.lang)).all(|(_, _, s)| s.decl);
        if all_decls {
            let exports: Vec<Target> = index
                .bridges_keyed(&format!("c:{word}"))
                .filter(|(_, _, b)| b.role == Role::Export)
                .map(|(p, e, b)| Target { path: p.to_owned(), line: b.line, col: b.col, name: b.name.clone(), label: format!("{} · {}", b.label(), e.lang.name()), container: None })
                .collect();
            if !exports.is_empty() {
                return dedup(exports);
            }
        }
    }
    // A type position names the type, not its constructors; outside a call
    // a class's constructors stand for the class too.
    if kinds.iter().any(|k| k.0) && (as_type || !call) {
        let mut keep = kinds.iter().map(|k| if as_type { k.0 } else { !k.1 });
        candidates.retain(|_| keep.next().unwrap_or(true));
    } else if call && lang == Lang::Java && kinds.iter().any(|k| k.1) && text[..range.start].trim_end().strip_suffix("new").is_some_and(|b| !b.ends_with(is_word_char)) {
        // `new A(…)` calls a constructor: go there, as IntelliJ does.
        let mut keep = kinds.iter().map(|k| k.1);
        candidates.retain(|_| keep.next().unwrap_or(true));
    }
    // Java calls a method with parentheses: `this.name = name` is the field,
    // not the builder's `name(…)`.
    if lang == Lang::Java && !call && !before.ends_with("::") && !text[..range.start].rsplit('\n').next().unwrap_or_default().trim_start().starts_with("import ") {
        let method = |t: &Target| index.file(&t.path).and_then(|e| e.symbols.iter().find(|s| s.line == t.line && s.col == t.col)).is_some_and(|s| s.kind == super::symbols::SymbolKind::Method);
        if candidates.iter().any(|(_, t)| !method(t)) {
            candidates.retain(|(_, t)| !method(t));
        }
    }
    // What the file's module and source set can't see (another module's
    // class of the same name, a test's helper) counts only when nothing
    // visible does.
    let visible: Vec<bool> = candidates.iter().map(|(_, t)| index.modules.visible(path, &t.path)).collect();
    if visible.contains(&true) {
        let mut visible = visible.into_iter();
        candidates.retain(|_| visible.next().unwrap_or(true));
    }
    // `import a.b.Name`: the import names the package.
    if jvm {
        if let Some(package) = imported_package(text, range.start, &word) {
            let dir = format!("/{package}/");
            let in_package = |t: &Target| format!("/{}", t.path.replace('\\', "/")).contains(&dir);
            if candidates.iter().any(|(_, t)| in_package(t)) {
                candidates.retain(|(_, t)| in_package(t));
                // Not a member of a class there.
                if candidates.iter().any(|(_, t)| t.container.is_none()) {
                    candidates.retain(|(_, t)| t.container.is_none());
                }
            } else {
                // An object's member, or a class in one; a companion's are
                // its class's.
                let holder = package.strip_suffix("/Companion").unwrap_or(&package).rsplit('/').next();
                candidates.retain(|(_, t)| t.container.as_deref().is_none_or(|c| c.strip_suffix(".Companion").unwrap_or(c).rsplit(['.', ':']).next() == holder));
            }
        } else {
            // A class name elsewhere, as the compiler resolves it: a
            // qualified `p.Name`, a single-type import, the file's own
            // package, then `import p.*`.
            let type_like = |t: &Target| index.file(&t.path).and_then(|e| e.symbols.iter().find(|s| s.line == t.line && s.col == t.col)).is_some_and(|s| s.kind.is_type() || s.kind == super::symbols::SymbolKind::Constructor);
            for packages in jvm_type_scopes(lang, text, range.start, &word) {
                let inside = |t: &Target| packages.iter().any(|p| in_jvm_package(&t.path, p));
                if candidates.iter().any(|(_, t)| type_like(t) && inside(t)) {
                    candidates.retain(|(_, t)| !type_like(t) || inside(t));
                    break;
                }
            }
        }
    }
    // Alone, a name reaches neither another file's private declarations
    // nor, where the file imports it, a member of a class the place isn't in.
    if jvm && !accessed && qualifier(text, range.start).is_none() {
        candidates.retain(|(_, t)| t.path == path || !super::overloads::private_in_its_file(index, t));
        let imports = &facts.header().imports;
        if imports.iter().any(|(name, _)| *name == word) {
            // `Text` that the file imports from a library not on this machine
            // isn't another package's `Text`.
            candidates.retain(|(_, t)| !super::overloads::imported_from_elsewhere(index, imports, &word, path, t));
            let members = |(score, t): &(i32, Target)| *score < RECEIVER && t.container.is_some();
            if candidates.iter().any(members) {
                let scope = super::implicit_receivers::classes(index, lang, text, range.start);
                candidates.retain(|found| !members(found) || super::overloads::in_scope(index, imports, &word, &scope, &found.1));
            }
        }
    }
    // `Call.Factory` where `Call` is a library's that isn't on this machine:
    // not another class's `Factory`. (Java also imports what no source
    // declares, a Kotlin file's `UtilsKt`.)
    if lang == Lang::Kotlin
        && let Some((class, at)) = qualifier(text, range.start)
        && class.starts_with(char::is_uppercase)
        && class.chars().all(is_word_char)
        && !text[..code_before(text, at)].ends_with('.')
        && !candidates.is_empty()
        && super::overloads::of_missing_library(index, &facts.header().imports, &class)
    {
        let extension = |t: &Target| index.file(&t.path).is_some_and(|e| e.symbols.iter().any(|s| (s.line, s.col) == (t.line, t.col) && s.detail.as_deref().is_some_and(|d| d.split(' ').any(|w| w == "extension"))));
        candidates.retain(|(_, t)| extension(t));
    }
    // The overload a Kotlin or Java call means.
    let mut seen = false;
    let left: Vec<&Target> = candidates.iter().filter(|(score, _)| *score >= RECEIVER).map(|(_, target)| target).collect();
    let left = if left.is_empty() { candidates.iter().map(|(_, target)| target).collect() } else { left };
    if candidates.len() > 1 && enough(&left) {
        return left.into_iter().cloned().collect();
    }
    if candidates.len() > 1 && jvm && !as_type {
        let at = super::overloads::Use { index, path, lang, text, word: &word, range: range.clone(), receivers: &receivers };
        let found: Vec<super::overloads::Found> = candidates.iter().map(|(score, target)| super::overloads::Found { target, member: *score >= RECEIVER }).collect();
        if let Some(chosen) = super::overloads::choose(&at, &found) {
            let mut i = 0;
            candidates.retain(|_| {
                i += 1;
                chosen.keep.contains(&(i - 1))
            });
            seen = chosen.visible;
        }
    }
    // Members of the receiver's type win over every other same-named member.
    // The nearest type in the receiver's hierarchy declaring it wins.
    if let Some(tier) = candidates.iter().map(|(s, _)| s / RECEIVER).max().filter(|t| *t > 0) {
        candidates.retain(|(s, _)| s / RECEIVER == tier);
        // Same-named receiver types of other packages (`a.Repo`, `b.Repo`):
        // the file's imports and package tell which one it is, as the
        // compiler resolves the receiver's type.
        if jvm {
            let member_of = |t: &Target| -> Option<String> {
                let owner = t.container.as_deref()?.rsplit(['.', ':']).next()?;
                let declared = index.file(&t.path).is_some_and(|e| e.symbols.iter().any(|s| s.kind.is_type() && s.name == owner));
                (declared && receivers.iter().any(|r| owned_by(t.container.as_deref(), r))).then(|| owner.to_owned())
            };
            let mut owners: Vec<String> = candidates.iter().filter_map(|(_, t)| member_of(t)).collect();
            owners.sort();
            owners.dedup();
            for owner in owners {
                for packages in jvm_type_scopes(lang, text, 0, &owner) {
                    let inside = |t: &Target| packages.iter().any(|p| in_jvm_package(&t.path, p));
                    if candidates.iter().any(|(_, t)| member_of(t).as_deref() == Some(owner.as_str()) && inside(t)) {
                        candidates.retain(|(_, t)| member_of(t).as_deref() != Some(owner.as_str()) || inside(t));
                        break;
                    }
                }
            }
            // `ArrayList` isn't the `Arrays.ArrayList` of a library.
            let named = |t: &Target| receivers.iter().any(|r| t.container.as_deref() == Some(r));
            if candidates.iter().any(|(_, t)| named(t)) {
                candidates.retain(|(_, t)| named(t) || !ProjectIndex::is_external(&t.path));
            }
        }
    }
    // Unrelated library symbols only count when nothing better exists.
    let strong = !seen && candidates.iter().any(|(s, t)| !ProjectIndex::is_external(&t.path) || *s >= IMPORTED);
    if strong {
        candidates.retain(|(s, t)| !ProjectIndex::is_external(&t.path) || *s >= IMPORTED);
    }
    if !candidates.is_empty() {
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.path.cmp(&b.1.path)).then(a.1.line.cmp(&b.1.line)));
        let best = candidates[0].0;
        // Same-file hits win outright: locals and members shadow the rest.
        // Not told by the score, which a deep project path alone raises.
        if implied && best < RECEIVER && candidates.iter().any(|(_, t)| t.path == path) {
            candidates.retain(|(_, t)| t.path == path);
        }
        // Of several in this file, the one of the class around the use.
        if implied && candidates.len() > 1 {
            nearest_scope(index, path, text, line, &mut candidates);
        }
        candidates.truncate(MAX_CHOICES);
        let cut = if best >= 100 { 100 } else { i32::MIN };
        return dedup(candidates.into_iter().filter(|(s, _)| *s >= cut).map(|(_, t)| t).collect());
    }

    // 3. Names other languages expose to this one.
    let mut out = Vec::new();
    let keys: &[&str] = match lang {
        Lang::Swift => &["objc", "c"],
        Lang::ObjC => &["objc", "c"],
        Lang::C | Lang::Cpp => &["c"],
        _ => &[],
    };
    for key in keys {
        for (p, e, b) in index.bridges_keyed(&format!("{key}:{word}")) {
            if b.role == Role::Export {
                out.push(Target { path: p.to_owned(), line: b.line, col: b.col, name: b.name.clone(), label: format!("{} · {}", b.label(), e.lang.name()), container: None });
            }
        }
    }
    // Objective-C sees Swift classes through the generated -Swift.h header.
    if out.is_empty() && lang == Lang::ObjC {
        for (p, e, s) in index.symbols_named(&word) {
            if e.lang == Lang::Swift && s.kind.is_type() {
                out.push(symbol_target(p, e.lang, s));
            }
        }
    }
    dedup(out)
}

/// Keeps the candidates declared in the innermost class that also holds the
/// use on `line`: its own `TAG`, not a sibling's. A companion object's
/// members are its class's. Candidates of other files stay as they are.
fn nearest_scope(index: &ProjectIndex, path: &str, text: &str, line: u32, candidates: &mut Vec<(i32, Target)>) {
    let Some(entry) = index.file(path) else { return };
    let companion = |s: &super::symbols::Symbol| text.lines().nth(s.line as usize).is_some_and(|l| l.contains("companion object"));
    let classes: Vec<&super::symbols::Symbol> = entry.symbols.iter().filter(|s| s.kind.is_type() && !companion(s)).collect();
    // How deep the scope declaring a candidate is, 0 when the use is outside it.
    let depth = |t: &Target| {
        let holder = classes.iter().filter(|s| (s.line, s.col) != (t.line, t.col) && s.line <= t.line && t.line <= s.end_line).max_by_key(|s| s.line);
        holder.filter(|s| s.line <= line && line <= s.end_line).map_or(0, |s| s.line + 1)
    };
    let depths: Vec<u32> = candidates.iter().map(|(_, t)| if t.path == path { depth(t) } else { 0 }).collect();
    let nearest = depths.iter().copied().max().unwrap_or(0);
    if nearest > 0 {
        let mut depths = depths.into_iter();
        candidates.retain(|(_, t)| depths.next() == Some(nearest) || t.path != path);
    }
}

/// Rank of a project symbol over a library's.
const PROJECT: i32 = 50;
/// Rank of a library symbol the file imports.
const IMPORTED: i32 = 60;
/// Rank of a member of the receiver's type.
const RECEIVER: i32 = 1000;
/// Most targets offered in the chooser.
const MAX_CHOICES: usize = 40;

/// `List<String> x`, `Foo bar =`, `name: Foo`, `-> Foo`: the word at
/// `start..end` names a type.
fn used_as_type(lang: Lang, text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].trim_end_matches([' ', '\t']);
    if (before.ends_with(':') && !before.ends_with("::") && !before.ends_with("?:")) || before.ends_with('<') {
        return true;
    }
    // `(Int) -> Unit`; `1 -> f()` and `{ x -> f(x) }` go on with a value.
    if before.strip_suffix("->").is_some_and(|b| b.trim_end().ends_with(')')) && text[start..].starts_with(|c: char| c.is_uppercase()) {
        return true;
    }
    if [" is", " as", " as?", "extends", "implements"].iter().any(|k| before.ends_with(k)) && before.len() < start {
        return true;
    }
    let rest = &text[end..];
    let trimmed = rest.trim_start_matches([' ', '\t']);
    if trimmed.starts_with('<') || trimmed.starts_with("[]") {
        return true;
    }
    if trimmed.len() == rest.len() || lang == Lang::Kotlin {
        return false;
    }
    let ident = trimmed.find(|c: char| !is_word_char(c)).unwrap_or(trimmed.len());
    ident > 0 && trimmed[ident..].trim_start().starts_with(['=', ';', ',', ')', ':'])
}

/// Where the code before `end` ends, past blanks and the comments on the
/// lines above: the full stop of `// Loads all.` starts no member.
///
/// Before the backtick, when a name in backticks starts at `end`.
pub(super) fn code_before(text: &str, end: usize) -> usize {
    let mut end = if after_open_quote(text, end) { end - 1 } else { end };
    loop {
        let code = text[..end].trim_end();
        let at = if let Some(comment) = code.strip_suffix("*/") {
            comment.rfind("/*")
        } else if text[code.len()..end].contains('\n') {
            let line = code.rfind('\n').map_or(0, |i| i + 1);
            code[line..].contains("//").then(|| comment_start(&code[line..])).flatten().map(|at| line + at)
        } else {
            None
        };
        match at {
            Some(at) => end = at,
            None => return code.len(),
        }
    }
}

/// Where the `//` comment that ends `line` starts.
fn comment_start(line: &str) -> Option<usize> {
    let (mut quoted, mut escaped, mut before) = (None, false, ' ');
    for (i, c) in line.char_indices() {
        match quoted {
            Some(_) if escaped => escaped = false,
            Some(_) if c == '\\' => escaped = true,
            Some(q) => quoted = Some(q).filter(|q| *q != c),
            None if matches!(c, '"' | '\'') => quoted = Some(c),
            None if c == '/' && before == '/' => return Some(i - 1),
            None => {}
        }
        before = if quoted.is_some() { ' ' } else { c };
    }
    None
}

/// The identifier before `.` / `->` / `::` / `?.` ending right before `start`.
pub(super) fn qualifier(text: &str, start: usize) -> Option<(String, usize)> {
    // `p->x`, not a lambda's or a branch's `x -> f()`.
    let pointer = text[..start].ends_with("->");
    let before = &text[..code_before(text, start)];
    let before = before.strip_suffix("?.").or_else(|| before.strip_suffix("!!.")).or_else(|| before.strip_suffix('.')).or_else(|| before.strip_suffix("->").filter(|_| pointer)).or_else(|| before.strip_suffix("::"))?;
    let mut before = before[..code_before(before, before.len())].trim_end_matches(['?', '!']);
    // `items.filter { … }.bar`: the call taking the trailing lambda.
    if let Some(inner) = before.strip_suffix('}') {
        before = inner[..unmatched_before(inner, inner.len(), '{', '}')?].trim_end();
    }
    // `foo(a, b).bar`: the call's name stands in for its result;
    // `(x as Foo).bar`: the parenthesized expression's last word.
    if let Some(inner) = before.strip_suffix(')') {
        before = match unmatched_before(inner, inner.len(), '(', ')') {
            Some(i) if inner[..i].trim_end().ends_with(is_word_char) => inner[..i].trim_end(),
            Some(i) => inner[i + 1..].trim_end().trim_end_matches(['?', '!', ')']),
            None => inner.trim_end_matches(['?', '!', ')']),
        };
    }
    let end = before.len();
    let begin = before.rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + before[i..].chars().next().unwrap().len_utf8());
    let word = &before[begin..end];
    (!word.is_empty() && !word.starts_with(|c: char| c.is_ascii_digit())).then(|| (word.to_owned(), begin))
}

/// Whether the member typed at `start` follows a type's name (`Repo.`,
/// `a.b.Repo.`) rather than a value (`repo.`, `Repo(1).`): Kotlin, where
/// that reaches the companion object, and Java, its static members. A
/// best effort: a capitalized name
/// that is the receiver's type (`receiver`), so `MAX.` on a constant isn't.
pub fn type_qualified(lang: Lang, text: &str, start: usize, receiver: &str) -> bool {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return false;
    }
    text[..code_before(text, start)].strip_suffix('.').is_some_and(|before| {
        let word = before.trim_end();
        let word = &word[word.rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + 1)..];
        ends_with_type(before, receiver) || lang == Lang::Kotlin && unaliased(text, word).as_deref() == Some(receiver)
    })
}

/// What the name at `start` is a reference through (`Repo::load`), None
/// when it isn't one; `receiver` is its type.
pub fn reference(lang: Lang, text: &str, start: usize, receiver: Option<&str>) -> Option<Reference> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return None;
    }
    let before = text[..code_before(text, start)].strip_suffix("::")?;
    Some(match receiver {
        _ if lang == Lang::Java && before.trim_end().ends_with("[]") => Reference::Array,
        _ if qualifier(text, start).is_none() && !before.trim_end().ends_with([')', ']', '}', '"', '>']) => Reference::Nothing,
        Some(receiver) if ends_with_type(before, receiver) => Reference::Type,
        _ => Reference::Value,
    })
}

/// Whether the expression that ends `before` is the name of `receiver`.
fn ends_with_type(before: &str, receiver: &str) -> bool {
    let before = before.trim_end();
    let begin = before.rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + before[i..].chars().next().unwrap().len_utf8());
    let word = &before[begin..];
    // `Dialog.Builder`; not `Repo.INSTANCE`, whose type isn't known, nor
    // `Repo.Companion`, a value.
    let nested = || word.contains(char::is_lowercase) && word != "Companion" && receiver.rsplit('.').next() == Some(word);
    word.starts_with(|c: char| c.is_uppercase()) && (word == receiver || nested())
}

/// The lines of the type a private declaration on `line` is used in:
/// Java's top-level class, Kotlin's declaring class (the class around a
/// companion object); the whole file for a top-level declaration.
pub fn private_lines(lang: Lang, symbols: &[super::symbols::Symbol], lines: &[&str], line: u32, word: &str) -> Option<(u32, u32)> {
    let mut around: Vec<&super::symbols::Symbol> = symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line && !(s.line == line && s.name == word)).collect();
    around.sort_by_key(|s| (s.line, std::cmp::Reverse(s.end_line)));
    let ty = match lang {
        Lang::Java => around.first().copied(),
        _ => {
            let mut inner = around.pop();
            if inner.is_some_and(|s| lines.get(s.line as usize).is_some_and(|l| l.contains("companion object"))) {
                inner = around.pop().or(inner);
            }
            inner
        }
    };
    // Its doc comment and annotations are the type's too.
    let above = |line: &&&str| line.trim().ends_with("*/") || line.trim().starts_with(['*', '@']) || line.trim().starts_with("/**");
    Some(ty.map_or((0, u32::MAX), |s| (s.line - lines[..(s.line as usize).min(lines.len())].iter().rev().take_while(above).count() as u32, s.end_line)))
}

/// Whether the declaration of `word` on `line` is `internal` in effect: it
/// says so, or a class or object it is in does (IntelliJ's use scope
/// goes by the effective visibility).
pub fn effectively_internal(symbols: &[super::symbols::Symbol], lines: &[&str], line: u32, word: &str) -> bool {
    if lines.get(line as usize).is_some_and(|l| declared_with(l, word, "internal")) {
        return true;
    }
    symbols
        .iter()
        .filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line && !(s.line == line && s.name == word))
        .any(|s| lines.get(s.line as usize).is_some_and(|l| declared_with(l, &s.name, "internal")))
}

/// For completion at `start` (where the typed name begins): `None` when no
/// member is being accessed, otherwise the receiver's type and its
/// supertypes, nearest first (empty when unknown).
pub fn member_receivers(index: &ProjectIndex, lang: Lang, text: &str, start: usize) -> Option<Vec<String>> {
    let java = || {
        let types = if lang == Lang::Java { super::java_types::value_types(index, text, start) } else { Vec::new() };
        let above = types.iter().skip(1).filter(|ty| *ty != "Object");
        let classes: Vec<String> = types.iter().take(1).chain(above).map(|ty| super::kotlin_types::class_name(ty)).collect();
        (!classes.is_empty()).then_some(classes)
    };
    let Some((q, at)) = qualifier(text, start) else {
        // `"text".`, `(a ?: b).`, `topics[0].`: no name before the dot.
        if lang == Lang::Java && text[..code_before(text, start)].ends_with('.') {
            return Some(java().unwrap_or_default());
        }
        let ty = (lang == Lang::Kotlin && text[..code_before(text, start)].ends_with('.')).then(|| super::kotlin_types::receiver_type(index, text, start))??;
        return Some(with_supers(index, super::kotlin_types::class_name(&ty)));
    };
    if let Some(types) = java() {
        return Some(types);
    }
    if lang == Lang::Kotlin
        && start - at <= q.len() + 3
        && let Some(class) = enum_of_entry(index, text, at, start, &q)
    {
        return Some(with_supers(index, class));
    }
    // `import a.b.Name as Other`: `Other.` is `Name`'s.
    if lang == Lang::Kotlin
        && start - at <= q.len() + 3
        && !text[..at].trim_end().ends_with('.')
        && let Some(name) = unaliased(text, &q)
    {
        return Some(with_supers(index, name));
    }
    if let Some(receiver) = receiver_type(index, lang, text, start, 0) {
        let receiver = if lang == Lang::Kotlin { unaliased(text, &class_name_of(&receiver)).unwrap_or(receiver) } else { receiver };
        return Some(with_supers(index, receiver));
    }
    Some(if q.chars().all(is_word_char) && start - at <= q.len() + 3 { super::special::receivers(index, lang, text, &q, at) } else { Vec::new() })
}

fn class_name_of(ty: &str) -> String {
    super::kotlin_types::class_name(ty)
}

/// The class that `word` is the alias of in this file.
fn unaliased(text: &str, word: &str) -> Option<String> {
    if !super::file_facts::contains(text, &format!(" as {word}")) {
        return None;
    }
    let facts = super::file_facts::of(Lang::Kotlin, text);
    let (_, qualified) = facts.header().imports.iter().find(|(name, _)| name == word)?;
    let name = qualified.rsplit('.').next()?;
    (name != word && name.starts_with(char::is_uppercase)).then(|| name.to_owned())
}

/// The enum a bare `ENTRY.` is an entry of: imported by name or by `*`, or
/// used inside the enum.
fn enum_of_entry(index: &ProjectIndex, text: &str, at: usize, start: usize, name: &str) -> Option<String> {
    if !name.starts_with(char::is_uppercase) || text[..at].trim_end().ends_with('.') {
        return None;
    }
    let entries: Vec<&str> = index
        .symbols_named(name)
        .filter(|(_, e, s)| s.kind == super::symbols::SymbolKind::EnumMember && e.lang == Lang::Kotlin)
        .filter_map(|(_, _, s)| s.container.as_deref())
        .collect();
    if entries.is_empty() || index.symbols_named(name).any(|(_, _, s)| s.kind.is_type()) {
        return None;
    }
    let header = crate::domain::imports::header(text);
    let imported = |class: &str| {
        let outer = |q: &str| q == class || q.ends_with(&format!(".{class}"));
        header.imports.iter().any(|(n, q)| n == name && q.strip_suffix(name).is_some_and(|p| outer(p.trim_end_matches('.')))) || header.wildcards.iter().any(|w| outer(w))
    };
    let (line, _) = position(text, start);
    let symbols = super::symbols::extract_shared(Lang::Kotlin, text);
    let within = |class: &str| symbols.iter().any(|s| s.kind == super::symbols::SymbolKind::Enum && s.line <= line && line <= s.end_line && class.rsplit('.').next() == Some(s.name.as_str()));
    entries.into_iter().find(|class| imported(class) || within(class)).map(str::to_owned)
}

/// Whether a member declared in `container` belongs to the receiver type
/// `ty`: a simple name (`Repo`) matches the container's last name; a
/// qualified one (`FeedState.Success`, from a smart cast) the container's
/// ending, so another `Success` class isn't taken for it.
pub(crate) fn owned_by(container: Option<&str>, ty: &str) -> bool {
    let Some(container) = container else { return false };
    if ty.contains('.') {
        container == ty || container.strip_suffix(ty).is_some_and(|outer| outer.ends_with(['.', ':']))
    } else {
        container.rsplit(['.', ':']).next() == Some(ty)
    }
}

/// Whether the type symbol `s` is `ty`, simple or qualified (see [`owned_by`]).
pub(crate) fn names_type(s: &super::symbols::Symbol, ty: &str) -> bool {
    match ty.rsplit_once('.') {
        Some((outer, name)) => s.name == name && owned_by(s.container.as_deref(), outer),
        None => s.name == ty,
    }
}

/// A type and its supertypes, nearest first.
pub(crate) fn with_supers(index: &ProjectIndex, ty: String) -> Vec<String> {
    let supers: Vec<String> = nested_types::declared(index, &ty).into_iter().flat_map(|(path, e, s)| super_types::classes(index, path, e.lang, s)).collect();
    std::iter::once(ty).chain(super::special::super_chain(index, &supers)).collect()
}

/// The declared type of the receiver of the member at `start`, from the
/// file's own declarations or a member's declaration line. A best effort:
/// the index has no types.
pub(super) fn receiver_type(index: &ProjectIndex, lang: Lang, text: &str, start: usize, depth: usize) -> Option<String> {
    if lang == Lang::Java
        && depth == 0
        && let Some(ty) = super::java_types::receiver_type(index, text, start)
    {
        return Some(super::kotlin_types::class_name(&ty));
    }
    let (name, at) = qualifier(text, start)?;
    // `self()` is an ordinary method in Kotlin and Java.
    if matches!(name.as_str(), "this" | "super") || matches!(name.as_str(), "self" | "Self") && !matches!(lang, Lang::Kotlin | Lang::Java) || depth > 6 {
        return None;
    }
    // A type or namespace: `System.out`, `Build.VERSION`, `std::vector`.
    if name.starts_with(|c: char| c.is_uppercase()) || matches!(lang, Lang::Cpp | Lang::Rust) && text[at + name.len()..].trim_start().starts_with("::") {
        if lang == Lang::Kotlin {
            let end = code_before(text, start);
            let end = text[..end].trim_end_matches(['.', '?', '!', ':']).len();
            let class = super::kotlin_types::class_ending(index, text, end);
            let value = || if depth == 0 { super::kotlin_types::receiver_type(index, text, start) } else { None };
            return class.or_else(|| value().map(|ty| super::kotlin_types::class_name(&ty))).or(Some(name));
        }
        return Some(name);
    }
    if lang == Lang::Kotlin {
        let call = text[at + name.len()..].trim_start().starts_with(['(', '{']);
        // What the function gives, with the types put in.
        if call
            && depth == 0
            && let Some(ty) = super::kotlin_types::receiver_type(index, text, start)
        {
            return Some(super::kotlin_types::class_name(&ty));
        }
        // `repos.first()`: an element of the collection.
        if call && ELEMENT.contains(&name.as_str()) {
            if let Some(ty) = element_type(index, lang, text, at, depth + 1) {
                return Some(ty);
            }
        }
        // `is Success -> state.feed`: the type it was smart-cast to.
        if !call && let Some(ty) = smart_cast(text, at, &name) {
            return Some(super::kotlin_types::scoped(index, text, at, &ty));
        }
        // What its declaration or its initializer gives.
        if !call
            && depth == 0
            && let Some(ty) = super::kotlin_types::receiver_type(index, text, start)
        {
            return Some(super::kotlin_types::class_name(&ty));
        }
        // `for ((id, topic) in topicsById)`: a component of what is
        // destructured, or unknown.
        if !call && let Some(ty) = super::destructuring::variable_type(index, text, at, &name, depth) {
            return ty.map(|t| super::kotlin_types::class_name(&t));
        }
        // `it` and lambda parameters shadow the file's other declarations.
        if !call {
            if let Some(ty) = lambda_param_type(index, lang, text, at, &name, depth + 1) {
                return Some(ty);
            }
        }
    }
    if let Some(ty) = declared_type(text, &name) {
        return Some(if lang == Lang::Kotlin { super::kotlin_types::scoped(index, text, at, &ty) } else { ty });
    }
    // `for (topic in topics)`: an element of what it iterates.
    if lang == Lang::Kotlin
        && let Some(ty) = loop_element_type(index, lang, text, at, &name, depth + 1)
    {
        return Some(ty);
    }
    // A member of another receiver: `System.out` → the field `out` of `System`.
    if depth < 2 {
        let owner = receiver_type(index, lang, text, at, depth + 1)?;
        let mut members: Vec<_> = index.symbols_named(&name).filter(|(_, _, s)| owned_by(s.container.as_deref(), &owner)).collect();
        // Another app module's class of the same name: the one this file
        // imports or shares a package with comes first.
        if members.len() > 1 {
            let seen = super::kotlin_types::packages_of(text, owner.split('.').next().unwrap_or(&owner));
            members.sort_by_key(|(p, _, _)| !super::kotlin_types::in_packages(p, &seen));
        }
        for (p, _, s) in members {
            // The lines the entry was built from: an open file's unsaved text.
            let line = index.read_text(p).and_then(|t| t.lines().nth(s.line as usize).map(str::to_owned))?;
            if let Some(ty) = declared_type(&line, &name).or_else(|| return_type(&line, &name)) {
                return Some(ty);
            }
        }
    }
    None
}

/// The type Kotlin smart-casts `name` to at `at` (a best effort, by the
/// text): inside a `when (name) { is T -> … }` branch, a subject-less
/// `when { name is T -> … }` branch, an `if (name is T) { … }` block
/// (`&&`-joined conditions too), the right of `name is T &&`, or after an
/// `if (name !is T) return` in the block. The type as written (`FeedState.Success`).
pub(super) fn smart_cast(text: &str, at: usize, name: &str) -> Option<String> {
    if !super::file_facts::contains(text, " is ") && !super::file_facts::contains(text, "!is ") || !name.chars().all(is_word_char) {
        return None;
    }
    // It is checked, or the subject of a `when`.
    let checked = word_starts(text, name).iter().any(|&i| {
        let after = text[i + name.len()..].trim_start();
        after.len() < text.len() - i - name.len() && (after.starts_with("is") || after.starts_with("!is")) || after.starts_with(')') || text[..i].trim_end().ends_with("val")
    });
    if !checked {
        return None;
    }
    const TY: &str = r"([A-Za-z_][\w.]*)";
    let simple = |c: regex::Captures| c.get(1).map(|t| t.as_str().to_owned());
    let name_re = regex::escape(name);
    // `when (name)` (or `when (val name = …)`) opening the brace at `brace`.
    let subject_is_name = |brace: usize| -> bool {
        let Some(inner) = text[..brace].trim_end().strip_suffix(')') else { return false };
        let Some(open) = unmatched_before(inner, inner.len(), '(', ')') else { return false };
        let head = inner[..open].trim_end();
        let subject = inner[open + 1..].trim();
        let named = subject == name || subject.strip_prefix("val ").is_some_and(|rest| rest.trim_start().strip_prefix(name).is_some_and(|r| !r.starts_with(is_word_char)));
        named && head.ends_with("when") && !head[..head.len() - 4].ends_with(is_word_char)
    };
    // A branch whose condition is at the end of `head` (before its `{`) or,
    // with `line`, at the start of the line (`is T -> name.x`).
    let branch = |head: &str, line: bool, entry_brace: Option<usize>| -> Option<String> {
        if !head.contains("is") || !head.contains("->") {
            return None;
        }
        let (subject_form, plain_form) = if line {
            (format!(r"^\s*is\s+{TY}\s*->"), format!(r"^\s*{name_re}\s+is\s+{TY}\s*->"))
        } else {
            (format!(r"(?:^|[\s;{{}}])is\s+{TY}\s*->\s*$"), format!(r"(?:^|[\s;{{}}]){name_re}\s+is\s+{TY}\s*->\s*$"))
        };
        if let Some(c) = cached_regex(&plain_form)?.captures(head) {
            return simple(c);
        }
        let c = cached_regex(&subject_form)?.captures(head)?;
        entry_brace.filter(|b| subject_is_name(*b))?;
        simple(c)
    };
    // The branch on the caret's own line.
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    if let Some(ty) = branch(&text[line_start..at], true, unmatched_before(text, line_start, '{', '}')) {
        return Some(ty);
    }
    // `name is T && name.x`: the right of `&&` in the same condition.
    let and_re = if text[line_start..at].contains("&&") { cached_regex(&format!(r"\b{name_re}\s+is\s+{TY}\s*&&")) } else { None };
    if let Some(c) = and_re.and_then(|re| re.captures_iter(&text[line_start..at]).last()) {
        let rest = &text[line_start + c.get(0)?.end()..at];
        let mut open = 0i32;
        let inside = rest.chars().all(|ch| {
            match ch {
                '(' => open += 1,
                ')' => open -= 1,
                _ => {}
            }
            open >= 0 && !matches!(ch, ';' | '{' | '}')
        });
        if inside && !rest.contains("||") {
            return simple(c);
        }
    }
    let if_re = || cached_regex(&format!(r"(?:^|&&)\s*{name_re}\s+is\s+{TY}\s*(?:&&|$)"));
    // `if (name !is T) return` (or `throw`, `continue`, `break`) earlier in a block.
    let exits = text[..at].contains("!is");
    let exit_re = exits.then(|| cached_regex(&format!(r"(?m)^\s*if\s*\(\s*{name_re}\s+!is\s+{TY}\s*\)\s*\{{?\s*(?:return|throw|continue|break)\b"))).flatten();
    let mut end = at;
    for _ in 0..16 {
        let brace = unmatched_before(text, end, '{', '}')?;
        let exit = exit_re.as_ref().and_then(|re| re.captures_iter(&text[brace + 1..end]).filter(|c| unmatched_before(text, brace + 1 + c.get(0).map_or(0, |m| m.start()), '{', '}') == Some(brace)).last());
        if let Some(c) = exit {
            return simple(c);
        }
        let head = text[..brace].trim_end();
        if let Some(ty) = branch(head, false, unmatched_before(text, brace, '{', '}')) {
            return Some(ty);
        }
        // `if (name is T) {`.
        if let Some(inner) = head.strip_suffix(')')
            && let Some(open) = unmatched_before(inner, inner.len(), '(', ')')
        {
            let before = inner[..open].trim_end();
            let condition = &inner[open + 1..];
            if before.ends_with("if") && !before[..before.len() - 2].ends_with(is_word_char) && !condition.contains("||") {
                if let Some(c) = Some(condition).filter(|c| c.contains("is")).and_then(|c| if_re()?.captures(c.trim())) {
                    return simple(c);
                }
            }
        }
        if matches!(brace_kind(text, brace), Brace::Declaration) {
            return None;
        }
        end = brace;
    }
    None
}

/// The element type of what the nearest Kotlin `for (name in xs)` before
/// `at` iterates (`xs: List<Repo>` → `Repo`).
fn loop_element_type(index: &ProjectIndex, lang: Lang, text: &str, at: usize, name: &str, depth: usize) -> Option<String> {
    let re = cached_regex(&format!(r"\bfor\s*\(\s*{}\s+in\s+", regex::escape(name)))?;
    let found = re.find_iter(&text[..at]).last()?;
    // The iterated expression: up to the `)` closing the loop's `(`.
    let open = text[found.start()..found.end()].find('(')? + found.start();
    let mut depth_parens = 0;
    let mut close = None;
    for (i, c) in text[open..at].char_indices() {
        match c {
            '(' => depth_parens += 1,
            ')' => {
                depth_parens -= 1;
                if depth_parens == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = text[..close?].trim_end().len();
    if end <= found.end() {
        return None;
    }
    // As the receiver of a member after it: `xs.x`.
    let probe = super::symbols::probe(lang, text, end);
    element_type(index, lang, &probe, end + 1, depth)
}

/// Kotlin scope functions passing their receiver to the lambda as `it`.
pub(super) const IT_SCOPE: &[&str] = &["let", "also", "takeIf", "takeUnless"];
/// Collection functions passing each element to their lambda (the
/// `…Indexed` ones pass its index first).
pub(super) const EACH: &[&str] = &[
    "forEach", "forEachIndexed", "map", "mapIndexed", "mapNotNull", "mapIndexedNotNull", "flatMap", "filter", "filterIndexed", "filterNot", "any", "all", "none", "first", "firstOrNull", "last", "lastOrNull", "find", "findLast", "single", "singleOrNull", "onEach", "sortedBy", "sortedByDescending", "groupBy", "associateBy", "associateWith", "count", "sumOf", "maxBy", "maxByOrNull", "minBy", "minByOrNull", "maxOf", "minOf", "partition", "takeWhile", "dropWhile", "distinctBy", "collect", "removeIf", "removeAll", "retainAll", "indexOfFirst", "indexOfLast",
];
/// Collection functions returning one of the elements.
pub(super) const ELEMENT: &[&str] = &["first", "firstOrNull", "last", "lastOrNull", "single", "singleOrNull", "get", "getOrNull", "getOrElse", "elementAt", "elementAtOrNull", "random", "randomOrNull", "find", "findLast", "removeAt", "removeFirst", "removeLast", "maxBy", "maxByOrNull", "minBy", "minByOrNull"];
/// Collection functions returning a collection of the same elements.
pub(super) const SAME_ELEMENTS: &[&str] = &["filter", "filterNot", "filterNotNull", "filterIndexed", "sorted", "sortedBy", "sortedByDescending", "sortedWith", "reversed", "distinct", "distinctBy", "take", "takeLast", "takeWhile", "drop", "dropLast", "dropWhile", "shuffled", "toList", "toMutableList", "toSet", "toMutableSet", "asSequence", "asIterable", "onEach", "plus", "minus"];
/// Generic types whose first type argument is their element.
pub(super) const CONTAINERS: &[&str] = &[
    "List", "MutableList", "ArrayList", "Set", "MutableSet", "HashSet", "LinkedHashSet", "Collection", "MutableCollection", "Iterable", "Sequence", "Array", "Flow", "StateFlow", "MutableStateFlow", "SharedFlow", "MutableSharedFlow", "ArrayDeque", "Deque", "Queue",
];

/// The code characters of a line: not in a string or char literal, and
/// before a `//` comment.
pub(super) fn code_chars(line: &str) -> Vec<(usize, char)> {
    let mut out = Vec::new();
    let mut quoted: Option<char> = None;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match quoted {
            Some(_) if c == '\\' => {
                chars.next();
            }
            Some(q) if c == q => quoted = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' => quoted = Some(c),
                '/' if chars.peek().is_some_and(|&(_, n)| n == '/') => break,
                _ => out.push((i, c)),
            },
        }
    }
    out
}

/// The `open` before `end` that isn't closed before it, skipping nested
/// pairs, strings and line comments.
pub(super) fn unmatched_before(text: &str, end: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    let mut line_end = end;
    // The lines before the first one with nothing left to close.
    let mut passed = Vec::new();
    let found = 'found: loop {
        if depth == 0 && line_end < end {
            if let Some(known) = super::file_facts::known_around(text, line_end, open) {
                break known;
            }
            passed.push(line_end);
        }
        let line_start = text[..line_end].rfind('\n').map_or(0, |i| i + 1);
        // Most lines have neither: they needn't be read for strings.
        let line = &text[line_start..line_end];
        let code = if line.contains([open, close]) { code_chars(line) } else { Vec::new() };
        for (i, c) in code.into_iter().rev() {
            if c == close {
                depth += 1;
            } else if c == open {
                if depth == 0 {
                    break 'found Some(line_start + i);
                }
                depth -= 1;
            }
        }
        if line_start == 0 {
            break None;
        }
        line_end = line_start - 1;
    };
    super::file_facts::remember_around(text, &passed, open, found);
    found
}

/// The call a Kotlin lambda is passed to: `name(…) { … }` or `name { … }`.
pub(super) struct LambdaCall {
    pub(super) name: String,
    /// Where the name starts.
    pub(super) start: usize,
}

/// What a `{` opens.
pub(super) enum Brace {
    /// A lambda passed to a call.
    Lambda(LambdaCall),
    /// A function's, class's, accessor's or `init` body: no lambda
    /// parameter reaches past it.
    Declaration,
    /// A control-flow block or anything else.
    Other,
}

pub(super) fn brace_kind(text: &str, brace: usize) -> Brace {
    let mut pre = text[..brace].trim_end();
    if let Some(inner) = pre.strip_suffix(')') {
        let Some(open) = unmatched_before(inner, inner.len(), '(', ')') else { return Brace::Other };
        pre = inner[..open].trim_end();
    }
    if pre.ends_with(':') {
        return Brace::Declaration;
    }
    // `source<Int> {`.
    if pre.ends_with('>') && !pre.ends_with("->") {
        pre = unmatched_before(pre, pre.len() - 1, '<', '>').map_or(pre, |open| pre[..open].trim_end());
    }
    let begin = pre.rfind(|c: char| !is_word_char(c)).map_or(0, |i| i + pre[i..].chars().next().unwrap().len_utf8());
    let name = &pre[begin..];
    if name.is_empty() {
        return Brace::Other;
    }
    if matches!(name, "init" | "get" | "set") || pre[..begin].trim_end().ends_with(':') {
        return Brace::Declaration;
    }
    // `fun f(…) {`, `fun Repo.f() {`, `class A {`, `object B {`; not
    // `fun f() = list.map {`.
    let line = &text[text[..begin].rfind('\n').map_or(0, |i| i + 1)..begin];
    let declared = ["fun", "class", "object", "interface", "constructor"].iter().any(|k| {
        line.match_indices(k).any(|(i, _)| {
            let before = line[..i].chars().next_back();
            let after = line[i + k.len()..].chars().next();
            !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char) && !line[i..].contains(['=', '('])
        })
    });
    if declared {
        return Brace::Declaration;
    }
    // `flow.catch { … }` is a call.
    if matches!(name, "if" | "else" | "when" | "for" | "while" | "do" | "try" | "catch" | "finally") && !pre[..begin].ends_with('.') {
        return Brace::Other;
    }
    Brace::Lambda(LambdaCall { name: name.to_owned(), start: begin })
}

/// A lambda's declared parameters (`{ a, b: T -> … }`), with their written
/// types; `None` when it declares none and has `it`.
fn lambda_params(body: &str) -> Option<Vec<(String, Option<String>)>> {
    let arrow = body.find("->")?;
    let head = &body[..arrow];
    if !head.chars().all(|c| is_word_char(c) || c.is_whitespace() || matches!(c, ',' | ':' | '<' | '>' | '?' | '.' | '(' | ')')) {
        return None;
    }
    let mut params = Vec::new();
    let (mut depth, mut from) = (0, 0);
    for (i, c) in head.char_indices().chain(std::iter::once((head.len(), ','))) {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                let param = head[from..i].trim();
                // `(a, b)` destructures: neither name is the element.
                let (name, ty) = match param.split_once(':') {
                    Some((n, t)) => (n.trim(), t.trim().split(|c: char| !is_word_char(c)).next().filter(|t| t.starts_with(|c: char| c.is_uppercase()))),
                    None => (param, None),
                };
                params.push((if name.starts_with('(') { String::new() } else { name.to_owned() }, ty.map(str::to_owned)));
                from = i + 1;
            }
            _ => {}
        }
    }
    Some(params)
}

/// The type of `name` at `at` when it is a parameter of an enclosing
/// Kotlin lambda: `r?.let { it }`, `repos.map { it }`, `forEach { r -> r }`.
fn lambda_param_type(index: &ProjectIndex, lang: Lang, text: &str, at: usize, name: &str, depth: usize) -> Option<String> {
    let mut end = at;
    for _ in 0..16 {
        let brace = unmatched_before(text, end, '{', '}')?;
        match brace_kind(text, brace) {
            Brace::Declaration => return None,
            Brace::Other => {}
            Brace::Lambda(call) => {
                let params = lambda_params(&text[brace + 1..]);
                let slot = match &params {
                    None => (name == "it").then_some(0),
                    Some(params) => params.iter().position(|(p, _)| p == name),
                };
                if let Some(slot) = slot {
                    if let Some(ty) = params.as_ref().and_then(|p| p[slot].1.clone()) {
                        return Some(ty);
                    }
                    let call_name = call.name.as_str();
                    if IT_SCOPE.contains(&call_name) && slot == 0 {
                        return receiver_type(index, lang, text, call.start, depth + 1);
                    }
                    let element = if call_name.ends_with("Indexed") || call_name == "mapIndexedNotNull" { 1 } else { 0 };
                    if EACH.contains(&call_name) && slot == element {
                        return element_type(index, lang, text, call.start, depth + 1);
                    }
                    return None;
                }
            }
        }
        end = brace;
    }
    None
}

/// The element type of the collection receiving the member at `start`:
/// `repos.first()` with `repos: List<Repo>` → `Repo`.
fn element_type(index: &ProjectIndex, lang: Lang, text: &str, start: usize, depth: usize) -> Option<String> {
    let (name, at) = qualifier(text, start)?;
    if depth > 6 {
        return None;
    }
    let call = text[at + name.len()..].trim_start().starts_with(['(', '{']);
    // `repos.filter { … }.first()`: the same elements.
    if call && SAME_ELEMENTS.contains(&name.as_str()) {
        return element_type(index, lang, text, at, depth + 1);
    }
    if lang == Lang::Kotlin
        && !call
        && let Some(ty) = super::destructuring::variable_element(index, text, at, &name, depth)
    {
        return ty;
    }
    let element = |found: Option<(String, String)>| found.filter(|(outer, _)| CONTAINERS.contains(&outer.as_str())).map(|(_, e)| e);
    if let Some(ty) = element(generic_type(text, &name)) {
        return Some(ty);
    }
    // A member of another receiver: `holder.repos.first()`.
    if let Some(owner) = receiver_type(index, lang, text, at, depth + 1) {
        for (p, _, s) in index.symbols_named(&name) {
            if !owned_by(s.container.as_deref(), &owner) {
                continue;
            }
            let line = index.read_text(p).and_then(|t| t.lines().nth(s.line as usize).map(str::to_owned))?;
            if let Some(ty) = element(generic_type(&line, &name)) {
                return Some(ty);
            }
        }
    }
    // `topicsById.values`: the map's type arguments tell.
    (lang == Lang::Kotlin).then(|| super::destructuring::receiver_element(index, text, start, depth)).flatten()
}

/// `name: List<Repo>`, `fun name(): List<Repo>`, `name = listOf(Repo(…))`,
/// `List<Repo> name`: the generic type and its first type argument.
fn generic_type(text: &str, name: &str) -> Option<(String, String)> {
    let lines = lines_mentioning(text, name);
    if lines.is_empty() {
        return None;
    }
    let name = regex::escape(name);
    let patterns = [
        format!(r"\b{name}\s*:\s*([A-Z]\w*)\s*<\s*(?:out\s+|in\s+)?([A-Z]\w*)"),
        format!(r"\b{name}\s*\([^)]*\)\s*:\s*([A-Z]\w*)\s*<\s*(?:out\s+)?([A-Z]\w*)"),
        format!(r"\b([A-Z]\w*)\s*<\s*(?:\?\s*extends\s+)?([A-Z]\w*)\s*>\s+{name}\b"),
    ];
    for pattern in patterns {
        let Some(re) = cached_regex(&pattern) else { continue };
        if let Some(c) = lines.iter().find_map(|line| re.captures(line)) {
            return Some((c[1].to_owned(), c[2].to_owned()));
        }
    }
    let re = cached_regex(&format!(r"\b{name}\s*=\s*(list|mutableList|set|mutableSet|array|arrayList|sequence|hashSet)Of\s*(?:<\s*([A-Z]\w*)\s*>)?\s*\(\s*([A-Z]\w*)?"))?;
    let c = lines.iter().find_map(|line| re.captures(line))?;
    let outer = match &c[1] {
        "list" => "List",
        "mutableList" => "MutableList",
        "set" | "hashSet" => "Set",
        "mutableSet" => "MutableSet",
        "array" => "Array",
        "arrayList" => "ArrayList",
        _ => "Sequence",
    };
    let element = c.get(2).or(c.get(3))?;
    Some((outer.to_owned(), element.as_str().to_owned()))
}

/// A regex built from `pattern`, compiled once per thread: the resolvers
/// build theirs around a name and ask about the same names again and again.
pub(crate) fn cached_regex(pattern: &str) -> Option<std::rc::Rc<regex::Regex>> {
    use std::cell::RefCell;
    use std::rc::Rc;
    thread_local! {
        static COMPILED: RefCell<HashMap<String, Rc<regex::Regex>>> = RefCell::new(HashMap::new());
    }
    COMPILED.with(|compiled| {
        if let Some(re) = compiled.borrow().get(pattern) {
            return Some(re.clone());
        }
        let re = Rc::new(regex::Regex::new(pattern).ok()?);
        let mut compiled = compiled.borrow_mut();
        if compiled.len() >= 1024 {
            compiled.clear();
        }
        compiled.insert(pattern.to_owned(), re.clone());
        Some(re)
    })
}

/// Where `name` stands in `text` as a whole word, in order.
pub(super) fn word_starts(text: &str, name: &str) -> std::rc::Rc<[usize]> {
    super::file_facts::words(text, name).unwrap_or_else(|| {
        let whole = |i: usize| !text[..i].ends_with(is_word_char) && !text[i + name.len()..].starts_with(is_word_char);
        text.match_indices(name).map(|(i, _)| i).filter(|&i| whole(i)).collect()
    })
}

/// The lines of `text` mentioning `name` as a whole word, in order: where
/// a declaration of it can be, so the patterns needn't scan the rest.
pub(super) fn lines_mentioning<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    let mut last_start = usize::MAX;
    for &i in word_starts(text, name).iter() {
        let start = text[..i].rfind('\n').map_or(0, |n| n + 1);
        if start == last_start {
            continue;
        }
        last_start = start;
        let end = text[i..].find('\n').map_or(text.len(), |n| i + n);
        out.push(&text[start..end]);
    }
    out
}

/// `Type name`, `Type<…> name`, `name: Type`, `name = Type(` / `new Type(`.
fn declared_type(text: &str, name: &str) -> Option<String> {
    let lines = lines_mentioning(text, name);
    if lines.is_empty() {
        return None;
    }
    let name = regex::escape(name);
    let patterns = [
        format!(r"\b([A-Z][\w]*)\s*(?:<[^;=(){{}}]*>)?(?:\[\])?\s*[*&]?\s*\b{name}\s*[;=,)]"),
        // A nested class's with its outer one: `state: UiState.Ready`.
        format!(r"\b(?:val|var|let|const)?\s*\b{name}\s*:\s*(?:\[)?([A-Z]\w*(?:\.[A-Z]\w*)*)"),
        format!(r"\b{name}\s*(?::=|=)\s*(?:new\s+|&)?([A-Z]\w*)\s*[(<{{.]"),
    ];
    for pattern in patterns {
        let Some(re) = cached_regex(&pattern) else { continue };
        if let Some(c) = lines.iter().find_map(|line| re.captures(line)) {
            return Some(c[1].to_owned());
        }
    }
    None
}

/// A method's return type from its declaration line: `Foo name(`, `fun name(): Foo`, `-> Foo`.
fn return_type(line: &str, name: &str) -> Option<String> {
    let name = regex::escape(name);
    let re = cached_regex(&format!(r"(?:\b([A-Z]\w*)(?:<[^()]*>)?\s+{name}\s*\(|\b{name}\s*\([^)]*\)\s*(?::|->)\s*([A-Z]\w*))"))?;
    let c = re.captures(line)?;
    c.get(1).or(c.get(2)).map(|m| m.as_str().to_owned())
}

/// C includes plus what those library headers include in turn, so
/// `<vector>` reaches `bits/stl_vector.h`.
fn included_hints(index: &ProjectIndex, hints: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = hints.clone();
    let mut seen: HashSet<String> = hints.iter().cloned().collect();
    let mut frontier = hints;
    for _ in 0..2 {
        let mut next = Vec::new();
        for hint in &frontier {
            let suffix = format!("/{hint}");
            let Some(file) = index.external.libraries.iter().flat_map(|l| l.files.iter()).find(|f| f.replace('\\', "/").ends_with(&suffix)) else { continue };
            let text = std::fs::read_to_string(file).unwrap_or_default();
            for include in import_hints(Lang::C, &text) {
                if seen.insert(include.clone()) {
                    next.push(include);
                }
            }
        }
        out.extend(next.iter().cloned());
        frontier = next;
        if out.len() > 300 {
            break;
        }
    }
    out
}

/// Path fragments a file's imports point at: "java/util/List",
/// "kotlinx/coroutines/", "fmt/", "serde/de/", "stdio.h"…
pub fn import_hints(lang: Lang, text: &str) -> Vec<String> {
    use std::sync::OnceLock;
    static JVM: OnceLock<regex::Regex> = OnceLock::new();
    static GO: OnceLock<regex::Regex> = OnceLock::new();
    static RUST: OnceLock<regex::Regex> = OnceLock::new();
    static DART: OnceLock<regex::Regex> = OnceLock::new();
    static C: OnceLock<regex::Regex> = OnceLock::new();
    static PY: OnceLock<regex::Regex> = OnceLock::new();
    static JS: OnceLock<regex::Regex> = OnceLock::new();
    static SWIFT: OnceLock<regex::Regex> = OnceLock::new();
    let re = |slot: &'static OnceLock<regex::Regex>, pattern: &str| slot.get_or_init(|| regex::Regex::new(pattern).unwrap());
    let captures = |re: &regex::Regex| re.captures_iter(text).filter_map(|c| c.get(1).map(|m| m.as_str().to_owned())).collect::<Vec<_>>();
    let mut out = Vec::new();
    match lang {
        Lang::Java | Lang::Kotlin => {
            for import in captures(re(&JVM, r"(?m)^\s*import\s+(?:static\s+)?([\w.]+)")) {
                let path = import.replace('.', "/");
                if let Some((parent, _)) = path.rsplit_once('/') {
                    out.push(format!("{parent}/"));
                }
                out.push(path);
            }
            // Same-package and java.lang / kotlin defaults.
            out.extend(["java/lang/".to_owned(), "kotlin/".to_owned(), "kotlin/collections/".to_owned(), "kotlin/text/".to_owned(), "kotlin/io/".to_owned()]);
        }
        Lang::Go => out.extend(captures(re(&GO, r#"(?m)^\s*(?:import\s+)?(?:[\w.]+\s+)?"([\w./\-]+)"\s*$"#)).into_iter().map(|p| format!("{p}/"))),
        Lang::Rust => {
            for import in captures(re(&RUST, r"(?m)^\s*(?:pub\s+)?use\s+([\w:]+)")) {
                let parts: Vec<&str> = import.split("::").filter(|p| !p.is_empty()).collect();
                if parts.len() > 1 {
                    out.push(format!("{}/", parts[..parts.len() - 1].join("/")));
                }
                out.push(parts.join("/"));
            }
            out.extend(["core/".to_owned(), "alloc/".to_owned(), "std/prelude/".to_owned()]);
        }
        Lang::Dart => {
            for import in captures(re(&DART, r#"(?m)^\s*(?:import|export)\s+['"]([^'"]+)['"]"#)) {
                if let Some(rest) = import.strip_prefix("package:") {
                    out.push(rest.to_owned());
                    out.push(format!("{}/", rest.split('/').next().unwrap_or(rest)));
                } else if let Some(rest) = import.strip_prefix("dart:") {
                    out.push(format!("{rest}/"));
                }
            }
            out.push("core/".to_owned());
        }
        Lang::C | Lang::Cpp | Lang::ObjC => out.extend(captures(re(&C, r#"(?m)^\s*#\s*(?:include|import)\s*[<"]([^>"]+)[>"]"#))),
        Lang::Python => out.extend(captures(re(&PY, r"(?m)^\s*(?:from|import)\s+([\w.]+)")).into_iter().map(|p| p.replace('.', "/"))),
        Lang::JavaScript | Lang::TypeScript | Lang::Tsx => {
            out.extend(captures(re(&JS, r#"(?:from\s+|require\(\s*|import\s+)['"]([^'"./][^'"]*)['"]"#)).into_iter().map(|p| format!("node_modules/{p}")))
        }
        Lang::Swift => out.extend(captures(re(&SWIFT, r"(?m)^\s*(?:@\w+\s+)*import\s+(?:\w+\s+)?(\w+)")).into_iter().map(|m| format!("{m}.")).chain(["Swift.".to_owned()])),
        Lang::V => out.extend(captures(re(&JVM, r"(?m)^\s*import\s+(?:static\s+)?([\w.]+)")).into_iter().map(|p| format!("{}/", p.replace('.', "/"))).chain(["builtin/".to_owned()])),
    }
    out
}

/// What a JVM file imports and its package, as paths.
pub(super) struct ImportedPackages {
    /// The class or, for `a.b.*`, the package, and whether it is one.
    imports: Vec<(String, bool)>,
    package: Option<String>,
}

impl ImportedPackages {
    pub(super) fn of(text: &str) -> Self {
        use std::sync::LazyLock;
        static IMPORT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?m)^\s*import\s+([\w.]+?)(\.\*)?\s*(?:;|$)").unwrap());
        static PACKAGE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?m)^\s*package\s+([\w.]+)").unwrap());
        ImportedPackages {
            imports: IMPORT.captures_iter(text).map(|c| (c[1].replace('.', "/"), c.get(2).is_some())).collect(),
            package: PACKAGE.captures(text).map(|c| c[1].replace('.', "/")),
        }
    }
}

/// Where a JVM type named `word` at `start` is looked for, in order (each a
/// `/`-separated package, or an outer class `a/Outer`).
pub(super) fn jvm_type_scopes(lang: Lang, text: &str, start: usize, word: &str) -> Vec<Vec<String>> {
    let facts = super::file_facts::of(lang, text);
    let mut out = Vec::new();
    // `a.b.Name`: a lowercase dotted prefix is a package.
    let before = &text[..start];
    if let Some(prefix) = before.strip_suffix('.') {
        let from = prefix.rfind(|c: char| !(is_word_char(c) || c == '.')).map_or(0, |i| i + 1);
        let qualified = &prefix[from..];
        if !qualified.is_empty() && qualified.split('.').all(|s| s.starts_with(|c: char| c.is_ascii_lowercase())) {
            out.push(vec![qualified.replace('.', "/")]);
        }
    }
    let (mut single, mut star) = (Vec::new(), Vec::new());
    for (path, all) in &facts.scopes().imports {
        if *all {
            star.push(path.clone());
        } else if let Some((parent, name)) = path.rsplit_once('/') {
            if name == word {
                single.push(parent.to_owned());
            }
        }
    }
    out.push(single);
    out.extend(facts.scopes().package.clone().map(|package| vec![package]));
    out.push(star);
    // Imported by default; the JDK's after Kotlin's own.
    let kotlin = lang == Lang::Kotlin;
    let style = if kotlin { crate::domain::imports::ImportStyle::Kotlin } else { crate::domain::imports::ImportStyle::Java };
    let (own, jdk): (Vec<String>, Vec<String>) = crate::domain::imports::implicit_packages(style).iter().map(|p| p.replace('.', "/")).partition(|p| p.starts_with("kotlin"));
    out.extend([own, jdk]);
    out.retain(|p| !p.is_empty());
    out
}

/// Whether Java sees what the Kotlin file at `path` declares at its top
/// level as members of `class`: `Utils.kt`'s of `UtilsKt`, or of the class
/// it names with `@file:JvmName`.
pub(super) fn is_facade(index: &ProjectIndex, path: &str, class: &str) -> bool {
    let stem = path.rsplit(['/', '\\']).next().unwrap_or(path).trim_end_matches(".kt");
    path.ends_with(".kt")
        && (class.strip_suffix("Kt").is_some_and(|c| c.eq_ignore_ascii_case(stem)) || index.read_text(path).is_some_and(|text| text.contains("@file:") && text.contains(&format!("JvmName(\"{class}\")"))))
}

/// Keeps, of what declares or belongs to a class named `class`, that of
/// the package where the JVM file `text` finds it, if any is there.
pub(super) fn of_scope<T>(text: &str, class: &str, found: &mut Vec<T>, path: impl Fn(&T) -> &str) {
    if found.len() < 2 {
        return;
    }
    for packages in jvm_type_scopes(Lang::Java, text, 0, class) {
        let inside = |f: &T| packages.iter().any(|p| in_jvm_package(path(f), p));
        if found.iter().any(inside) {
            found.retain(inside);
            return;
        }
    }
    // Java doesn't mean Kotlin's `List`, wherever it got one.
    if found.iter().any(|f| !super::java_interop::is_kotlin_own(path(f))) {
        found.retain(|f| !super::java_interop::is_kotlin_own(path(f)));
    }
}

/// The Java getter that the property `name` is in Kotlin, on a value of the
/// first of `receivers`, the rest being those above it; its setter where
/// the use ending at `end` assigns, both for `+=`.
fn java_accessors(index: &ProjectIndex, text: &str, name: &str, end: usize, receivers: &[String]) -> Vec<Target> {
    use crate::domain::java_in_kotlin;
    // `topics.first { … }` is a call.
    if text[end..].trim_start_matches([' ', '\t']).starts_with('{') {
        return Vec::new();
    }
    let methods = |name: &str| -> Vec<(&str, &Symbol)> {
        // Not what a Kotlin type of the same name has no part in.
        let seen = |p: &str, s: &Symbol| s.container.as_deref().is_some_and(|c| super::java_interop::Seen::of(index, Lang::Kotlin, p, c).has(name, receivers));
        let all: Vec<_> = index.symbols_named(name).filter(|(p, e, s)| e.lang == Lang::Java && seen(p, s)).collect();
        let of = |r: &String| {
            let mut found: Vec<_> = all.iter().filter(|(_, e, s)| owned_by(s.container.as_deref(), r) && e.holding_member(s).is_none()).map(|(p, _, s)| (*p, *s)).collect();
            // `java.security.cert.X509Certificate`, not `javax`'s.
            for packages in jvm_type_scopes(Lang::Kotlin, text, 0, r) {
                let inside = |(p, _): &(&str, &Symbol)| packages.iter().any(|package| in_jvm_package(p, package));
                if found.iter().any(inside) {
                    found.retain(inside);
                    break;
                }
            }
            found
        };
        receivers.iter().map(of).find(|found| !found.is_empty()).unwrap_or_default()
    };
    let Some((getter, found)) = java_in_kotlin::getters(name).into_iter().find_map(|getter| {
        let found: Vec<_> = methods(&getter).into_iter().filter(|(p, s)| super::java_types::is_getter(index, p, s)).collect();
        (!found.is_empty()).then_some((getter, found))
    }) else {
        return Vec::new();
    };
    let after = text[end..].trim_start();
    let assigned = after.starts_with('=') && !after.starts_with("==");
    let updated = ["+=", "-=", "*=", "/=", "%=", "++", "--"].iter().any(|op| after.starts_with(op));
    let signature = |(path, s): &(&str, &Symbol)| super::java_types::in_kotlin(&index.read_text(path)?, s);
    let mut out = Vec::new();
    if assigned || updated {
        let ty = found.first().and_then(signature).and_then(|s| s.returns);
        out = methods(&java_in_kotlin::setter(&getter)).into_iter().filter(|m| signature(m).is_some_and(|s| s.params.len() == 1 && Some(&s.params[0].1) == ty.as_ref())).collect();
    }
    if out.is_empty() || updated {
        out.splice(0..0, found);
    }
    dedup(out.into_iter().map(|(p, s)| symbol_target(p, Lang::Java, s)).collect())
}

/// Whether the file at `path` declares into `package` (`a/b`), by its
/// folders; `a/Outer` also takes the classes nested in `a/Outer.java`.
pub(super) fn in_jvm_package(path: &str, package: &str) -> bool {
    let path = if path.contains('\\') { std::borrow::Cow::Owned(path.replace('\\', "/")) } else { std::borrow::Cow::Borrowed(path) };
    let ends = |path: &str| path.strip_suffix(package).is_some_and(|before| before.is_empty() || before.ends_with('/'));
    let (parent, file) = path.rsplit_once('/').unwrap_or(("", &path));
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    ends(parent) || ends(&path[..path.len() - (file.len() - stem.len())])
}

/// What `word` at `start` stands for when it is the alias of an
/// `import a.b.Name as word`: the `Name` of that package.
fn aliased_import(index: &ProjectIndex, text: &str, word: &str, start: usize) -> Vec<Target> {
    // Most files have no alias at all; `x.word` is a member's name.
    if !super::file_facts::contains(text, " as ") || text[..start].trim_end().ends_with('.') {
        return Vec::new();
    }
    let facts = super::file_facts::of(Lang::Kotlin, text);
    let Some((_, qualified)) = facts.header().imports.iter().find(|(name, qualified)| name == word && qualified.rsplit('.').next() != Some(word)) else { return Vec::new() };
    let Some((package, name)) = qualified.rsplit_once('.') else { return Vec::new() };
    let package = package.replace('.', "/");
    index
        .symbols_named(name)
        // What a file can import: not a class's own members.
        .filter(|(path, _, s)| (s.kind.is_type() || s.container.is_none()) && s.kind != SymbolKind::Constructor && in_jvm_package(path, &package))
        .map(|(path, entry, s)| symbol_target(path, entry.lang, s))
        .collect()
}

/// What comes before the word at `start` on an `import` or `package` line:
/// "a.b" for `Name` in `import a.b.Name`.
fn import_qualifier(text: &str, start: usize) -> Option<&str> {
    let line = &text[text[..start].rfind('\n').map_or(0, |i| i + 1)..start];
    let line = line.trim_start();
    let rest = line.strip_prefix("import").or_else(|| line.strip_prefix("package"))?.strip_prefix([' ', '\t'])?.trim_start();
    let rest = rest.strip_prefix("static ").unwrap_or(rest).trim_start();
    rest.chars().all(|c| is_word_char(c) || c == '.').then(|| rest.trim_end_matches('.'))
}

/// The package of a JVM `import a.b.Name` whose last segment is the word
/// at `start`, as a path: "a/b".
fn imported_package(text: &str, start: usize, word: &str) -> Option<String> {
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[line_start..start];
    let rest = line.trim_start().strip_prefix("import")?.trim_start();
    let rest = rest.strip_prefix("static ").unwrap_or(rest).trim();
    let package = rest.strip_suffix('.')?;
    let after = &text[start + word.len()..];
    let after = after.split('\n').next().unwrap_or("").trim();
    // `import a.b.Name` or `import a.b.Name as Alias`, not a package segment.
    if !(after.is_empty() || after.starts_with("as ") || after == ";") {
        return None;
    }
    (!package.is_empty() && package.chars().all(|c| is_word_char(c) || c == '.')).then(|| package.replace('.', "/"))
}

/// Whether a library file is one of the hinted ones: its path, without
/// versions and `src` / `lib` levels, contains a hint at a segment start.
/// With `direct`, a package hint ("java/lang/") covers only the files right
/// in it, not its subpackages, as JVM imports do.
fn hinted(path: &str, hints: &[String], direct: bool) -> bool {
    if hints.is_empty() {
        return false;
    }
    let mut normal = String::with_capacity(path.len());
    for segment in path.replace('\\', "/").split('/') {
        if matches!(segment, "src" | "lib" | "library" | "Headers" | "Modules") {
            continue;
        }
        // serde-1.0.219 → serde; module@v1.2.0 → module; Foo.framework → Foo.
        let segment = segment.split('@').next().unwrap_or(segment);
        let segment = match segment.rfind('-') {
            Some(i) if segment[i + 1..].starts_with(|c: char| c.is_ascii_digit()) => &segment[..i],
            _ => segment,
        };
        let segment = segment.strip_suffix(".framework").or_else(|| segment.strip_suffix(".swiftmodule")).unwrap_or(segment);
        normal.push('/');
        normal.push_str(segment);
    }
    hints.iter().any(|h| {
        let at_segment = |i: usize| normal[..i].ends_with('/') && (!(direct && h.ends_with('/')) || !normal[i + h.len()..].contains('/'));
        // Most hints are of other places altogether.
        if direct && h.ends_with('/') {
            let folder = normal.rfind('/').map_or("", |i| &normal[..=i]);
            return folder.strip_suffix(h.as_str()).is_some_and(|before| before.ends_with('/'));
        }
        normal.match_indices(h.as_str()).any(|(i, _)| at_segment(i))
    })
}

fn shared_prefix(a: &str, b: &str) -> usize {
    a.split('/').zip(b.split('/')).take_while(|(x, y)| x == y).count()
}

fn dedup(targets: Vec<Target>) -> Vec<Target> {
    let mut seen = HashSet::new();
    targets.into_iter().filter(|t| seen.insert((t.path.clone(), t.line, t.col))).collect()
}

/// One Find Usages hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub path: String,
    pub line: u32,
    pub col: u32,
    pub text: String,
    /// "Rust", "JNI", "declaration", …
    pub group: String,
}

/// Where a usage is in its row's text: the byte range, in `text` (the
/// usage's line with its whitespace trimmed), of `word` at UTF-16 `col` of
/// the file's `line`. When the word isn't right there (an `R.string.x`
/// reference found from its start), its first whole-word occurrence after
/// `col`; failing that, the name at `col` (a getter of a property). None
/// when `text` isn't that line any more.
pub fn usage_range(line: &str, text: &str, col: u32, word: &str) -> Option<std::ops::Range<usize>> {
    if line.trim() != text {
        return None;
    }
    let lead = line.len() - line.trim_start().len();
    let mut units = 0;
    let at = line.char_indices().find(|(_, c)| {
        let found = units >= col as usize;
        units += c.len_utf16();
        found
    })?.0;
    let whole = |i: usize| !line[..i].chars().next_back().is_some_and(is_word_char) && !line[i + word.len()..].chars().next().is_some_and(is_word_char);
    let start = if word.is_empty() { None } else { line[at..].match_indices(word).map(|(i, _)| at + i).find(|&i| whole(i)) };
    let range = match start {
        Some(i) if i == at || !line[at..i].contains(char::is_whitespace) => i..i + word.len(),
        _ => {
            let end = line[at..].find(|c: char| !is_word_char(c)).map_or(line.len(), |e| at + e);
            if end == at {
                return None;
            }
            at..end
        }
    };
    (range.start >= lead && range.end <= lead + text.len()).then(|| range.start - lead..range.end - lead)
}

/// `usage_range` for each of `usages`, reading each file once.
pub fn usage_ranges(root: &Path, usages: &[Usage], word: &str) -> Vec<Option<std::ops::Range<usize>>> {
    let mut files: std::collections::HashMap<&str, Option<String>> = std::collections::HashMap::new();
    usages
        .iter()
        .map(|u| {
            let source = files.entry(u.path.as_str()).or_insert_with(|| std::fs::read_to_string(root.join(&u.path)).ok());
            let line = source.as_deref()?.lines().nth(u.line as usize)?;
            usage_range(line, &u.text, u.col, word)
        })
        .collect()
}

/// Find Usages: whole-word occurrences in indexed source files (via
/// `git grep`), plus the other side of any bridge the symbol crosses.
pub fn usages(index: &ProjectIndex, root: &Path, word: &str, lang: Option<Lang>) -> Vec<Usage> {
    usages_with(index, root, word, lang, &HashMap::new())
}

/// [`usages`], with the open files' texts (`open`, by path: the editors',
/// unsaved changes and all) read rather than the saved files, as IntelliJ
/// searches documents.
pub fn usages_with(index: &ProjectIndex, root: &Path, word: &str, lang: Option<Lang>, open: &HashMap<String, String>) -> Vec<Usage> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    // The symbol's own language family lists first.
    let family: Vec<Lang> = lang.map(|l| l.family().to_vec()).unwrap_or_default();

    // Bridges: every site whose key mentions this name on either side.
    let mut keys: HashSet<String> = HashSet::new();
    for entry in index.files.values() {
        for b in entry.bridges.iter().filter(|b| b.name == word || b.via.as_deref() == Some(word)) {
            keys.insert(b.key.clone());
        }
    }
    for key in &keys {
        for (p, e, b) in index.bridges_keyed(key) {
            if seen.insert((p.to_owned(), b.line)) {
                let text = match open.get(p) {
                    Some(text) => text.lines().nth(b.line as usize).map(|l| l.trim().to_owned()).unwrap_or_default(),
                    None => line_of(root, p, b.line),
                };
                out.push(Usage { path: p.to_owned(), line: b.line, col: b.col, text, group: format!("{} ({})", b.label(), e.lang.name()) });
            }
        }
    }

    // Hits per indexed file, in git's order: (0-based line, byte column, line text).
    let mut groups: Vec<(&str, &super::store::FileEntry, Vec<(u32, usize, String)>)> = Vec::new();
    let found = super::word_search::search(root, &[word], true, super::word_search::Print::Columns, &[]);
    for line in found.lines() {
        let mut parts = line.splitn(4, ':');
        let (Some(path), Some(l), Some(c), Some(text)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
        if open.contains_key(path) {
            continue;
        }
        let Some((path, entry)) = index.files.get_key_value(path) else { continue };
        let (Ok(l), Ok(c)) = (l.parse::<u32>(), c.parse::<u32>()) else { continue };
        // git reports the first match's byte column; the line's later
        // ones are usages too (`foo(foo)`).
        let first = (c.saturating_sub(1) as usize).min(text.len());
        let hits = word_columns(text, word, first, templates(entry.lang)).map(|col| (l.saturating_sub(1), col, text.to_owned()));
        match groups.last_mut() {
            Some((p, _, found)) if *p == path.as_str() => found.extend(hits),
            _ => groups.push((path.as_str(), entry, hits.collect())),
        }
    }
    // The open files' hits, from their texts.
    for (open, text) in open {
        if let Some((path, entry)) = index.files.get_key_value(open) {
            let hits: Vec<(u32, usize, String)> = text
                .lines()
                .enumerate()
                .flat_map(|(l, line)| word_columns(line, word, 0, templates(entry.lang)).map(move |c| (l as u32, c, line.to_owned())))
                .collect();
            if !hits.is_empty() {
                groups.push((path.as_str(), entry, hits));
            }
        }
    }
    // Each file's comments and string literals: text there isn't a usage.
    // Files are read and scanned on every core.
    let usages_in = |path: &str, entry: &super::store::FileEntry, hits: &[(u32, usize, String)]| {
        let source = match open.get(path) {
            Some(text) => text.to_owned(),
            None => std::fs::read_to_string(root.join(path)).unwrap_or_default(),
        };
        usages_in_file(&source, path, entry, hits, word)
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8).min(groups.len().max(1));
    let mut per_file: Vec<(usize, Vec<Usage>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((path, entry, hits)) = groups.get(i) else { break };
                        done.push((i, usages_in(path, entry, hits)));
                    }
                    done
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    per_file.sort_by_key(|(i, _)| *i);
    // `import a.b.word as Other`: that file's uses of `Other` are `word`'s.
    let aliased: Vec<Usage> = groups
        .iter()
        .filter(|(_, entry, _)| entry.lang == Lang::Kotlin)
        .flat_map(|(path, entry, hits)| {
            let aliases: Vec<&str> = hits.iter().filter_map(|(_, _, line)| alias_of(line, word)).collect();
            if aliases.is_empty() {
                return Vec::new();
            }
            let source = open.get(*path).cloned().unwrap_or_else(|| std::fs::read_to_string(root.join(path)).unwrap_or_default());
            aliases
                .into_iter()
                .flat_map(|alias| {
                    let hits: Vec<(u32, usize, String)> = source
                        .lines()
                        .enumerate()
                        // The import itself is listed for `word`.
                        .filter(|(_, line)| !line.trim_start().starts_with("import "))
                        .flat_map(|(l, line)| word_columns(line, alias, 0, true).map(move |c| (l as u32, c, line.to_owned())))
                        .collect();
                    usages_in_file(&source, path, entry, &hits, alias)
                })
                .collect()
        })
        .collect();
    // A line a bridge listed already isn't listed again.
    for usage in per_file.into_iter().flat_map(|(_, u)| u).chain(aliased) {
        if !seen.contains(&(usage.path.clone(), usage.line)) {
            out.push(usage);
        }
    }
    let rank = |u: &Usage| {
        let lang = index.files.get(&u.path).map(|e| e.lang);
        (u.group != "Declarations", !lang.is_some_and(|l| family.contains(&l)))
    };
    out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.group.cmp(&b.group)).then(a.path.cmp(&b.path)).then(a.line.cmp(&b.line)).then(a.col.cmp(&b.col)));
    out
}

/// The alias `line` gives `word`: `Other` of `import a.b.word as Other`.
fn alias_of<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let (path, alias) = line.trim().strip_prefix("import ")?.split_once(" as ")?;
    let alias = alias.split(|c: char| !is_word_char(c)).next()?;
    (path.trim().trim_matches('`').rsplit('.').next() == Some(word) && !alias.is_empty() && alias != word).then_some(alias)
}

/// Whether `line` declares `word` with a `private` modifier before it
/// (Kotlin / Java: `private var count = 0`, `private static int count;`).
pub fn declared_private(line: &str, word: &str) -> bool {
    declared_with(line, word, "private")
}

/// Whether `line` declares `word` with the `modifier` keyword before it.
pub fn declared_with(line: &str, word: &str, modifier: &str) -> bool {
    word_columns(line, word, 0, false).next().is_some_and(|at| line[..at].split(|c: char| !is_word_char(c)).any(|w| w == modifier))
}

/// The Gradle module a project file is in: its nearest folder (below
/// `root`) with a `build.gradle(.kts)`, "" for the root project. Folders
/// are looked up once per `cache`.
pub fn gradle_module(root: &std::path::Path, path: &str, cache: &mut std::collections::HashMap<String, bool>) -> String {
    let mut dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    while !dir.is_empty() {
        let module = *cache
            .entry(dir.to_owned())
            .or_insert_with(|| ["build.gradle", "build.gradle.kts"].iter().any(|f| root.join(dir).join(f).is_file()));
        if module {
            return dir.to_owned();
        }
        dir = dir.rsplit_once('/').map_or("", |(d, _)| d);
    }
    String::new()
}

/// Byte columns of `word`'s whole-word occurrences in `line`, from `from`.
/// Whether the language's strings name things after a `$`: Kotlin's and
/// Dart's `"$name"`.
fn templates(lang: Lang) -> bool {
    matches!(lang, Lang::Kotlin | Lang::Dart)
}

fn word_columns<'a>(line: &'a str, word: &'a str, from: usize, templates: bool) -> impl Iterator<Item = usize> + 'a {
    let from = from.min(line.len());
    line[from..]
        .match_indices(word)
        .map(move |(i, _)| from + i)
        .filter(move |&i| !word.is_empty() && !line[..i].chars().next_back().is_some_and(|c| is_word_char(c) && !(templates && c == '$')) && !line[i + word.len()..].chars().next().is_some_and(is_word_char))
}

/// The usages among `hits` (0-based line, byte column, line text) in one
/// file: not in its comments or strings but where a doc comment refers to
/// something, its declarations marked.
fn usages_in_file(source: &str, path: &str, entry: &super::store::FileEntry, hits: &[(u32, usize, String)], word: &str) -> Vec<Usage> {
    let starts: Vec<usize> = std::iter::once(0).chain(source.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let skip = comments_and_strings(source, entry.lang);
    // Lines declaring `word`: the UTF-16 columns of the names.
    let mut declared: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for s in entry.symbols.iter().filter(|s| s.name == word) {
        declared.entry(s.line).or_default().push(s.col);
    }
    // UTF-16 columns of `word`'s whole-word occurrences in `line`.
    let text_cols = |line: &'_ str, word: &'_ str| word_columns(line, word, 0, templates(entry.lang)).map(|b| line[..b].encode_utf16().count() as u32).collect::<Vec<_>>().into_iter();
    let mut out = Vec::new();
    for (line0, byte_col, text) in hits {
        if entry.lang == Lang::Kotlin && (kotlin_soft_keyword(text, *byte_col, word) || not_the_name(text, *byte_col, word)) {
            continue;
        }
        if let Some(start) = starts.get(*line0 as usize) {
            let at = start + byte_col;
            if skip.binary_search_by(|r| if r.end <= at { std::cmp::Ordering::Less } else if r.start > at { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }).is_ok() && !super::doc_references::is_at(entry.lang, source, at) {
                continue;
            }
        }
        let col = text.get(..*byte_col).map_or(0, |s| s.encode_utf16().count() as u32);
        // The declared name itself; on a line with several occurrences
        // (`fun foo(foo: Int)`) the one at the symbol's column, or the
        // first when no occurrence is at it.
        let declared = declared.get(line0);
        let is_decl = declared.is_some_and(|cols| cols.contains(&col) || !text_cols(text, word).any(|c| cols.contains(&c)) && !text[..*byte_col].contains(word));
        let group = if is_decl { "Declarations".to_owned() } else { entry.lang.name().to_owned() };
        out.push(Usage { path: path.to_owned(), line: *line0, col, text: text.trim().to_owned(), group });
    }
    out
}

/// Whether `word` at byte `at` of a Kotlin `line` isn't that name: only a
/// part of one in backticks (the `user` of `` `loads the user` ``), or the
/// keyword of its spelling (`is` without them).
fn not_the_name(line: &str, at: usize, word: &str) -> bool {
    match line.contains('`').then(|| quoted_at(line, at)).flatten() {
        Some(name) => name != (at..at + word.len()),
        None => crate::domain::rename::is_kotlin_keyword(word),
    }
}

/// Kotlin soft keywords spelled like a name, at byte `at` of `line`: an
/// annotation's use-site target (`@get:Rule`, `@field:Json`) and a
/// property's accessor (`get() = …`, `set(value) { … }`, `private set`).
/// Neither refers to a symbol of that name.
pub fn kotlin_soft_keyword(line: &str, at: usize, word: &str) -> bool {
    let (Some(before), Some(after)) = (line.get(..at), line.get(at + word.len()..)) else { return false };
    if before.ends_with('@') && after.starts_with(':') {
        return true;
    }
    if word != "get" && word != "set" {
        return false;
    }
    let before = before.trim_end();
    // An accessor follows its property's declaration or its own modifiers.
    const MODIFIERS: [&str; 9] = ["private", "protected", "internal", "public", "override", "open", "final", "inline", "external"];
    let last = before.rsplit(char::is_whitespace).next().unwrap_or("");
    let modified = MODIFIERS.contains(&last) || last.starts_with('@') && !last.contains('(');
    let declared = before.split_whitespace().any(|t| t == "val" || t == "var");
    if !(before.is_empty() || modified || declared) || before.ends_with(['.', ':', '?']) {
        return false;
    }
    let after = after.trim_start();
    let Some(params) = after.strip_prefix('(') else {
        // `private set`: no body.
        return modified && (after.is_empty() || after.starts_with("//"));
    };
    let Some(close) = params.find(')') else { return false };
    let rest = params[close + 1..].trim_start();
    rest.starts_with('{') || rest.starts_with(':') || rest.starts_with('=') && !rest.starts_with("==")
}

/// Every whole-word occurrence of `word` in the project's indexed files,
/// each marked as code or in a comment or string: what Rename changes.
pub fn rename_hits(index: &ProjectIndex, root: &Path, word: &str) -> Vec<crate::domain::rename::Occurrence> {
    let found = super::word_search::search(root, &[word], true, super::word_search::Print::Files, &[]);
    let mut out = Vec::new();
    for path in found.lines() {
        let Some(entry) = index.files.get(path) else { continue };
        let Some(text) = index.read_text(path) else { continue };
        out.extend(occurrences_in(path, &text, entry.lang, word));
    }
    out
}

/// Tells whether a use of a name refers to the symbol declared at
/// `declaration`:`line` or to another of the same name (another class's
/// `add`, a parameter or local), as Android Studio's refactorings find
/// only the symbol's references. A use counts as the symbol's unless Go
/// to Declaration resolves it only to unrelated declarations; members of
/// the declaring type's supertypes and subtypes (overrides) and a class's
/// constructors count as the symbol's.
pub struct SameSymbol<'a> {
    index: &'a ProjectIndex,
    declaration: String,
    line: u32,
    word: String,
    is_type: bool,
    is_constructor: bool,
    owner: Option<String>,
    /// The declaring type's full container (`Outer.Repo`).
    container: Option<String>,
    /// The class without a name declaring it: where, and what it extends.
    nameless: Option<(u32, u32, Vec<String>)>,
    chains: std::collections::HashMap<String, Vec<String>>,
    /// Java / Kotlin: the declarations above a class, per (file, line).
    above: std::collections::HashMap<(String, u32), std::collections::HashSet<(String, u32)>>,
    packages: std::collections::HashMap<String, String>,
    /// Whether ours is a Kotlin constructor parameter (`class A(val x: Int)`),
    /// which named arguments (`A(x = 1)`, `copy(x = 2)`) name; worked out
    /// on first need.
    constructor_parameter: Option<bool>,
    /// Where on `line` the declaration's name is.
    column: Option<u32>,
}

fn owner_of(container: &Option<String>) -> Option<String> {
    container.as_deref().map(|c| c.rsplit(['.', ':']).next().unwrap_or(c).to_owned())
}

impl<'a> SameSymbol<'a> {
    /// None when nothing named `word` is declared there.
    pub fn new(index: &'a ProjectIndex, declaration: &str, line: u32, word: &str) -> Option<Self> {
        let entry = index.file(declaration)?;
        let ours = entry.symbols.iter().find(|s| s.name == word && s.line == line)?;
        let nameless = entry.anonymous_of(ours).map(|a| (a.class.line, a.class.col, a.class.supers.clone()));
        Some(SameSymbol { nameless, index, declaration: declaration.to_owned(), line, word: word.to_owned(), is_type: ours.kind.is_type(), is_constructor: ours.kind == SymbolKind::Constructor, owner: owner_of(&ours.container), container: ours.container.clone(), chains: Default::default(), above: Default::default(), packages: Default::default(), constructor_parameter: None, column: Some(ours.col) })
    }

    fn chain(&mut self, ty: &str) -> Vec<String> {
        let index = self.index;
        self.chains
            .entry(ty.to_owned())
            .or_insert_with(|| {
                let supers: Vec<String> = index.symbols_named(ty).filter(|(_, _, s)| s.kind.is_type()).flat_map(|(_, _, s)| s.supers.clone()).collect();
                super::special::super_chain(index, &supers)
            })
            .clone()
    }

    /// Whether the class at `below` (file, line) has the one at `above`
    /// among its supertypes.
    fn below(&mut self, below: (&str, u32), above: (&str, u32)) -> bool {
        let index = self.index;
        let found = self.above.entry((below.0.to_owned(), below.1)).or_insert_with(|| super::hierarchy::declarations_above(index, below.0, below.1));
        found.contains(&(above.0.to_owned(), above.1))
    }

    /// The package a project file declares.
    fn package(&mut self, path: &str) -> String {
        let index = self.index;
        self.packages.entry(path.to_owned()).or_insert_with(|| index.read_text(path).map(|t| crate::domain::debugger::package_of(&t)).unwrap_or_default()).clone()
    }

    /// Whether a type named like ours, declared as `container` in `path`,
    /// is our type and not a same-named one of another package or outer
    /// class.
    fn same_type(&mut self, path: &str, container: &Option<String>) -> bool {
        if container != &self.container {
            return false;
        }
        let declaration = self.declaration.clone();
        path == declaration || self.package(path) == self.package(&declaration)
    }

    /// The member at a place, of `container`, stands for ours: the same
    /// type's, or one's above or below it.
    fn related(&mut self, path: &str, at: (u32, u32), container: &Option<String>) -> bool {
        // Names first, as they are cheap; two classes can share one, so
        // Java and Kotlin ones are then checked by their declarations.
        // Two app modules' classes of one name, neither seeing the other,
        // are two classes.
        let apart = !self.index.modules.visible(path, &self.declaration) && !self.index.modules.visible(&self.declaration, path);
        !apart && self.related_by_name(path, at, container) && self.related_by_declaration(path, at, container) != Some(false)
    }

    /// None when the two classes can't be found.
    fn related_by_declaration(&mut self, path: &str, (line, col): (u32, u32), container: &Option<String>) -> Option<bool> {
        let jvm = |p: &str| p.ends_with(".java") || p.ends_with(".kt");
        if !jvm(path) || !jvm(&self.declaration) {
            return None;
        }
        let index = self.index;
        let theirs = index.file(path).filter(|e| !e.anonymous.is_empty()).and_then(|e| e.anonymous_of(e.symbols.iter().find(|s| (s.line, s.col) == (line, col) && s.name == self.word)?));
        let class = |path: &str, line: u32, owner: Option<String>| owner.and_then(|owner| super::hierarchy::class_around(index, path, line, &owner));
        let their_line = theirs.map(|a| a.class.line).or_else(|| class(path, line, owner_of(container)))?;
        let declaration = self.declaration.clone();
        let our_line = self.nameless.as_ref().map(|n| n.0).or_else(|| class(&declaration, self.line, self.owner.clone()))?;
        let (their_class, our_class) = ((path, their_line), (declaration.as_str(), our_line));
        Some(match (theirs, &self.nameless) {
            (Some(a), Some((_, col, _))) => their_class == our_class && a.class.col == *col,
            // Nothing extends a class without a name.
            (Some(_), None) => self.below(their_class, our_class),
            (None, Some(_)) => self.below(our_class, their_class),
            (None, None) => owner_of(container) == self.owner && self.same_type(path, container) || self.below(their_class, our_class) || self.below(our_class, their_class),
        })
    }

    fn related_by_name(&mut self, path: &str, (line, col): (u32, u32), container: &Option<String>) -> bool {
        let index = self.index;
        let theirs = index.file(path).filter(|e| !e.anonymous.is_empty()).and_then(|e| e.anonymous_of(e.symbols.iter().find(|s| (s.line, s.col) == (line, col) && s.name == self.word)?));
        let above = |supers: &[String], class: Option<String>| class.is_some_and(|class| super::special::super_chain(index, supers).contains(&class));
        match (theirs, &self.nameless) {
            (None, None) => {}
            (Some(a), None) => return above(&a.class.supers, self.owner.clone()),
            (None, Some((_, _, supers))) => return above(supers, owner_of(container)),
            // Nothing extends either.
            (Some(a), Some((line, col, _))) => return path == self.declaration && (a.class.line, a.class.col) == (*line, *col),
        }
        match (owner_of(container), self.owner.clone()) {
            (Some(a), Some(b)) if a == b => self.same_type(path, container),
            (Some(a), Some(b)) => self.chain(&a).contains(&b) || self.chain(&b).contains(&a),
            _ => false,
        }
    }

    /// A class's constructors are the class.
    fn constructor_of_ours(&self, path: &str, kind: SymbolKind, container: &Option<String>) -> bool {
        self.is_type && kind == SymbolKind::Constructor && path == self.declaration && owner_of(container).as_deref() == Some(self.word.as_str())
    }

    fn describe(&self, container: &Option<String>) -> String {
        owner_of(container).map_or_else(|| self.word.clone(), |c| format!("{c}.{}", self.word))
    }

    /// The other declarations that override ours or that ours overrides:
    /// same-named functions of the types above and below its own (path,
    /// line, column).
    pub fn overrides(&mut self) -> Vec<(String, u32, u32)> {
        if self.is_type || self.is_constructor {
            return Vec::new();
        }
        let index = self.index;
        let mut out = Vec::new();
        for (p, e, s) in index.symbols_named(&self.word) {
            let function = matches!(s.kind, SymbolKind::Function | SymbolKind::Method);
            if !function || (p == self.declaration && s.line == self.line) || ProjectIndex::is_external(p) {
                continue;
            }
            // Overloads of the same class.
            let same_class = match (e.anonymous_of(s), &self.nameless) {
                (None, None) => owner_of(&s.container) == self.owner,
                (Some(a), Some((line, col, _))) => p == self.declaration && (a.class.line, a.class.col) == (*line, *col),
                _ => false,
            };
            if same_class {
                continue;
            }
            if self.related(p, (s.line, s.col), &s.container) {
                out.push((p.to_owned(), s.line, s.col));
            }
        }
        out
    }

    /// What the name at `offset` in `path` (a Java or Kotlin file of the
    /// project) refers to when it isn't ours; None when it is ours or
    /// can't be told.
    /// Whether Go to Declaration's target is this declaration.
    fn is_ours(&self, t: &Target) -> bool {
        let kind = self.index.file(&t.path).and_then(|e| e.symbols.iter().find(|s| s.line == t.line && s.col == t.col)).map(|s| s.kind);
        (t.path == self.declaration && t.line == self.line)
            || kind.is_some_and(|k| self.constructor_of_ours(&t.path, k, &t.container))
            // `new A(…)` names the class: ours when we're one of its constructors.
            || self.is_constructor && t.path == self.declaration && kind.is_some_and(|k| k.is_type()) && self.owner.as_deref() == Some(self.word.as_str())
    }

    /// Whether the name at `offset` surely is this declaration (`other.x`
    /// whose receiver's type has it): true when every declaration it can
    /// go to is this one, false when none is, none when it can't be told.
    pub fn names_ours(&mut self, path: &str, text: &str, offset: usize) -> Option<bool> {
        let lang = self.index.file(path)?.lang;
        let targets = definitions(self.index, path, lang, text, offset);
        if targets.is_empty() {
            return None;
        }
        let ours = targets.iter().filter(|t| self.is_ours(t)).count();
        match ours {
            0 => Some(false),
            n if n == targets.len() => Some(true),
            _ => None,
        }
    }

    /// Whether ours is declared as a Kotlin primary constructor's parameter.
    fn is_constructor_parameter(&mut self) -> bool {
        if let Some(known) = self.constructor_parameter {
            return known;
        }
        let index = self.index;
        let known = (|| {
            let entry = index.file(&self.declaration)?;
            if entry.lang != Lang::Kotlin {
                return Some(false);
            }
            let ours = entry.symbols.iter().find(|s| s.name == self.word && s.line == self.line)?;
            let text = index.read_text(&self.declaration)?;
            let at = crate::domain::rename::offset_of(&text, ours.line, ours.col)?;
            let tree = super::symbols::parse(Lang::Kotlin, &text)?;
            let mut node = tree.root_node().node_at(at, at);
            for _ in 0..4 {
                let n = node?;
                if n.kind() == "class_parameter" {
                    return Some(true);
                }
                node = n.parent();
            }
            Some(false)
        })()
        .unwrap_or(false);
        self.constructor_parameter = Some(known);
        known
    }

    pub fn other_at(&mut self, path: &str, text: &str, offset: usize) -> Option<String> {
        let index = self.index;
        let entry = index.file(path)?;
        let lang = entry.lang;
        if !matches!(lang, Lang::Java | Lang::Kotlin) {
            return None;
        }
        let (line, col) = position(text, offset);
        // The declaration's own name; another on its line is looked at
        // (`fun Post(post: Post)`: the type isn't the function).
        if path == self.declaration && line == self.line && self.column.is_none_or(|c| c == col) {
            return None;
        }
        // `f(x = 1)` names f's parameter, not a property `x`.
        if lang == Lang::Kotlin && is_named_argument(text, offset, self.word.len()) && !self.is_constructor_parameter() {
            return Some("a parameter (named argument)".into());
        }
        if let Some(local) = super::locals::resolve(lang, text, offset).filter(|l| !l.member) {
            return Some(if local.type_parameter { "a type parameter" } else { "a parameter or local variable" }.into());
        }
        // Another declaration of the name: an override, or another symbol.
        if let Some(s) = entry.symbols.iter().find(|s| s.name == self.word && s.line == line && s.col == col) {
            let ours = self.constructor_of_ours(path, s.kind, &s.container) || !self.is_type && !s.kind.is_type() && self.related(path, (line, col), &s.container);
            return (!ours).then(|| self.describe(&s.container));
        }
        let targets = definitions(index, path, lang, text, offset);
        if targets.iter().any(|t| self.is_ours(t)) {
            return None;
        }
        // Resolved to another overload beside ours: a call of that one.
        if let [only] = &targets[..]
            && !self.is_type
            && !self.is_constructor
            && only.path == self.declaration
            && only.line != self.line
            && only.container == self.container
            && index.file(&self.declaration).is_some_and(|e| {
                let callable = |line: u32| e.symbols.iter().any(|s| s.line == line && s.name == self.word && s.kind.is_callable());
                callable(only.line) && callable(self.line)
            })
        {
            return Some("another overload".into());
        }
        if targets.is_empty() {
            // The label of a call to something we don't see (a library's).
            if lang == Lang::Kotlin && is_named_argument(text, offset, self.word.len()) {
                return Some("a parameter (named argument)".into());
            }
            // Only a word, in a doc comment.
            return super::doc_references::is_at(lang, text, offset).then(|| "an unresolved name".into());
        }
        let related = targets.iter().any(|t| self.related(&t.path, (t.line, t.col), &t.container));
        // Constructors aren't inherited: another class's of the same name is another symbol.
        (self.is_type || self.is_constructor || !related).then(|| self.describe(&targets[0].container))
    }
}

/// Drops from `found` the uses of `word` that are another symbol's than the
/// one declared at `line` of `declaration`, as IntelliJ finds references; the
/// files, read by `read`, are shared among the cores. False when nothing named
/// `word` is declared there, `found` as it was.
pub fn retain_same(index: &ProjectIndex, declaration: &str, line: u32, word: &str, read: &(dyn Fn(&str) -> Option<String> + Sync), progress: &SearchProgress, found: &mut Vec<Usage>) -> bool {
    if SameSymbol::new(index, declaration, line, word).is_none() {
        return false;
    }
    let mut by_file: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, usage) in found.iter().enumerate() {
        by_file.entry(usage.path.as_str()).or_default().push(i);
    }
    let files: Vec<(&str, Vec<usize>)> = by_file.into_iter().collect();
    progress.total.store(files.len(), std::sync::atomic::Ordering::Relaxed);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8).min(files.len().max(1));
    let others: HashSet<usize> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut others = Vec::new();
                    let _trees = super::file_facts::keep_trees();
                    let Some(mut same) = SameSymbol::new(index, declaration, line, word) else { return others };
                    while let Some((path, uses)) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        if progress.cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                            break;
                        }
                        progress.done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(text) = read(path) else { continue };
                        let _facts = super::file_facts::keep(&text);
                        let (other, ours): (Vec<usize>, Vec<usize>) = uses.iter().copied().partition(|&i| {
                            let usage = &found[i];
                            crate::domain::rename::offset_of(&text, usage.line, usage.col).is_some_and(|at| same.other_at(path, &text, at).is_some())
                        });
                        others.extend(other);
                        if let Ok(mut so_far) = progress.found.lock() {
                            so_far.extend(ours.into_iter().map(|i| found[i].clone()));
                        }
                    }
                    others
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    let mut i = 0;
    found.retain(|_| {
        i += 1;
        !others.contains(&(i - 1))
    });
    true
}

/// Whether the name at `offset` (`len` bytes) in Kotlin `text` is a named
/// argument's label: `(` or `,` before it and a lone `=` after it.
fn is_named_argument(text: &str, offset: usize, len: usize) -> bool {
    let after = text.get(offset + len..).unwrap_or("").trim_start_matches([' ', '\t']);
    let before = text[..offset].trim_end();
    after.starts_with('=') && !after.starts_with("==") && (before.ends_with('(') || before.ends_with(','))
}

/// How far a Find Usages is in telling which of the word's uses are the
/// symbol's, the slow part, and those it has told are; `cancelled` stops it.
#[derive(Default)]
pub struct SearchProgress {
    pub done: std::sync::atomic::AtomicUsize,
    pub total: std::sync::atomic::AtomicUsize,
    pub cancelled: std::sync::atomic::AtomicBool,
    /// The uses of the files checked so far, in the order checked.
    pub found: std::sync::Mutex<Vec<Usage>>,
}

/// Marks the code occurrences that name another symbol of the same name
/// than the one declared at `declaration`:`line` (see [`SameSymbol`]), as
/// Android Studio leaves them out of a rename. Where a doc comment refers
/// to it is code; the rest of a comment is only text.
pub fn mark_other_symbols(index: &ProjectIndex, _root: &Path, declaration: &str, line: u32, word: &str, occurrences: &mut [crate::domain::rename::Occurrence]) {
    let Some(mut same) = SameSymbol::new(index, declaration, line, word) else { return };
    let mut texts: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    for o in occurrences {
        let text = texts.entry(o.path.clone()).or_insert_with(|| index.read_text(&o.path));
        let Some(text) = text.as_deref() else { continue };
        let Some(offset) = crate::domain::rename::offset_of(text, o.line, o.col) else { continue };
        if o.code {
            o.other = same.other_at(&o.path, text, offset);
        } else if index.file(&o.path).is_some_and(|e| super::doc_references::is_at(e.lang, text, offset)) {
            o.code = same.other_at(&o.path, text, offset).is_none();
        }
    }
}

/// The whole-word occurrences of `word` in one file's text.
pub fn occurrences_in(path: &str, text: &str, lang: Lang, word: &str) -> Vec<crate::domain::rename::Occurrence> {
    let mut lines = text.split('\n').enumerate();
    let mut line_start = 0;
    let mut current = lines.next();
    occurrence_ranges(text, lang, word)
        .into_iter()
        .filter_map(|(range, code)| {
            // Walk the lines alongside the (ordered) ranges.
            while let Some((_, line)) = current {
                if range.start <= line_start + line.len() {
                    break;
                }
                line_start += line.len() + 1;
                current = lines.next();
            }
            let (n, line) = current?;
            let at = range.start - line_start;
            let col = line[..at].encode_utf16().count() as u32;
            Some(crate::domain::rename::Occurrence { path: path.to_owned(), line: n as u32, col, text: line.trim().to_owned(), code, other: None })
        })
        .collect()
}

/// The byte ranges of the whole-word occurrences of `word` in `text`, in
/// order, each with whether it is in code (not a comment or string).
pub fn occurrence_ranges(text: &str, lang: Lang, word: &str) -> Vec<(std::ops::Range<usize>, bool)> {
    let skip = comments_and_strings(text, lang);
    let mut out = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        for (at, _) in line.match_indices(word) {
            let before = line[..at].chars().next_back();
            let after = line[at + word.len()..].chars().next();
            // Kotlin's and Dart's `"$name"` template refers to it.
            let template = before == Some('$') && matches!(lang, Lang::Kotlin | Lang::Dart);
            if before.is_some_and(is_word_char) && !template || after.is_some_and(is_word_char) {
                continue;
            }
            if lang == Lang::Kotlin && (kotlin_soft_keyword(line, at, word) || not_the_name(line, at, word)) {
                continue;
            }
            let offset = start + at;
            // `skip` is ordered, so the one that could hold it is found by bisection.
            let i = skip.partition_point(|r| r.end <= offset);
            let code = !skip.get(i).is_some_and(|r| r.start <= offset);
            out.push((offset..offset + word.len(), code));
        }
        start += line.len() + 1;
    }
    out
}

/// Usages of `word` in library files (absolute paths), as IntelliJ's
/// "Project and Libraries" scope adds them when searching from a library.
pub fn library_usages(index: &ProjectIndex, files: &[String], word: &str) -> Vec<Usage> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let mut found: Vec<(usize, Vec<Usage>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(path) = files.get(i) else { break };
                        let Some(entry) = index.file(path) else { continue };
                        let Ok(text) = std::fs::read_to_string(path) else { continue };
                        if !text.contains(word) {
                            continue;
                        }
                        let mut hits = Vec::new();
                        for (n, line) in text.lines().enumerate() {
                            hits.extend(word_columns(line, word, 0, templates(entry.lang)).map(|at| (n as u32, at, line.to_owned())));
                        }
                        done.push((i, usages_in_file(&text, path, entry, &hits, word)));
                    }
                    done
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    found.sort_by_key(|(i, _)| *i);
    found.into_iter().flat_map(|(_, u)| u).collect()
}

/// Byte ranges of the comments and string literals in `text`, in order.
/// Interpolated code (`"$name"`, `"${x}"`, Swift's `"\(x)"`, JS's
/// `` `${x}` ``) stays code. A lexical pass, good enough for Find Usages.
pub fn comments_and_strings(text: &str, lang: Lang) -> Vec<std::ops::Range<usize>> {
    let b = text.as_bytes();
    let hash_comments = lang == Lang::Python;
    let slash_comments = lang != Lang::Python;
    // Single quotes delimit strings here; elsewhere a short char literal.
    let quote_strings = matches!(lang, Lang::Python | Lang::Dart | Lang::JavaScript | Lang::TypeScript | Lang::Tsx | Lang::V);
    let dollar = matches!(lang, Lang::Kotlin | Lang::Dart);
    let mut out = Vec::new();
    let mut i = 0;
    // Push a non-code range, leaving out interpolated parts.
    let push = |out: &mut Vec<std::ops::Range<usize>>, start: usize, end: usize, holes: &[std::ops::Range<usize>]| {
        let mut from = start;
        for h in holes {
            if h.start > from {
                out.push(from..h.start);
            }
            // The strings in the code itself: `"${names.joinToString(", ")}"`.
            if b[h.clone()].iter().any(|c| matches!(c, b'"' | b'\'' | b'`' | b'/' | b'#')) {
                out.extend(comments_and_strings(&text[h.clone()], lang).into_iter().map(|r| h.start + r.start..h.start + r.end));
            }
            from = h.end;
        }
        if end > from {
            out.push(from..end);
        }
    };
    while i < b.len() {
        let c = b[i];
        if slash_comments && c == b'/' && b.get(i + 1) == Some(&b'/') || hash_comments && c == b'#' {
            let end = text[i..].find('\n').map_or(b.len(), |n| i + n);
            out.push(i..end);
            i = end;
        } else if slash_comments && c == b'/' && b.get(i + 1) == Some(&b'*') {
            let end = text[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2);
            out.push(i..end);
            i = end;
        } else if c == b'"' || c == b'`' && matches!(lang, Lang::Go | Lang::JavaScript | Lang::TypeScript | Lang::Tsx) || c == b'\'' && quote_strings {
            let triple = c != b'`' && text[i..].starts_with(if c == b'"' { "\"\"\"" } else { "\'\'\'" });
            let raw_prefix = lang == Lang::Rust && i > 0 && (b[i - 1] == b'r' || b[i - 1] == b'#');
            let delim = if triple { 3 } else { 1 };
            let mut j = i + delim;
            let mut holes = Vec::new();
            let escapes = c != b'`' || lang != Lang::Go;
            loop {
                if j >= b.len() {
                    break;
                }
                if triple && b[j..].starts_with(&b[i..i + 3]) {
                    j += 3;
                    break;
                }
                if !triple && b[j] == c {
                    j += 1;
                    break;
                }
                if !triple && b[j] == b'\n' && c != b'`' && !raw_prefix {
                    break;
                }
                if escapes && !raw_prefix && b[j] == b'\\' {
                    // Swift's `\(expr)` interpolation.
                    if lang == Lang::Swift && b.get(j + 1) == Some(&b'(') {
                        let end = matching(b, j + 1, b'(', b')');
                        holes.push(j + 2..end.saturating_sub(1).max(j + 2));
                        j = end;
                        continue;
                    }
                    j += 2;
                    continue;
                }
                if (dollar || c == b'`') && b[j] == b'$' {
                    if b.get(j + 1) == Some(&b'{') {
                        let end = matching(b, j + 1, b'{', b'}');
                        holes.push(j + 2..end.saturating_sub(1).max(j + 2));
                        j = end;
                        continue;
                    }
                    if dollar {
                        let end = j + 1 + text[j + 1..].find(|ch: char| !is_word_char(ch) || ch == '$').unwrap_or(b.len() - j - 1);
                        holes.push(j + 1..end);
                        j = end;
                        continue;
                    }
                }
                j += 1;
            }
            let j = j.min(b.len());
            push(&mut out, i, j, &holes);
            i = j;
        } else if c == b'`' && lang == Lang::Kotlin {
            // A name as it is quoted: `doesn't fail`.
            let line = text[i + 1..].split('\n').next().unwrap_or_default();
            i += line.find('`').map_or(1, |n| n + 2);
        } else if c == b'\'' {
            // 'x', '\n', '\u0041': a char literal; Rust's 'a is a lifetime.
            let escaped = b.get(i + 1) == Some(&b'\\');
            let close = text[i + 1..].char_indices().skip(if escaped { 2 } else { 1 }).take(8).find(|(_, ch)| *ch == '\'').map(|(n, _)| i + 1 + n);
            match close {
                Some(end) if escaped || text[i + 1..end].chars().count() == 1 => {
                    out.push(i..end + 1);
                    i = end + 1;
                }
                // Not closed, nor a lifetime: the rest of the line.
                _ if matches!(lang, Lang::Kotlin | Lang::Java) => {
                    let end = text[i..].find('\n').map_or(b.len(), |n| i + n);
                    out.push(i..end);
                    i = end;
                }
                _ => i += 1,
            }
        } else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// The index just past the bracket closing the one at `open`.
fn matching(b: &[u8], open: usize, left: u8, right: u8) -> usize {
    let mut depth = 0;
    for (n, &ch) in b.iter().enumerate().skip(open) {
        if ch == left {
            depth += 1;
        } else if ch == right {
            depth -= 1;
            if depth == 0 {
                return n + 1;
            }
        }
    }
    b.len()
}

fn line_of(root: &Path, path: &str, line: u32) -> String {
    std::fs::read_to_string(root.join(path))
        .ok()
        .and_then(|t| t.lines().nth(line as usize).map(|l| l.trim().to_owned()))
        .unwrap_or_default()
}

/// One Go to Symbol / Go to Class match.
#[derive(Clone, Debug)]
pub struct SymbolMatch {
    pub target: Target,
    pub kind: SymbolKind,
    /// The symbol's tags (`object`, `abstract`, Kotlin's `val`, `suspend`
    /// …), for its icon.
    pub detail: Option<String>,
    pub score: i32,
    /// Lists strike its name through, as IntelliJ's do.
    pub deprecated: bool,
}

/// IntelliJ-style matching: the query's characters in order, each one
/// either right after the previous match or at a word start (camel hump,
/// after `_`, `.`, `/`, `-`, a digit run). A plain substring also matches,
/// ranked lower. `None` when the query doesn't match.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    Fuzzy::new(query).score(candidate)
}

/// A query for [`fuzzy_score`], prepared once for scoring many candidates.
pub struct Fuzzy {
    q: Vec<char>,
}

impl Fuzzy {
    pub fn new(query: &str) -> Self {
        Self { q: query.chars().filter(|c| !c.is_whitespace() && *c != '*').flat_map(|c| c.to_lowercase()).collect() }
    }

    /// Whether the query's characters occur in order: every match needs
    /// that, and checking it first skips most candidates cheaply.
    fn may_match(&self, candidate: &str) -> bool {
        let mut q = self.q.iter();
        let mut want = q.next();
        for c in candidate.chars() {
            let Some(&w) = want else { break };
            let lower = if c.is_ascii() { c.to_ascii_lowercase() } else { c.to_lowercase().next().unwrap_or(c) };
            if lower == w {
                want = q.next();
            }
        }
        want.is_none()
    }

    pub fn score(&self, candidate: &str) -> Option<i32> {
        let q = &self.q;
        if q.is_empty() {
            return Some(0);
        }
        if q.len() > candidate.len() {
            return None;
        }
        if candidate.len() <= SHORT && candidate.is_ascii() {
            return score_ascii(q, candidate.as_bytes());
        }
        if !self.may_match(candidate) {
            return None;
        }
        score_prepared(q, candidate)
    }
}

const SHORT: usize = 128;
const WORD_START: i32 = 10;
const SUBSTRING: i32 = 4;
const ALIGNED: i32 = 3;
const PREFIX: i32 = 15;

fn ascii_word_start(bytes: &[u8], i: usize) -> bool {
    let c = bytes[i];
    i == 0
        || (c.is_ascii_uppercase() && !bytes[i - 1].is_ascii_uppercase())
        || (c.is_ascii_alphanumeric() && !bytes[i - 1].is_ascii_alphanumeric())
        || (c.is_ascii_digit() != bytes[i - 1].is_ascii_digit() && c.is_ascii_alphanumeric())
}

/// Reject short ASCII names by scanning bytes before preparing word starts.
fn score_ascii(q: &[char], bytes: &[u8]) -> Option<i32> {
    // A single character can only be a prefix, a later word start,
    // or a plain substring. No need to build the arrays or walk runs.
    if let &[c] = q {
        let want = u8::try_from(c).ok()?;
        let penalty = (bytes.len() as i32 - 1) / 4;
        let mut score = None;
        for (i, &b) in bytes.iter().enumerate() {
            if b.to_ascii_lowercase() != want {
                continue;
            }
            if i == 0 {
                return Some(WORD_START + ALIGNED + PREFIX - penalty);
            }
            if ascii_word_start(bytes, i) {
                return Some(WORD_START - penalty);
            }
            score = Some(SUBSTRING - penalty);
        }
        return score;
    }
    let mut rest = bytes;
    let mut query = [0u8; SHORT];
    for (i, &c) in q.iter().enumerate() {
        let want = u8::try_from(c).ok()?;
        let pos = rest.iter().position(|b| b.to_ascii_lowercase() == want)?;
        rest = &rest[pos + 1..];
        query[i] = want;
    }
    let mut lower = [0u8; SHORT];
    let mut starts = [false; SHORT];
    for (i, &c) in bytes.iter().enumerate() {
        lower[i] = c.to_ascii_lowercase();
        starts[i] = ascii_word_start(bytes, i);
    }
    combine(&query[..q.len()], &lower[..bytes.len()], &starts[..bytes.len()])
}

fn score_prepared(q: &[char], candidate: &str) -> Option<i32> {
    let chars: Vec<char> = candidate.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let starts: Vec<bool> = (0..chars.len())
        .map(|i| {
            i == 0
                || (chars[i].is_uppercase() && !chars[i - 1].is_uppercase())
                || (chars[i].is_alphanumeric() && !chars[i - 1].is_alphanumeric())
                || (chars[i].is_ascii_digit() != chars[i - 1].is_ascii_digit() && chars[i].is_alphanumeric())
        })
        .collect();
    combine(q, &lower, &starts)
}

/// The score of a query (lowercase) against a lowercased candidate and
/// its word starts: the better of the hump match and a plain substring.
fn combine<T: PartialEq>(q: &[T], lower: &[T], starts: &[bool]) -> Option<i32> {
    // Depth-first over match positions; queries are short.
    fn walk<T: PartialEq>(q: &[T], qi: usize, lower: &[T], starts: &[bool], from: usize, prev: Option<usize>, budget: &mut u32) -> Option<i32> {
        if qi == q.len() {
            return Some(0);
        }
        let mut best: Option<i32> = None;
        for i in from..lower.len() {
            if *budget == 0 {
                break;
            }
            if lower[i] != q[qi] {
                continue;
            }
            let contiguous = prev == Some(i.wrapping_sub(1));
            if !contiguous && !starts[i] {
                continue;
            }
            *budget -= 1;
            // Leaving a run that could go on, to match a later word start
            // (`AppState`'s `te` on `NiaAppStateTest`'s `Test`), earns no
            // start bonus: the unbroken match ranks first, as in IntelliJ.
            let broke_run = !contiguous && prev.is_some_and(|p| lower.get(p + 1) == Some(&q[qi]));
            let here = if contiguous { 6 } else if broke_run { 2 } else { WORD_START } + if i == qi { ALIGNED } else { 0 };
            if let Some(rest) = walk(q, qi + 1, lower, starts, i + 1, Some(i), budget) {
                let total = here + rest;
                if best.is_none_or(|b| total > b) {
                    best = Some(total);
                }
            }
        }
        best
    }
    let mut budget = 2000;
    let hump = walk(q, 0, lower, starts, 0, None, &mut budget);
    let substring = q.len() as i32 * SUBSTRING;
    let score = match hump {
        Some(h) if h >= substring => h,
        _ if lower.windows(q.len()).any(|w| w == q) => substring,
        _ => hump?,
    };
    let prefix = if lower.starts_with(q) { PREFIX } else { 0 };
    Some(score + prefix - (lower.len() as i32 - q.len() as i32).max(0) / 4)
}

#[cfg(test)]
#[test]
fn an_imported_companion_member_is_its_class_s() {
    let declared = "package a\n\nclass D {\n    companion object {\n        @JvmField\n        val FORMAT: Int = 1\n        fun show() = 1\n    }\n}\n";
    let user = "package b\n\nimport a.D.Companion.FORMAT\nimport a.D.Companion.show\n";
    let (dir, index) = tests::project(&[("src/a/D.kt", declared), ("src/b/U.kt", user)]);
    let lines = |word: &str| definitions(&index, "src/b/U.kt", Lang::Kotlin, user, user.find(word).unwrap()).iter().map(|t| t.line).collect::<Vec<_>>();
    assert_eq!((lines("FORMAT"), lines("show")), (vec![5], vec![6]));
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(test)]
#[test]
fn a_name_alone_reaches_no_member_out_of_scope() {
    let declared = "package a\n\nenum class Kind { Header, Text }\n\ndata class Blur(val alpha: Float)\n\nclass Test {\n    private fun label() = 1\n}\n\nobject Keys {\n    val Default = 1\n}\n";
    let user = "package b\n\nimport androidx.compose.material3.Text\nimport androidx.compose.ui.draw.alpha\nimport a.Keys.Default\n\nfun f(blur: a.Blur) {\n    Text(\"x\")\n    alpha = 1f\n    label()\n    println(Default)\n    println(blur.alpha)\n}\n";
    let (dir, index) = tests::project(&[("src/a/D.kt", declared), ("src/b/U.kt", user)]);
    let lines = |at: &str| definitions(&index, "src/b/U.kt", Lang::Kotlin, user, user.find(at).unwrap()).iter().map(|t| t.line).collect::<Vec<_>>();
    assert_eq!((lines("Text(\""), lines("alpha = 1f"), lines("label()")), (vec![], vec![], vec![]));
    // Imported from there, or said of a value of the class: still found.
    assert_eq!((lines("Default)"), lines("alpha)")), (vec![11], vec![4]));
    // In the class itself the member is what the name means.
    let inside = "package a\n\nimport androidx.compose.material3.Text\n\nclass Own {\n    fun Text() = 1\n    fun f() = Text()\n}\n";
    let (other, index) = tests::project(&[("src/a/Own.kt", inside)]);
    let found = definitions(&index, "src/a/Own.kt", Lang::Kotlin, inside, inside.rfind("Text()").unwrap());
    assert_eq!(found.iter().map(|t| t.line).collect::<Vec<_>>(), [5]);
    std::fs::remove_dir_all(dir).ok();
    std::fs::remove_dir_all(other).ok();
}

#[cfg(test)]
#[test]
fn what_an_import_line_puts_before_a_name() {
    let before = |line: &'static str, word: &str| import_qualifier(line, line.rfind(word).unwrap());
    assert_eq!(before("import a.b.Outer.Inner", "Inner"), Some("a.b.Outer"));
    assert_eq!(before("    import static a.B.run;", "run"), Some("a.B"));
    assert_eq!(before("package a.b", "b"), Some("a"));
    assert_eq!(before("import androidx", "androidx"), Some(""));
    assert_eq!(before("importer.run", "run"), None);
    assert_eq!(before("import a.B as C", "C"), None);
    assert_eq!(before("val x = a.b", "b"), None);
}

#[cfg(test)]
#[test]
fn every_occurrence_on_a_line() {
    assert_eq!(word_columns("foo(foo, food, xfoo)", "foo", 0, false).collect::<Vec<_>>(), vec![0, 4]);
    assert_eq!(word_columns("a.name = b.name // name", "name", 2, false).collect::<Vec<_>>(), vec![2, 11, 19]);
    assert_eq!(word_columns("\"$first$name\"", "name", 0, true).collect::<Vec<_>>(), vec![8]);
    assert_eq!(word_columns("$name", "name", 0, false).count(), 0);
}

#[cfg(test)]
#[test]
fn usage_ranges_in_rows() {
    let line = "        deepLinkKey = deepLinkKey,";
    let text = line.trim();
    // The named argument, then the value.
    assert_eq!(usage_range(line, text, 8, "deepLinkKey"), Some(0..11));
    assert_eq!(usage_range(line, text, 22, "deepLinkKey"), Some(14..25));
    // A resource reference found from its start.
    assert_eq!(usage_range("    getString(R.string.app_name)", "getString(R.string.app_name)", 14, "app_name"), Some(19..27));
    // A getter of the property `name`.
    assert_eq!(usage_range("  x.getName()", "x.getName()", 4, "name"), Some(2..9));
    // UTF-16 columns past a wide character.
    assert_eq!(usage_range("val s = \"😀\" + foo", "val s = \"😀\" + foo", 15, "foo"), Some(17..20));
    // The file changed since.
    assert_eq!(usage_range("  other()", "foo()", 2, "foo"), None);
}

#[cfg(test)]
#[test]
fn ascii_scores_agree_with_character_scoring() {
    let names = [
        String::new(), "A".into(), "fooBar".into(), "fAB_aB-2a.4".into(),
        "NiaAppStateTest".into(), "src/kotlin/MainActivity.kt".into(),
        "a".repeat(SHORT - 1) + "B", "a".repeat(SHORT) + "B",
    ];
    for raw in ["a", "B", "2", "4", "/", "x", "aa", "ab", "aB2", "Bar", "NAS", "AppState", "  M * a  ", "K", "İ", "汉字"] {
        let fuzzy = Fuzzy::new(raw);
        for name in &names {
            assert_eq!(fuzzy.score(name), score_prepared(&fuzzy.q, name), "{raw:?} against {name:?}");
        }
    }
    assert_eq!(fuzzy_score("*", "fooBar"), Some(0));
    assert_eq!(fuzzy_score("k", "K"), fuzzy_score("k", "K"));
    assert_eq!(fuzzy_score("É", "éclair"), fuzzy_score("E", "eclair"));
}

#[cfg(test)]
#[test]
fn intellij_matching() {
    assert!(fuzzy_score("search", "NvAPI_SYS_GetDriverAndBranchVersion_t").is_none());
    assert!(fuzzy_score("dap", "DiffApplier").is_some());
    assert!(fuzzy_score("fiv", "FileIndexView").is_some());
    assert!(fuzzy_score("fsv", "find_view.rs").is_none() || fuzzy_score("fv", "find_view.rs").is_some());
    assert!(fuzzy_score("findv", "find_view.rs").is_some());
    assert!(fuzzy_score("earch", "research").is_some());
    assert!(fuzzy_score("Main", "MainActivity").unwrap() > fuzzy_score("Main", "DomainModel").unwrap_or(-100));
    // The shorter name with the unbroken match first.
    assert!(fuzzy_score("AppState", "NiaAppState").unwrap() > fuzzy_score("AppState", "NiaAppStateTest").unwrap());
    assert!(fuzzy_score("State", "NiaAppState").unwrap() > fuzzy_score("State", "NiaAppStateTest").unwrap());
    // Humps still beat a match broken inside a word.
    assert!(fuzzy_score("NAS", "NiaAppState").unwrap() > fuzzy_score("NAS", "NavigationState").unwrap());
}

/// Go to Symbol (or Go to Class with `types_only`), best first. Library
/// symbols count with `libraries` ("Include non-project items"), or when
/// the project has no match, as in IntelliJ.
pub fn search_symbols(index: &ProjectIndex, query: &str, types_only: bool, libraries: bool, limit: usize) -> Vec<SymbolMatch> {
    // A qualified name (`ui.NiaApp`, `com.x.Foo` from a stack trace,
    // `Outer.Inner`): its last part is the name, the rest its package
    // or containers, as IntelliJ's Go to Class matches qualified names.
    let query = query.trim();
    let (qualifier, name) = match query.rsplit_once('.') {
        Some((q, n)) if !n.is_empty() && q.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')) => (q.split('.').collect::<Vec<_>>(), n),
        _ => (Vec::new(), query),
    };
    let found = symbols_matching(index, name, &qualifier, types_only, libraries, limit);
    if found.is_empty() && !libraries { symbols_matching(index, name, &qualifier, types_only, true, limit) } else { found }
}

/// The qualifier's parts match the starts of the symbol's last folders
/// (its package, by the JVM convention) and containers, one for one:
/// `ui`, `nowinandroid.ui` and `c.g.s.a.n.ui` qualify a class in
/// `com/google/samples/apps/nowinandroid/ui/`, `nowinandroid.ui` not one
/// in `nowinandroid/core/ui/`.
pub fn qualifier_matches(qualifier: &[&str], path: &str, container: Option<&str>) -> bool {
    if qualifier.is_empty() {
        return true;
    }
    let folders = path.rsplit_once(['/', '\\']).map_or("", |(dir, _)| dir);
    let parts: Vec<&str> = folders.split(['/', '\\']).chain(container.into_iter().flat_map(|c| c.split(['.', ':']))).filter(|p| !p.is_empty()).collect();
    let starts = |part: &str, q: &str| part.len() >= q.len() && part[..q.len()].eq_ignore_ascii_case(q) && part.is_char_boundary(q.len());
    parts.len() >= qualifier.len() && parts[parts.len() - qualifier.len()..].iter().zip(qualifier).all(|(part, q)| starts(part, q))
}

fn symbols_matching(index: &ProjectIndex, query: &str, qualifier: &[&str], types_only: bool, libraries: bool, limit: usize) -> Vec<SymbolMatch> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    // Score the names on every core, then look at their symbols best
    // name first, and build only the matches shown.
    let fuzzy = Fuzzy::new(query);
    let external: Box<dyn Iterator<Item = &String>> = if libraries { Box::new(index.external_names()) } else { Box::new(std::iter::empty()) };
    // Names lacking a letter of the query can't match; the masks say so
    // without reading the names themselves.
    let want = super::store::char_mask(query);
    let names: Vec<&String> = index
        .names_with_masks()
        .filter(|(_, mask)| mask & want == want)
        .map(|(name, _)| name)
        .chain(external.filter(|n| super::store::char_mask(n) & want == want))
        .collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let mut scored: Vec<(i32, &String)> = std::thread::scope(|scope| {
        let workers: Vec<_> = names
            .chunks(names.len().div_ceil(threads).max(1))
            .map(|chunk| scope.spawn(|| chunk.iter().filter_map(|n| fuzzy.score(n).map(|s| (s, *n))).collect::<Vec<_>>()))
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    // A symbol scores at most its name's score (plus 50 for the exact
    // name); declarations and library symbols score less.
    for (score, name) in &mut scored {
        if name.eq_ignore_ascii_case(query) {
            *score += 50;
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let mut found: Vec<(i32, &str, &super::store::FileEntry, &super::symbols::Symbol)> = Vec::new();
    let mut threshold = i32::MIN;
    let mut checked = 0;
    for (ix, &(score, name)) in scored.iter().enumerate() {
        // Once `limit` matches are in, names that can't reach them are skipped.
        if score < threshold {
            break;
        }
        if found.len() >= limit && (ix == 0 || scored[ix - 1].0 != score) && found.len() != checked {
            checked = found.len();
            let mut finals: Vec<i32> = found.iter().map(|f| f.0).collect();
            let (_, kth, _) = finals.select_nth_unstable_by(limit - 1, |a, b| b.cmp(a));
            threshold = *kth;
            if score < threshold {
                break;
            }
        }
        for (p, e, s) in index.symbols_named(name) {
            if (types_only && !s.kind.is_type()) || s.decl && types_only || !libraries && ProjectIndex::is_external(p) || !qualifier_matches(qualifier, p, s.container.as_deref()) {
                continue;
            }
            // Library items follow the project's, as with IntelliJ's
            // "Include non-project items".
            let external = if ProjectIndex::is_external(p) { 40 } else { 0 };
            found.push((score - s.decl as i32 * 5 - external, p, e, s));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.3.name.len().cmp(&b.3.name.len())).then(a.1.cmp(b.1)));
    found.truncate(limit);
    found.into_iter().map(|(score, p, e, s)| SymbolMatch { target: symbol_target(p, e.lang, s), kind: s.kind, detail: s.detail.clone(), score, deprecated: s.deprecated }).collect()
}

/// File Structure's Inherited members (IntelliJ's
/// `InheritedMembersNodeProvider`): for each type in `path`, the members
/// its supertypes declare and it doesn't (by name), nearest supertype
/// first; not their nested types or constructors. Each with the line of
/// the type in `path` and the supertype's name.
pub fn inherited_members(index: &ProjectIndex, path: &str) -> Vec<(u32, SymbolMatch, String)> {
    let Some(entry) = index.file(path) else { return Vec::new() };
    let family = entry.lang.family();
    let full = |s: &super::symbols::Symbol| s.container.as_ref().map_or_else(|| s.name.clone(), |c| format!("{c}.{}", s.name));
    let mut out = Vec::new();
    for class in entry.symbols.iter().filter(|s| s.kind.is_type()) {
        let own = full(class);
        let mut seen: std::collections::HashSet<&str> = entry.symbols.iter().filter(|s| s.container.as_deref() == Some(own.as_str())).map(|s| s.name.as_str()).collect();
        let mut queue: std::collections::VecDeque<String> = class.supers.iter().cloned().collect();
        let mut visited = std::collections::HashSet::from([class.name.clone()]);
        while let Some(name) = queue.pop_front() {
            if visited.len() > 32 || !visited.insert(name.clone()) {
                continue;
            }
            let Some((super_path, super_entry, super_type)) = index.symbols_named(&name).find(|(_, e, s)| s.kind.is_type() && family.contains(&e.lang)) else { continue };
            let declared = full(super_type);
            for m in &super_entry.symbols {
                if m.container.as_deref() != Some(declared.as_str()) || m.kind.is_type() || m.kind == super::symbols::SymbolKind::Constructor || !seen.insert(m.name.as_str()) {
                    continue;
                }
                let target = symbol_target(super_path, super_entry.lang, m);
                out.push((class.line, SymbolMatch { target, kind: m.kind, detail: m.detail.clone(), score: 0, deprecated: m.deprecated }, name.clone()));
            }
            queue.extend(super_type.supers.iter().cloned());
        }
    }
    out
}

/// Go to File, best first; library files with `libraries`, or when no
/// project file matches.
pub fn search_files(index: &ProjectIndex, query: &str, libraries: bool, limit: usize) -> Vec<(String, i32)> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    let query = query.trim();
    if query.is_empty() || limit == 0 {
        return Vec::new();
    }
    // A query with a slash matches against the whole path, otherwise the name.
    let fuzzy = Fuzzy::new(query);
    let full_path = query.contains('/');
    let mut project = index.all_files.iter().filter_map(|path| {
        let score = if full_path {
            fuzzy.score(path)?
        } else {
            let name = path.rsplit('/').next().unwrap_or(path);
            fuzzy.score(name).map(|s| s + 20).or_else(|| fuzzy.score(path))?
        };
        Some((path, score))
    }).peekable();
    let libraries = libraries || project.peek().is_none();
    let external = index.external.libraries.iter().filter(|_| libraries).flat_map(|lib| &lib.files).filter_map(|path| {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        fuzzy.score(name).map(|s| (path, s + 20 - 40))
    });

    // The worst retained match is at the root. Include input order so
    // equal scores and lengths keep their order even across the cutoff.
    let mut best = BinaryHeap::new();
    for (order, (path, score)) in project.chain(external).enumerate() {
        let entry = (Reverse(score), path.len(), order, path);
        if best.len() < limit {
            best.push(entry);
        } else if entry < *best.peek().unwrap() {
            *best.peek_mut().unwrap() = entry;
        }
    }
    best.into_sorted_vec().into_iter().map(|(Reverse(score), _, _, path)| (path.clone(), score)).collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn file_search_keeps_stable_ties_and_library_fallback() {
        let mut index = ProjectIndex::default();
        index.all_files = ["deep/Map.kt", "z/Map.kt", "a/Map.kt", "Map.kt", "Map/Other.kt"].map(String::from).into();
        std::sync::Arc::get_mut(&mut index.external).unwrap().libraries.push(crate::index::libraries::LibraryInfo {
            name: "test".into(),
            group: "test",
            root: Default::default(),
            root_label: None,
            location: None,
            files: vec![r"C:\lib\Map.kt".into(), "/lib/Only.kt".into()],
            aar: None,
        });
        let files = |q, libs, k| search_files(&index, q, libs, k).into_iter().map(|(p, _)| p).collect::<Vec<_>>();
        // A shorter path arrives late. Of the two equal-length paths,
        // the first encountered must win, even in reverse lexical order.
        assert_eq!(files("Map", false, 2), ["Map.kt", "z/Map.kt"]);
        assert_eq!(files("Map", false, usize::MAX), ["Map.kt", "z/Map.kt", "a/Map.kt", "deep/Map.kt", "Map/Other.kt"]);
        assert_eq!(files("Map/O", false, 1), ["Map/Other.kt"]);
        assert_eq!(files("Only", false, 1), ["/lib/Only.kt"]);
        assert_eq!(files("Map", true, 6).last().unwrap(), r"C:\lib\Map.kt");
        assert!(files("Map", true, 0).is_empty());
    }

    #[test]
    fn matches_qualified_names() {
        let path = "app/src/main/kotlin/com/google/samples/apps/nowinandroid/ui/NiaAppState.kt";
        for q in [&["ui"][..], &["nowinandroid", "ui"], &["com", "google", "samples", "apps", "nowinandroid", "ui"], &["c", "g", "s", "a", "n", "ui"], &["UI"]] {
            assert!(qualifier_matches(q, path, None), "{q:?}");
        }
        for q in [&["nowinandroid"][..], &["ui", "nowinandroid"], &["core", "ui"], &["google", "ui"], &["x"]] {
            assert!(!qualifier_matches(q, path, None), "{q:?}");
        }
        // Nested classes: the containers come last.
        assert!(qualifier_matches(&["NiaAppState"], path, Some("NiaAppState")));
        assert!(qualifier_matches(&["ui", "NiaAppState"], path, Some("NiaAppState")));
        assert!(!qualifier_matches(&["ui"], path, Some("NiaAppState")));
        assert!(qualifier_matches(&[], path, None));

        let index = {
            let mut index = ProjectIndex::default();
            for (path, text) in [(path, "package com.google.samples.apps.nowinandroid.ui\nclass NiaAppState {\n  class Inner\n}\n"), ("core/ui/src/main/kotlin/com/google/samples/apps/nowinandroid/core/ui/NiaAppState.kt", "class NiaAppState\n")] {
                let entry = super::super::store::FileEntry { lang: Lang::Kotlin, mtime: 0, size: 0, symbols: super::super::symbols::extract(Lang::Kotlin, text), bridges: Vec::new(), anonymous: Vec::new() };
                index.insert_for_test(path, entry);
            }
            index
        };
        let found = |q: &str| search_symbols(&index, q, true, false, 10).into_iter().map(|m| m.target.path).collect::<Vec<_>>();
        assert_eq!(found("NiaAppState").len(), 2);
        assert_eq!(found("nowinandroid.ui.NiaAppState"), [path]);
        assert_eq!(found("com.google.samples.apps.nowinandroid.ui.NiaApp"), [path]);
        assert_eq!(found("core.ui.NiaAppState").len(), 1);
        assert_eq!(found("NiaAppState.Inner"), [path]);
        assert!(found("feature.NiaAppState").is_empty());
    }

    #[test]
    fn kotlin_soft_keywords_are_not_names() {
        let at = |line: &str, word: &str| kotlin_soft_keyword(line, line.find(word).unwrap(), word);
        // Use-site targets.
        assert!(at("    @get:Rule(order = 0)", "get"));
        assert!(at("@field:Json(name = \"id\") val id: String", "field"));
        assert!(at("@file:JvmName(\"Utils\")", "file"));
        // Accessors.
        assert!(at("    get() = field.trim()", "get"));
        assert!(at("    get(): Int {", "get"));
        assert!(at("    set(value) {", "set"));
        assert!(at("    private set", "set"));
        assert!(at("    internal set // only here", "set"));
        assert!(at("    @Inject set", "set"));
        assert!(at("val shouldDisableDynamicTheming: Boolean get() = true", "get"));
        assert!(at("    override val size get() = list.size", "get"));
        // Calls and references stay usages.
        assert!(!at("lazyStats.get().isTrackingEnabled = true", "get"));
        assert!(!at("val x = map.get(key)", "get"));
        assert!(!at("    return get()", "get"));
        assert!(!at("if (cache.get() == null) {", "get"));
        assert!(!at("val f = Lazy<Int>::get", "get"));
        assert!(!at("    set(key, value)", "set"));
        assert!(!at("    get()", "get"));
        assert!(!at("@Rule val rule = Rule()", "Rule"));
        assert!(!at("val set = mutableSetOf<Int>()", "set"));
        assert!(!at("    set", "set"));
    }

    /// `` `loads a user` ``: found by its name, and no use of `user`.
    #[test]
    fn names_in_backticks() {
        let test = "package a\n\nclass UserTest {\n    val user = 1\n    @Test\n    fun `loads a user`() {\n        println(user)\n    }\n    fun all() {\n        `loads a user`()\n        this.`loads a user`()\n        mock.`when`(user)\n    }\n    // `loads a user`\n}\n\nclass `Other Test`(val `in`: Int)\n";
        let mock = "package a;\n\npublic class Mock {\n    public void when(int x) {}\n}\n";
        let (dir, index) = project(&[("UserTest.kt", test), ("Mock.java", mock)]);
        let names: Vec<(&str, u32, u32, Option<&str>)> = index.files["UserTest.kt"].symbols.iter().map(|s| (s.name.as_str(), s.line, s.col, s.container.as_deref())).collect();
        assert_eq!(names, [("UserTest", 2, 6, None), ("user", 3, 8, Some("UserTest")), ("loads a user", 5, 9, Some("UserTest")), ("all", 8, 8, Some("UserTest")), ("Other Test", 16, 7, None), ("in", 16, 24, Some("Other Test"))]);
        // From anywhere in it, a backtick too.
        let at = |needle: &str, plus: usize| definitions(&index, "UserTest.kt", Lang::Kotlin, test, test.find(needle).unwrap() + plus).into_iter().map(|t| (t.path, t.line, t.col)).collect::<Vec<_>>();
        for plus in [8, 9, 12, 22] {
            assert_eq!(at("        `loads", plus), [("UserTest.kt".to_owned(), 5, 9)], "{plus}");
        }
        assert_eq!(at("this.`loads", 8), [("UserTest.kt".to_owned(), 5, 9)]);
        assert_eq!(at("mock.`when", 7), [("Mock.java".to_owned(), 3, 16)]);
        let found = |word: &str| usages(&index, &dir, word, Some(Lang::Kotlin)).into_iter().map(|u| (u.line, u.col, u.group)).collect::<Vec<_>>();
        assert_eq!(found("loads a user"), [(5, 9, "Declarations".to_owned()), (9, 9, "Kotlin".to_owned()), (10, 14, "Kotlin".to_owned())]);
        assert_eq!(found("user"), [(3, 8, "Declarations".to_owned()), (6, 16, "Kotlin".to_owned()), (11, 20, "Kotlin".to_owned())]);
        let renamed: Vec<(u32, bool)> = occurrences_in("UserTest.kt", test, Lang::Kotlin, "user").into_iter().filter(|o| o.code).map(|o| (o.line, o.code)).collect();
        assert_eq!(renamed, [(3, true), (6, true), (11, true)]);
        // Nor markdown's in a raw string.
        let raw = "fun path() = 1\nval s = \"\"\"\n  # `${path()}`\n\"\"\"\n";
        let (_dir, index) = project(&[("R.kt", raw)]);
        assert_eq!(definitions(&index, "R.kt", Lang::Kotlin, raw, raw.rfind("path").unwrap()).len(), 1);
        // A keyword without them.
        let keywords = "class K {\n    fun `is`(x: Any) = x is K\n    fun g(k: K) = k.`is`(1)\n}\n";
        let (dir, index) = project(&[("K.kt", keywords)]);
        assert!(definitions(&index, "K.kt", Lang::Kotlin, keywords, keywords.find("is K").unwrap()).is_empty());
        assert_eq!(definitions(&index, "K.kt", Lang::Kotlin, keywords, keywords.find("k.`is").unwrap() + 3).len(), 1);
        assert_eq!(usages(&index, &dir, "is", Some(Lang::Kotlin)).into_iter().map(|u| (u.line, u.col)).collect::<Vec<_>>(), [(1, 9), (2, 21)]);
        // Not a string's or a comment's, nor another language's.
        assert_eq!(name_at(Lang::Kotlin, "f(\"a `b c` d\")", 7).unwrap().0, "b");
        assert_eq!(name_at(Lang::JavaScript, "f(`b c`)", 4).unwrap().0, "b");
    }

    #[test]
    fn finds_rename_occurrences() {
        let text = "class Calc {\n  // Calc adds\n  fun make() = Calc() + \"Calc $Calc\" + Calcs\n}\n";
        let found: Vec<(u32, u32, bool)> = occurrences_in("Calc.kt", text, Lang::Kotlin, "Calc").iter().map(|o| (o.line, o.col, o.code)).collect();
        assert_eq!(found, [(0, 6, true), (1, 5, false), (2, 15, true), (2, 25, false), (2, 31, true)]);
    }

    #[test]
    fn inherited_members_are_the_supertypes_undeclared_ones() {
        let base = "package a\nopen class Base : Named {\n    open fun load(id: Int): String = \"\"\n    val count = 1\n    class Inner\n}\n";
        let named = "package a\ninterface Named {\n    fun name(): String\n    fun load(id: Int): String\n}\n";
        let child = "package a\nclass Child : Base() {\n    override fun name() = \"c\"\n}\n";
        let (_dir, index) = project(&[("Base.kt", base), ("Named.kt", named), ("Child.kt", child)]);
        let found: Vec<(u32, String, String)> = inherited_members(&index, "Child.kt").into_iter().map(|(line, m, from)| (line, m.target.name, from)).collect();
        // Base's own first, then Named's that Base doesn't declare; not
        // what Child overrides, nor nested types.
        assert_eq!(found, [(1, "load".to_owned(), "Base".to_owned()), (1, "count".to_owned(), "Base".to_owned())]);
    }

    #[test]
    fn kotlin_operands_and_templates_lead_to_their_declarations() {
        let text = "package ex\n\nclass A(val name: String) {\n    override fun hashCode() = 1\n    infix fun and(b: A) = this\n    fun of(size: Int) = size\n    fun wide() = 1\n    fun show() = \"$name ${name}\"\n}\n\n\
                    class B {\n    fun and(b: B) = 1\n    fun wide() = 2\n    val name = 2\n}\n\noperator fun A.plus(b: A) = b\n\nfun use(a: A, all: List<A>, n: Any) {\n    a and a\n    (a + a).wide()\n    all[0].wide()\n    val name = \"\"\n    \"$name\"\n}\n";
        let (dir, index) = project(&[("ex/A.kt", text)]);
        let line_of = |place: &str, skip: usize| -> Vec<u32> {
            let at = text.find(place).unwrap() + skip;
            definitions(&index, "ex/A.kt", Lang::Kotlin, text, at).iter().map(|t| t.line).collect()
        };
        assert_eq!(line_of("$name ${", 1), [2]);
        assert_eq!(line_of("${name}", 2), [2]);
        assert_eq!(line_of("a and a", 2), [4]);
        assert_eq!(line_of("(a + a).wide", 8), [6]);
        assert_eq!(line_of("all[0].wide", 7), [6]);
        let uses = "package other\n\nimport ex.A\nimport ex.plus\n";
        let at = uses.find("plus").unwrap();
        let found = definitions(&index, "other/Use.kt", Lang::Kotlin, uses, at);
        assert_eq!(found.iter().map(|t| t.line).collect::<Vec<_>>(), [16]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn usages_include_names_in_templates() {
        let text = "package ex\n\nconst val mark = \"!\"\n\nfun greet(name: String) = \"Hello, $name$mark\"\n";
        let (dir, index) = project(&[("ex/A.kt", text)]);
        let found = usages(&index, &dir, "mark", Some(Lang::Kotlin));
        assert_eq!(found.iter().map(|u| u.line).collect::<Vec<_>>(), [2, 4]);
        std::fs::remove_dir_all(&dir).ok();
    }

    pub(in crate::index) fn project(files: &[(&str, &str)]) -> (std::path::PathBuf, ProjectIndex) {
        // One folder per call: tests run in parallel.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("junction-nav-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        (dir, index)
    }

    /// `f(x = 1)` names f's parameter: not a same-named property, of another
    /// class or of a library that isn't indexed.
    #[test]
    fn a_named_argument_is_its_callee_s_parameter() {
        let kt = "class Account(val id: Long)\nclass Email(val id: Long)\nfun show(key: Int) {\n    Account(id = 1)\n    Email(\n        // the second\n        id = 2,\n    )\n    painterResource(id = 3)\n    fun local(id: Int) = id\n    local(id = 4)\n}\n";
        let (dir, index) = project(&[("a.kt", kt)]);
        let labels: Vec<usize> = kt.match_indices("id = ").map(|(i, _)| i).collect();
        let lines = |at: usize| definitions(&index, "a.kt", Lang::Kotlin, kt, at).iter().map(|t| t.line).collect::<Vec<_>>();
        assert_eq!(labels.iter().map(|&at| lines(at)).collect::<Vec<_>>(), [vec![0], vec![1], vec![], vec![9]]);
        let mut same = SameSymbol::new(&index, "a.kt", 0, "id").unwrap();
        let ours: Vec<bool> = labels.iter().map(|&at| same.other_at("a.kt", kt, at).is_none()).collect();
        assert_eq!(ours, [true, false, false, false]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Two app modules, a `Screen` each: `it` is what the imported one passes.
    #[test]
    fn a_lambda_takes_its_type_from_the_imported_function() {
        let phone = "package phone\nimport model.Episode\nfun Screen(show: (Episode) -> Unit) {}\n";
        let watch = "package watch\nimport model.Show\nfun Screen(show: (Show) -> Unit) {}\n";
        let model = "package model\nclass Episode(val uri: String)\nclass Show(val uri: String)\n";
        for (package, line) in [("phone", 1), ("watch", 2)] {
            let app = format!("package app\nimport {package}.Screen\nfun app() {{\n    Screen(show = {{ open(it.uri) }})\n}}\n");
            let (dir, index) = project(&[("phone/Screen.kt", phone), ("watch/Screen.kt", watch), ("model/Model.kt", model), ("app/App.kt", &app)]);
            let found = definitions(&index, "app/App.kt", Lang::Kotlin, &app, app.find("uri").unwrap());
            assert_eq!(found.iter().map(|t| t.line).collect::<Vec<_>>(), [line], "{package}");
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// An import of a library class that isn't here, or of one nested class,
    /// rules out the others of the name.
    #[test]
    fn an_import_rules_out_the_others_of_the_name() {
        let screen = "package app\nsealed class Screen {\n    data object Player : Screen()\n}\nfun Call.log() = 1\nclass Model {\n    class Factory\n    val repeat = 1\n}\n";
        let result = "package core\nclass Result {\n    class Success\n}\n";
        let feed = "package ui\nclass Feed {\n    class Success\n}\n";
        let app = "package app\nimport lib.Player\nimport lib.Call\nimport ui.Feed.Success\nfun use(a: Call.Factory) {\n    Player.repeat\n    Call.log()\n    check<Success>()\n}\n";
        let (dir, index) = project(&[("app/Screen.kt", screen), ("core/Result.kt", result), ("ui/Feed.kt", feed), ("app/App.kt", app)]);
        let at = |what: &str, word: &str| {
            let at = app.find(what).unwrap() + what.find(word).unwrap();
            definitions(&index, "app/App.kt", Lang::Kotlin, app, at).iter().map(|t| (t.path.clone(), t.line)).collect::<Vec<_>>()
        };
        assert_eq!(at("Call.Factory", "Factory"), []);
        assert_eq!(at("Player.repeat", "Player"), []);
        assert_eq!(at("Player.repeat", "repeat"), []);
        assert_eq!(at("Call.log", "log"), [("app/Screen.kt".to_owned(), 4)]);
        assert_eq!(at("check<Success>", "Success"), [("ui/Feed.kt".to_owned(), 2)]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Each app module has its own `UiState.Ready`: the member's type is read
    /// from the one of this package.
    #[test]
    fn a_member_s_type_is_read_from_the_package_s_own_class() {
        let tv = "package tv\nsealed class UiState {\n    class Ready(val player: Tv) : UiState()\n}\nclass Tv\n";
        let wear = "package wear\nsealed class UiState {\n    class Ready(val player: Wear) : UiState()\n}\nclass Wear {\n    val episode = 1\n}\nclass Phone {\n    val episode = 2\n}\n";
        let screen = "package wear\nfun show(state: UiState.Ready) = state.player.episode\n";
        let (dir, index) = project(&[("app/tv/State.kt", tv), ("app/wear/State.kt", wear), ("app/wear/Screen.kt", screen)]);
        let found = definitions(&index, "app/wear/Screen.kt", Lang::Kotlin, screen, screen.find("episode").unwrap());
        assert_eq!(found.iter().map(|t| t.line).collect::<Vec<_>>(), [5]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// What shares a name or a line with the declaration without being it: a
    /// type beside the function, another overload, a library call's argument,
    /// the other app module's class.
    #[test]
    fn a_rename_leaves_what_only_looks_like_the_declaration() {
        let ui = "package a\nclass Post\nfun Post(post: Post) = Unit\nfun Int.pad() = pad(1)\nfun Int.pad(by: Int) = by\nclass Margin(val top: Int)\nobject Defaults {\n    val padding = Margin(0)\n}\nfun show(m: M) {\n    m.padding(top = 2)\n    Margin(top = 3)\n}\n";
        let app = "package b\nclass State(val value: Int)\nfun use(s: State) = s.value\n";
        let other = "package b\nclass State(val value: Int)\nfun read(s: State) = s.value\n";
        let (dir, index) = project(&[("a/Ui.kt", ui), ("phone/build.gradle.kts", ""), ("watch/build.gradle.kts", ""), ("phone/src/main/kotlin/b/State.kt", app), ("watch/src/main/kotlin/b/State.kt", other)]);
        let ours = |declaration: &str, line: u32, word: &str, path: &str, text: &str| {
            let mut same = SameSymbol::new(&index, declaration, line, word).unwrap();
            text.match_indices(word).map(|(at, _)| same.other_at(path, text, at).is_none()).collect::<Vec<_>>()
        };
        // `fun Post`, not the type beside it.
        assert_eq!(ours("a/Ui.kt", 2, "Post", "a/Ui.kt", ui), [false, true, false]);
        // `pad()`: its declaration, not the call of `pad(by)` or that one.
        assert_eq!(ours("a/Ui.kt", 3, "pad", "a/Ui.kt", ui)[..3], [true, false, false]);
        // `top = 2` is a library `padding`'s, not `Margin`'s.
        assert_eq!(ours("a/Ui.kt", 5, "top", "a/Ui.kt", ui), [true, false, true]);
        let state = "phone/src/main/kotlin/b/State.kt";
        assert_eq!(ours(state, 1, "value", "watch/src/main/kotlin/b/State.kt", other), [false, false]);
        assert_eq!(ours(state, 1, "value", state, app), [true, true]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn leaves_other_symbols_out_of_a_rename() {
        let calc = "package ex\n\nopen class Calc {\n    open fun add(a: Int, b: Int) = a + b\n}\n";
        let other = "package ex\n\nclass Other {\n    fun add(x: Int) = x\n}\n";
        let sub = "package ex\n\nclass Sub : Calc() {\n    override fun add(a: Int, b: Int) = 0\n}\n";
        let uses = "package ex\n\nfun use(c: Calc, o: Other) {\n    c.add(1, 2)\n    o.add(3)\n    val add = 4\n    println(add)\n}\n";
        let make = "package ex\n\nfun make() = Calc()\n";
        let (dir, index) = project(&[("ex/Calc.kt", calc), ("ex/Other.kt", other), ("ex/Sub.kt", sub), ("ex/Use.kt", uses), ("ex/Make.kt", make)]);
        let mut found = rename_hits(&index, &dir, "add");
        mark_other_symbols(&index, &dir, "ex/Calc.kt", 3, "add", &mut found);
        let marks: Vec<(&str, u32, Option<&str>)> = found.iter().map(|o| (o.path.as_str(), o.line, o.other.as_deref())).collect();
        for expected in [
            ("ex/Calc.kt", 3, None),
            ("ex/Sub.kt", 3, None),
            ("ex/Use.kt", 3, None),
            ("ex/Other.kt", 3, Some("Other.add")),
            ("ex/Use.kt", 4, Some("Other.add")),
            ("ex/Use.kt", 5, Some("a parameter or local variable")),
            ("ex/Use.kt", 6, Some("a parameter or local variable")),
        ] {
            assert!(marks.contains(&expected), "{expected:?} in {marks:?}");
        }
        // A class: its constructor calls are its uses.
        let mut found = rename_hits(&index, &dir, "Calc");
        mark_other_symbols(&index, &dir, "ex/Calc.kt", 2, "Calc", &mut found);
        assert!(found.iter().all(|o| o.other.is_none()), "{found:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn doc_comments_refer_to_what_they_name() {
        let topic = "package ex\n\n/**\n * A topic, see [Topic.title] and [title]; Topic is a word.\n * @property title [Other.title] of the Topic\n */\nclass Topic(private val title: String) {\n    /** [load] and [Other.load]. */\n    fun load() = title\n}\n";
        let other = "package ex\n\n/** Not a [Topic], [ex.Topic] or [b.Topic]. */\nclass Other(val title: String) {\n    fun load() = 1\n}\n";
        let java = "package ex;\n\n/**\n * {@link Topic#load() Topic}, {@code Topic}.\n * @see Other#load\n */\nclass Use {}\n";
        let (dir, index) = project(&[("ex/Topic.kt", topic), ("ex/Other.kt", other), ("ex/Use.java", java)]);
        let renamed = |line: u32, word: &str| -> Vec<(String, u32, u32)> {
            let mut found = rename_hits(&index, &dir, word);
            mark_other_symbols(&index, &dir, "ex/Topic.kt", line, word, &mut found);
            let mut ours: Vec<_> = found.into_iter().filter(|o| o.code && o.other.is_none()).map(|o| (o.path.trim_start_matches("ex/").to_owned(), o.line, o.col)).collect();
            ours.sort();
            ours
        };
        let at = |path: &str, line: u32, col: u32| (path.to_owned(), line, col);
        assert_eq!(renamed(6, "Topic"), [at("Other.kt", 2, 11), at("Other.kt", 2, 23), at("Topic.kt", 3, 17), at("Topic.kt", 6, 6), at("Use.java", 3, 10)]);
        assert_eq!(renamed(6, "title"), [at("Topic.kt", 3, 23), at("Topic.kt", 3, 35), at("Topic.kt", 4, 13), at("Topic.kt", 6, 24), at("Topic.kt", 8, 17)]);
        assert_eq!(renamed(8, "load"), [at("Topic.kt", 7, 9), at("Topic.kt", 8, 8), at("Use.java", 3, 16)]);
        // Find Usages has them, and no other words of a comment.
        let found = usages(&index, &dir, "Topic", Some(Lang::Kotlin));
        assert_eq!(found.iter().filter(|u| u.path == "ex/Topic.kt").map(|u| (u.line, u.col)).collect::<Vec<_>>(), [(6, 6), (3, 17)]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn named_arguments_name_parameters_not_properties() {
        let model = "package ex\n\nclass Model {\n    val state = 1\n}\n";
        let data = "package ex\n\ndata class Point(val x: Int, val y: Int)\n";
        let uses = "package ex\n\nfun screen(state: Int) = state\n\nfun use(m: Model, p: Point) {\n    screen(state = m.state)\n    screen(\n        state = 2,\n    )\n    p.copy(x = 3)\n    Point(x = 4, y = 5)\n    println(p.x == 1)\n}\n";
        let (dir, index) = project(&[("ex/Model.kt", model), ("ex/Point.kt", data), ("ex/Use.kt", uses)]);
        let mut found = rename_hits(&index, &dir, "state");
        mark_other_symbols(&index, &dir, "ex/Model.kt", 3, "state", &mut found);
        let marks: Vec<(u32, u32, bool)> = found.iter().filter(|o| o.path == "ex/Use.kt").map(|o| (o.line, o.col, o.other.is_some())).collect();
        // `m.state` is ours; the `state =` labels name screen's parameter.
        for expected in [(5, 11, true), (5, 21, false), (7, 8, true)] {
            assert!(marks.contains(&expected), "{expected:?} in {marks:?}");
        }
        // A constructor parameter's property is what `copy(x =)` and `Point(x =)` name.
        let mut found = rename_hits(&index, &dir, "x");
        mark_other_symbols(&index, &dir, "ex/Point.kt", 2, "x", &mut found);
        let uses: Vec<&crate::domain::rename::Occurrence> = found.iter().filter(|o| o.path == "ex/Use.kt").collect();
        assert_eq!(uses.len(), 3, "{uses:?}");
        assert!(uses.iter().all(|o| o.other.is_none()), "{uses:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_constructors_calls_are_its_own() {
        let boxed = "package a;\n\npublic class Box {\n    public Box(int size) {}\n    public Box() { this(1); }\n}\n";
        let other = "package b;\n\npublic class Box {\n    public Box(int size) {}\n}\n";
        let uses = "package a;\n\nclass Use extends Box {\n    Use() { super(2); }\n    Box make() { return new Box(3); }\n}\n";
        let theirs = "package b;\n\nclass Theirs {\n    Box make() { return new Box(4); }\n}\n";
        let (dir, index) = project(&[("a/Box.java", boxed), ("b/Box.java", other), ("a/Use.java", uses), ("b/Theirs.java", theirs)]);
        let mut same = SameSymbol::new(&index, "a/Box.java", 3, "Box").unwrap();
        let mut other_at = |path: &str, text: &str| -> Vec<Option<String>> {
            let calls = crate::index::introduce_parameter::call_sites(Lang::Java, text, "Box", 1);
            calls.iter().map(|c| same.other_at(path, text, c.name_range.start)).collect()
        };
        assert_eq!(other_at("a/Use.java", uses), [None, None]);
        assert_eq!(other_at("a/Box.java", boxed), [None]);
        assert_eq!(other_at("b/Theirs.java", theirs), [Some("Box.Box".to_owned())]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finds_overrides_above_and_below() {
        let shape = "package ex\n\ninterface Shape {\n    fun area(scale: Double): Double\n}\n";
        let square = "package ex\n\nopen class Square : Shape {\n    override fun area(scale: Double) = scale\n    fun area() = 1.0\n}\n";
        let tile = "package ex\n\nclass Tile : Square() {\n    override fun area(s: Double) = s * 2\n}\n";
        let other = "package ex\n\nclass Room {\n    fun area(scale: Double) = scale\n}\n";
        let (dir, index) = project(&[("ex/Shape.kt", shape), ("ex/Square.kt", square), ("ex/Tile.kt", tile), ("ex/Room.kt", other)]);
        let mut found = SameSymbol::new(&index, "ex/Square.kt", 3, "area").unwrap().overrides();
        found.sort();
        assert_eq!(found.iter().map(|(p, l, _)| (p.as_str(), *l)).collect::<Vec<_>>(), [("ex/Shape.kt", 3), ("ex/Tile.kt", 3)]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn overrides_of_a_namesake_are_not_ours() {
        let job = "package ex;\npublic class Job {\n  public interface Factory {\n    void create();\n  }\n}\n";
        let view = "package ex;\npublic class View {\n  public interface Factory {\n    void create();\n  }\n}\n";
        let a = "package ex\n\nclass A : Job.Factory {\n    override fun create() {}\n}\n";
        let b = "package ex\n\nclass B : View.Factory {\n    override fun create() {}\n}\n";
        let (dir, index) = project(&[("ex/Job.java", job), ("ex/View.java", view), ("ex/A.kt", a), ("ex/B.kt", b)]);
        let overrides = |path, line| SameSymbol::new(&index, path, line, "create").unwrap().overrides().into_iter().map(|(p, _, _)| p).collect::<Vec<_>>();
        assert_eq!(overrides("ex/Job.java", 3), ["ex/A.kt"]);
        assert_eq!(overrides("ex/B.kt", 3), ["ex/View.java"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_same_named_class_of_another_package_is_another_type() {
        let ours = "package demo\n\nclass Repo {\n    fun load() = 1\n}\n";
        let theirs = "package other\n\nclass Repo {\n    fun load() = 2\n}\n";
        let uses = "package other\n\nfun use(r: Repo) = r.load()\n";
        let (dir, index) = project(&[("demo/Repo.kt", ours), ("other/Repo.kt", theirs), ("other/Use.kt", uses)]);
        let mut same = SameSymbol::new(&index, "demo/Repo.kt", 3, "load").unwrap();
        assert_eq!(same.other_at("other/Repo.kt", theirs, theirs.find("load").unwrap()), Some("Repo.load".to_owned()));
        assert_eq!(same.other_at("other/Use.kt", uses, uses.rfind("load").unwrap()), Some("Repo.load".to_owned()));
        assert!(same.overrides().is_empty());
        // An import of ours from the other package names ours.
        let imported = "package other\n\nimport demo.Repo\n\nfun use(r: Repo) = r.load()\n";
        assert_eq!(same.other_at("other/Use.kt", imported, imported.rfind("load").unwrap()), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tells_same_named_classes_apart_by_package() {
        let a = "package a;\n\npublic class Box {\n    public Box() {}\n}\n";
        let b = "package b;\n\npublic class Box {}\n";
        let c = "package c;\n\npublic class Outer {\n    public static class Box {}\n}\n";
        let same = "package a;\n\nclass Use { Box box; }\n";
        let single = "package a;\n\nimport b.Box;\n\nclass Use { Box box; }\n";
        let star = "package d;\n\nimport b.*;\n\nclass Use { Box box; }\n";
        let qualified = "package a;\n\nclass Use { b.Box box; }\n";
        let nested = "package a\n\nimport c.Outer.Box\n\nval box: Box? = null\n";
        let (dir, index) = project(&[("a/Box.java", a), ("b/Box.java", b), ("c/Outer.java", c)]);
        let resolve = |path: &str, lang: Lang, text: &str| definitions(&index, path, lang, text, text.rfind("Box").unwrap()).into_iter().map(|t| t.path).collect::<Vec<_>>();
        assert_eq!(resolve("a/Use.java", Lang::Java, same), ["a/Box.java"]);
        assert_eq!(resolve("a/Use.java", Lang::Java, single), ["b/Box.java"]);
        assert_eq!(resolve("d/Use.java", Lang::Java, star), ["b/Box.java"]);
        assert_eq!(resolve("a/Use.java", Lang::Java, qualified), ["b/Box.java"]);
        assert_eq!(resolve("a/Use.kt", Lang::Kotlin, nested), ["c/Outer.java"]);
        // `new Box(…)` goes to the constructor.
        let call = "package a;\n\nclass Use { Object box = new Box(); }\n";
        let targets = definitions(&index, "a/Use.java", Lang::Java, call, call.rfind("Box").unwrap());
        assert_eq!(targets.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["constructor · Java"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finds_the_uses_of_an_import_alias() {
        let repo = "package data\n\nclass Repo\n";
        let other = "package other\n\nclass Repo\n";
        let uses = "package app\n\nimport data.Repo as DataRepo\nimport other.Repo as OtherRepo\n\nfun make(o: OtherRepo): DataRepo = DataRepo()\n";
        let (dir, index) = project(&[("data/Repo.kt", repo), ("other/Repo.kt", other), ("app/Use.kt", uses)]);
        // Go to Declaration from the alias.
        let targets = definitions(&index, "app/Use.kt", Lang::Kotlin, uses, at(uses, "DataRepo()"));
        assert_eq!(targets.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(), ["data/Repo.kt"]);
        // Find Usages lists the alias's uses, and not the other class's.
        let mut found = usages(&index, &dir, "Repo", Some(Lang::Kotlin));
        let read = |p: &str| std::fs::read_to_string(dir.join(p)).ok();
        assert!(retain_same(&index, "data/Repo.kt", 2, "Repo", &read, &Default::default(), &mut found));
        let mut shown: Vec<(String, u32, u32)> = found.into_iter().map(|u| (u.path, u.line, u.col)).collect();
        shown.sort();
        assert_eq!(shown, [("app/Use.kt".to_owned(), 2, 12), ("app/Use.kt".to_owned(), 5, 24), ("app/Use.kt".to_owned(), 5, 35), ("data/Repo.kt".to_owned(), 2, 6)]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn resolves_within_the_modules_a_file_sees() {
        let app_build = "dependencies { implementation(project(\":core\")) }\n";
        let core = "package core\n\nclass Repo\n";
        let other = "package other\n\nclass Repo\n";
        let app = "package app\n\nfun make() = Repo()\n";
        let (dir, index) = project(&[
            ("app/build.gradle.kts", app_build),
            ("core/build.gradle.kts", ""),
            ("other/build.gradle.kts", ""),
            ("core/src/main/kotlin/core/Repo.kt", core),
            ("other/src/main/kotlin/other/Repo.kt", other),
            ("app/src/main/kotlin/app/App.kt", app),
        ]);
        let targets = definitions(&index, "app/src/main/kotlin/app/App.kt", Lang::Kotlin, app, at(app, "Repo()"));
        let paths: Vec<&str> = targets.iter().map(|t| t.path.as_str()).collect();
        assert_eq!(paths, ["core/src/main/kotlin/core/Repo.kt"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn at(text: &str, needle: &str) -> usize {
        text.find(needle).unwrap() + 1
    }

    #[test]
    fn jumps_across_jni_and_ffi() {
        let java = "package com.ex;\npublic class Native {\n  public static native int add(int a, int b);\n  int use() { return add(1, 2); }\n}\n";
        let c = "#include <jni.h>\nJNIEXPORT jint JNICALL Java_com_ex_Native_add(JNIEnv *env, jclass c, jint a, jint b) { return rust_add(a, b); }\nint rust_add(int a, int b);\n";
        let rust = "#[no_mangle]\npub extern \"C\" fn rust_add(a: i32, b: i32) -> i32 { a + b }\n";
        let dart = "final add = lib.lookupFunction<A, B>('rust_add');\n";
        let (dir, index) = project(&[("app/src/main/java/com/ex/Native.java", java), ("app/src/main/cpp/native.c", c), ("rust/src/lib.rs", rust), ("lib/ffi.dart", dart)]);

        // Java native method → C implementation.
        let t = definitions(&index, "app/src/main/java/com/ex/Native.java", Lang::Java, java, at(java, "add(int a"));
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].path.as_str(), t[0].line), ("app/src/main/cpp/native.c", 1));
        // A call to the native method resolves to the Java declaration.
        let t = definitions(&index, "app/src/main/java/com/ex/Native.java", Lang::Java, java, at(java, "add(1"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("app/src/main/java/com/ex/Native.java", 2));
        // C implementation → Java native declaration.
        let t = definitions(&index, "app/src/main/cpp/native.c", Lang::C, c, at(c, "Java_com"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("app/src/main/java/com/ex/Native.java", 2));
        // A C call whose only C match is a prototype → the Rust implementation.
        let t = definitions(&index, "app/src/main/cpp/native.c", Lang::C, c, at(c, "rust_add(a"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("rust/src/lib.rs", 1));
        // C prototype → Rust #[no_mangle] function.
        let t = definitions(&index, "app/src/main/cpp/native.c", Lang::C, c, at(c, "rust_add(int"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("rust/src/lib.rs", 1));
        // Dart FFI lookup → Rust.
        let t = definitions(&index, "lib/ffi.dart", Lang::Dart, dart, at(dart, "rust_add"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("rust/src/lib.rs", 1));
        // Find Usages of the Rust export reaches C and Dart.
        let u = usages(&index, &dir, "rust_add", Some(Lang::Rust));
        let paths: HashSet<&str> = u.iter().map(|u| u.path.as_str()).collect();
        assert!(paths.contains("lib/ffi.dart") && paths.contains("app/src/main/cpp/native.c") && paths.contains("rust/src/lib.rs"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn swift_reaches_objc() {
        let objc = "@interface GGLoader : NSObject\n- (instancetype)initWithURL:(NSURL *)url;\n- (void)start;\n@end\n";
        let swift = "let l = GGLoader.init(url: u)\nl.start()\n";
        let (dir, index) = project(&[("Sources/GGLoader.h", objc), ("App/Main.swift", swift)]);
        let t = definitions(&index, "App/Main.swift", Lang::Swift, swift, at(swift, "GGLoader"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("Sources/GGLoader.h", 0));
        let t = definitions(&index, "App/Main.swift", Lang::Swift, swift, at(swift, "start"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("Sources/GGLoader.h", 2));
        let t = definitions(&index, "App/Main.swift", Lang::Swift, swift, at(swift, "init"));
        assert_eq!((t[0].path.as_str(), t[0].line), ("Sources/GGLoader.h", 1));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn types_and_text_occurrences() {
        let java = "package com.ex;\npublic class Text {\n  public Text() {}\n  public Text(int n) {}\n  // twice in comment\n  public int twice(int v) { String s = \"twice\"; return v * 2; }\n}\n";
        let kt = "package com.ex\n\nfun greet(name: Text) {\n    val t = Text(1)\n    println(\"${twice(1)} $name\")\n}\n";
        let other = "package com.other;\npublic class Text {}\n";
        let (dir, index) = project(&[("app/com/ex/Text.java", java), ("app/com/ex/Main.kt", kt), ("lib/com/other/Text.java", other)]);
        // A type position goes to the class, not its constructors.
        let t = definitions(&index, "app/com/ex/Main.kt", Lang::Kotlin, kt, at(kt, "Text)"));
        assert!(t.iter().all(|t| t.line == 1), "{t:?}");
        // `import com.other.Text` names that package's class only.
        let imports = format!("import com.other.Text\n{kt}");
        let t = definitions(&index, "app/com/ex/Main.kt", Lang::Kotlin, &imports, at(&imports, "Text\n"));
        assert_eq!(t.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(), ["lib/com/other/Text.java"]);
        // Comments and strings aren't usages; interpolated code is.
        let u = usages(&index, &dir, "twice", Some(Lang::Java));
        let lines: Vec<(&str, u32)> = u.iter().map(|u| (u.path.as_str(), u.line)).collect();
        assert_eq!(lines, [("app/com/ex/Text.java", 5), ("app/com/ex/Main.kt", 4)]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn own_constants_win_in_deep_folders() {
        // Nine folders deep, as Android sources are: the shared path alone
        // must not rank another file's `TAG` with this one's.
        let dir = "app/src/main/java/org/example/shop/data/db";
        let a = "class Orders {\n  companion object {\n    private val TAG = \"o\"\n  }\n  fun f() = log(TAG)\n  class Row {\n    companion object {\n      private val TAG = \"r\"\n    }\n    fun g() = log(TAG)\n  }\n}\n";
        let b = "class Users {\n  companion object {\n    private val TAG = \"u\"\n  }\n  fun f() = log(TAG)\n}\n";
        let (root, index) = project(&[(&format!("{dir}/Orders.kt"), a), (&format!("{dir}/Users.kt"), b)]);
        let path = format!("{dir}/Orders.kt");
        let lines = |offset: usize| definitions(&index, &path, Lang::Kotlin, a, offset).iter().map(|t| (t.path.ends_with("Orders.kt"), t.line)).collect::<Vec<_>>();
        assert_eq!(lines(a.find("log(TAG)").unwrap() + 4), vec![(true, 2)]);
        assert_eq!(lines(a.rfind("log(TAG)").unwrap() + 4), vec![(true, 7)]);
        // So Find Usages of it doesn't list the other class's uses.
        let mut found = usages(&index, &root, "TAG", Some(Lang::Kotlin));
        let read = |p: &str| std::fs::read_to_string(root.join(p)).ok();
        assert!(retain_same(&index, &path, 2, "TAG", &read, &Default::default(), &mut found));
        assert_eq!(found.iter().map(|u| (u.path == path, u.line)).collect::<Vec<_>>(), [(true, 2), (true, 4)]);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_java_name_without_parentheses_is_no_method() {
        let a = "class Query {\n  private boolean open;\n  Query open(boolean open) {\n    this.open = open;\n    return this;\n  }\n}\n";
        let (root, index) = project(&[("Query.java", a)]);
        let found = definitions(&index, "Query.java", Lang::Java, a, a.find("this.open").unwrap() + 5);
        assert_eq!(found.iter().map(|t| t.line).collect::<Vec<_>>(), [1]);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn usages_read_the_open_file_from_its_text() {
        let saved = "package ex\n\nclass Counter {\n    private var count = 0\n    fun inc() { count += 1 }\n}\n";
        let (dir, index) = project(&[("Counter.kt", saved)]);
        let edited = "package ex\n\nclass Counter {\n    val extra = 2\n    private var count = 0\n    fun inc() { count += 1 }\n    // count\n    fun get() = count\n}\n";
        let open = HashMap::from([("Counter.kt".to_owned(), edited.to_owned())]);
        let u = usages_with(&index, &dir, "count", Some(Lang::Kotlin), &open);
        let lines: Vec<(u32, &str)> = u.iter().map(|u| (u.line, u.text.as_str())).collect();
        assert_eq!(lines, [(4, "private var count = 0"), (5, "fun inc() { count += 1 }"), (7, "fun get() = count")]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_unqualified_property_is_the_enclosing_class_member() {
        let counter = "package ex\n\nclass Counter {\n    private var count = 0\n    fun inc() { count += 1 }\n}\n";
        let other = "package ex\n\ndata class Line(val count: Int)\nval count = 3\n";
        let (dir, index) = project(&[("Counter.kt", counter), ("Line.kt", other)]);
        let t = definitions(&index, "Counter.kt", Lang::Kotlin, counter, at(counter, "count +="));
        assert_eq!(t.iter().map(|t| (t.path.as_str(), t.line)).collect::<Vec<_>>(), [("Counter.kt", 3)]);
        // Outside any class declaring it: the top-level one and the member both stay candidates.
        let free = "package ex\n\nfun f() = count\n";
        let t = definitions(&index, "Free.kt", Lang::Kotlin, free, at(free, "count\n"));
        assert!(t.iter().any(|t| t.path == "Line.kt" && t.line == 3), "{t:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_call_with_arguments_types_its_member() {
        let repo = "package ex.data\n\nclass Repo(val id: Int) {\n    fun load(times: Int): Int = id\n}\n";
        let other = "package ex\n\nclass Orders {\n    fun load(context: Int) = 0\n}\n";
        let (dir, index) = project(&[("Repo.kt", repo), ("Orders.kt", other)]);
        for use_ in ["fun x() = ex.data.Repo(1).load(2)\n", "fun x() = Repo(f(1), \"(\").load(2)\n", "fun x() = (y as Repo).load(2)\n", "fun x() = Repo(1)!!.load(2)\n"] {
            let text = format!("package ex\n\n{use_}");
            let t = definitions(&index, "Use.kt", Lang::Kotlin, &text, at(&text, "load"));
            assert_eq!(t.iter().map(|t| (t.path.as_str(), t.line)).collect::<Vec<_>>(), [("Repo.kt", 3)], "{use_}");
        }
        assert_eq!(qualifier("a.b(c(1), 2).d", 13).map(|q| q.0).as_deref(), Some("b"));
        assert_eq!(qualifier("foo().d", 6).map(|q| q.0).as_deref(), Some("foo"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn kotlin_lambdas_scopes_and_elements_type_their_receivers() {
        let repo = "package ex\n\nclass Repo(val id: Int) {\n    fun load(): Int = id\n    fun self(): Repo = this\n}\n\nclass Holder {\n    val repo: Repo = Repo(1)\n    val repos: List<Repo> = emptyList()\n    fun get(): Repo = repo\n}\n";
        let other = "package ex\n\nclass Orders {\n    fun load() = 0\n    fun self(): Orders = this\n}\n";
        let (dir, index) = project(&[("Repo.kt", repo), ("Orders.kt", other)]);
        let cases = [
            "fun x(r: Repo) = r.self().load()",
            "fun x(r: Repo?) = r?.let { it.load() }",
            "fun x(r: Repo) = r.also {\n    println(\"{ it }\") // }\n    it.load()\n}",
            "fun x(r: Repo) = with(r) { load() }",
            "fun x(r: Repo) = r.apply { this.load() }",
            "fun x(o: Orders, r: Repo) = o.run { r.run { load() } }",
            "fun x(rs: List<Repo>) = rs.first().load()",
            "fun x(rs: List<Repo>) = rs.filter { it.id > 0 }.sortedBy { it.id }.lastOrNull()?.load()",
            "fun x(h: Holder) = h.repos.first().load()",
            "fun x() { val rs = listOf(Repo(1))\n    rs.map { it.load() } }",
            "fun x(rs: List<Repo>) = rs.forEachIndexed { i, r -> r.load() }",
            "fun x(rs: List<Repo>, os: List<Orders>) = os.forEach { o -> rs.forEach { it.load() } }",
            "fun x(rs: List<Repo>) = rs.map { r: Repo -> r.load() }",
            "fun x(rs: Array<Repo>) = rs.any { when (it.id) { 1 -> true\n else -> it.load() > 0 } }",
        ];
        for c in cases {
            let text = format!("package ex\n\n{c}\n");
            let t = definitions(&index, "Use.kt", Lang::Kotlin, &text, text.rfind("load").unwrap());
            assert_eq!(t.iter().map(|t| (t.path.as_str(), t.line)).collect::<Vec<_>>(), [("Repo.kt", 3)], "{c}");
        }
        // An `it` of the outer lambda isn't an inner one's named parameter.
        let text = "package ex\n\nfun x(o: Orders, rs: List<Repo>) = o.let { rs.forEach { r -> it.load() } }\n";
        let t = definitions(&index, "Use.kt", Lang::Kotlin, text, text.rfind("load").unwrap());
        assert_eq!(t.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(), ["Orders.kt"]);
        // A function's own parameter isn't a lambda's.
        let text = "package ex\n\nfun x(it: Orders) {\n    it.load()\n}\n";
        let t = definitions(&index, "Use.kt", Lang::Kotlin, text, text.rfind("load").unwrap());
        assert_eq!(t.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(), ["Orders.kt"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finds_lines_naming_a_word_and_reuses_parses() {
        let text = "val repo: Repo = x\nval repos = 1 // repo\nprepo()\nfoo(repo, repo)\n";
        assert_eq!(lines_mentioning(text, "repo"), ["val repo: Repo = x", "val repos = 1 // repo", "foo(repo, repo)"]);
        assert_eq!(declared_type(text, "repo").as_deref(), Some("Repo"));
        // Found once for all the names of the kept text and its copies.
        let searched: Vec<_> = ["repo", "repos", "x", "$y", "none", "a b"].map(|name| word_starts(text, name).to_vec()).into();
        let _kept = crate::index::file_facts::keep(text);
        for of in [text, &text.to_owned(), &text[..30]] {
            let found: Vec<_> = ["repo", "repos", "x", "$y", "none", "a b"].map(|name| word_starts(of, name).to_vec()).into();
            assert!(found.iter().zip(&searched).all(|(found, all)| all.starts_with(found) && (of.len() < text.len() || found == all)), "{found:?}");
        }
        assert!(cached_regex(r"\brepo\b").is_some_and(|re| re.is_match("a repo")));
        assert!(cached_regex("(").is_none());
        let a = crate::index::symbols::extract_shared(Lang::Kotlin, "class A { fun f() {} }");
        let b = crate::index::symbols::extract_shared(Lang::Kotlin, "class A { fun f() {} }");
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        assert_eq!(a.len(), 2);
        assert!(!std::sync::Arc::ptr_eq(&a, &crate::index::symbols::extract_shared(Lang::Kotlin, "class A { fun g() {} }")));
    }

    #[test]
    fn a_loop_variable_is_an_element_of_what_it_iterates() {
        let (dir, index) = project(&[("Topic.kt", "class Topic {\n    val name = \"\"\n}\nclass Holder {\n    val topics: List<Topic> = emptyList()\n}\n")]);
        let first = |text: &str| {
            let at = text.rfind(".\n").unwrap() + 1;
            member_receivers(&index, Lang::Kotlin, text, at).and_then(|r| r.first().cloned())
        };
        assert_eq!(first("fun f(topics: List<Topic>) {\n    for (topic in topics) {\n        topic.\n    }\n}\n").as_deref(), Some("Topic"));
        assert_eq!(first("fun f(h: Holder) {\n    for (topic in h.topics.filter { it.name != \"\" }) {\n        topic.\n    }\n}\n").as_deref(), Some("Topic"));
        assert_eq!(first("fun f(n: Int) {\n    for (i in 0 until n) {\n        i.\n    }\n}\n").as_deref(), Some("Int"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_smart_cast_types_its_branch() {
        let (dir, index) = project(&[("State.kt", "sealed interface FeedState {\n    data object Loading : FeedState\n    data class Success(val feed: List<String>) : FeedState\n}\n")]);
        let first = |text: &str| {
            let at = text.find(".\n").or_else(|| text.find(". ")).unwrap() + 1;
            member_receivers(&index, Lang::Kotlin, text, at).and_then(|r| r.first().cloned())
        };
        let f = |body: &str| format!("fun f(state: FeedState, other: FeedState) {{\n{body}\n}}\n");
        assert_eq!(first(&f("    when (state) {\n        is FeedState.Success -> {\n            state.\n        }\n    }")).as_deref(), Some("FeedState.Success"));
        assert_eq!(first(&f("    when (state) {\n        FeedState.Loading -> Unit\n        is FeedState.Success -> state. \n    }")).as_deref(), Some("FeedState.Success"));
        assert_eq!(first(&f("    when {\n        state is FeedState.Success -> list(state. )\n    }")).as_deref(), Some("FeedState.Success"), "the whole branch");
        assert_eq!(first(&f("    when {\n        state is FeedState.Success -> {\n            state.\n        }\n    }")).as_deref(), Some("FeedState.Success"));
        assert_eq!(first(&f("    if (state is FeedState.Success && other != state) {\n        listOf(1).map { state. }\n    }")).as_deref(), Some("FeedState.Success"));
        // Not this variable, or not certain.
        assert_eq!(first(&f("    when (other) {\n        is FeedState.Success -> {\n            state.\n        }\n    }")).as_deref(), Some("FeedState"));
        assert_eq!(first(&f("    if (state is FeedState.Success || other == state) {\n        state.\n    }")).as_deref(), Some("FeedState"));
        assert_eq!(first(&f("    if (other is FeedState.Success) {\n        state.\n    }")).as_deref(), Some("FeedState"));
        // The right of `&&`; after an early exit.
        assert_eq!(first(&f("    if (state is FeedState.Success && state. ) {}")).as_deref(), Some("FeedState.Success"));
        assert_eq!(first(&f("    if (state is FeedState.Success || state. ) {}")).as_deref(), Some("FeedState"));
        assert_eq!(first(&f("    val ok = (state is FeedState.Success) && state. ")).as_deref(), Some("FeedState.Success"), "the test is in its own parentheses");
        assert_eq!(first(&f("    if (state !is FeedState.Success) return\n    listOf(1).map { state. }")).as_deref(), Some("FeedState.Success"));
        assert_eq!(first(&f("    if (state !is FeedState.Success) {\n        return\n    }\n    state.")).as_deref(), Some("FeedState.Success"), "a block that returns");
        assert_eq!(first(&f("    if (state !is FeedState.Success) {\n        log()\n    }\n    state.")).as_deref(), Some("FeedState"), "a block that goes on");
        assert_eq!(first(&f("    if (other == null) {\n        if (state !is FeedState.Success) return\n    }\n    state.")).as_deref(), Some("FeedState"), "an inner block's");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reads_lambda_parameters() {
        assert_eq!(lambda_params(" it.load() }"), None);
        assert_eq!(lambda_params(" a, b: Repo -> a }"), Some(vec![("a".into(), None), ("b".into(), Some("Repo".into()))]));
        assert_eq!(lambda_params(" (k, v), m: Map<String, Int> -> }"), Some(vec![(String::new(), None), ("m".into(), Some("Map".into()))]));
        assert_eq!(lambda_params(" when (it) { 1 -> 2 } }"), None);
        assert_eq!(unmatched_before("f(a, \"(\", g(b)) // (", 14, '(', ')'), Some(1));
        assert_eq!(qualifier("rs.filter { it > \"}\" }.first", 23).map(|q| q.0).as_deref(), Some("filter"));
    }

    #[test]
    fn an_unsaved_files_members_are_typed_from_its_editor_text() {
        let saved = "class Repo {\n    val items: Box = Box()\n}\n\nclass Box {\n    fun open() {}\n}\n";
        let (dir, mut index) = project(&[("Repo.kt", saved)]);
        // Open and edited, not saved: `items` moved down a line.
        let edited = "class Repo {\n    // the box\n    val items: Box = Box()\n}\n\nclass Box {\n    fun open() {}\n}\n";
        index.sync_text("Repo.kt", edited);
        let text = "fun f(repo: Repo) {\n    repo.items.\n}\n";
        let at = text.find("items.").unwrap() + "items.".len();
        assert_eq!(member_receivers(&index, Lang::Kotlin, text, at).unwrap().first().map(String::as_str), Some("Box"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn members_of_an_internal_class_are_internal() {
        let text = "package a\n\ninternal class Repo {\n    fun load() = 1\n    object Cache { val size = 0 }\n}\n\nclass Open {\n    fun load() = 2\n    internal fun hidden() = 3\n}\n";
        let symbols = super::super::symbols::extract(Lang::Kotlin, text);
        let lines: Vec<&str> = text.lines().collect();
        assert!(effectively_internal(&symbols, &lines, 2, "Repo"));
        assert!(effectively_internal(&symbols, &lines, 3, "load"));
        assert!(effectively_internal(&symbols, &lines, 4, "size"));
        assert!(!effectively_internal(&symbols, &lines, 7, "Open"));
        assert!(!effectively_internal(&symbols, &lines, 8, "load"));
        assert!(effectively_internal(&symbols, &lines, 9, "hidden"));
    }

    #[test]
    fn a_file_is_in_its_nearest_gradle_module() {
        let dir = std::env::temp_dir().join(format!("junction-gradle-module-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for module in ["app", "feature/news"] {
            std::fs::create_dir_all(dir.join(module)).unwrap();
            std::fs::write(dir.join(module).join("build.gradle.kts"), "").unwrap();
        }
        std::fs::write(dir.join("build.gradle"), "").unwrap();
        let mut cache = std::collections::HashMap::new();
        assert_eq!(gradle_module(&dir, "app/src/main/java/a/A.kt", &mut cache), "app");
        assert_eq!(gradle_module(&dir, "app/src/test/java/a/ATest.kt", &mut cache), "app");
        assert_eq!(gradle_module(&dir, "feature/news/src/main/N.kt", &mut cache), "feature/news");
        assert_eq!(gradle_module(&dir, "feature/Other.kt", &mut cache), "");
        assert_eq!(gradle_module(&dir, "Top.kt", &mut cache), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn private_members_are_used_in_their_class() {
        let kotlin = "package ex\n\nclass A {\n    private var count = 0\n    inner class In { fun f() = count }\n    companion object Named {\n        private const val MAX = 1\n    }\n}\n\nclass B {\n    private val count = 1\n}\nprivate fun top() = 1\n";
        let symbols = crate::index::symbols::extract(Lang::Kotlin, kotlin);
        let lines: Vec<&str> = kotlin.lines().collect();
        assert_eq!(private_lines(Lang::Kotlin, &symbols, &lines, 3, "count"), Some((2, 8)));
        assert_eq!(private_lines(Lang::Kotlin, &symbols, &lines, 11, "count"), Some((10, 12)));
        // A companion object's: the class around it.
        assert_eq!(private_lines(Lang::Kotlin, &symbols, &lines, 6, "MAX"), Some((2, 8)));
        assert_eq!(private_lines(Lang::Kotlin, &symbols, &lines, 13, "top"), Some((0, u32::MAX)));
        // Kotlin: a nested class's private member stays in it; Java: the top-level class.
        let nested = "class A {\n    class N {\n        private val x = 1\n    }\n}\n";
        let symbols = crate::index::symbols::extract(Lang::Kotlin, nested);
        assert_eq!(private_lines(Lang::Kotlin, &symbols, &nested.lines().collect::<Vec<_>>(), 2, "x"), Some((1, 3)));
        let java = "class A {\n    static class N {\n        private int x = 1;\n    }\n}\n";
        let symbols = crate::index::symbols::extract(Lang::Java, java);
        assert_eq!(private_lines(Lang::Java, &symbols, &java.lines().collect::<Vec<_>>(), 2, "x"), Some((0, 4)));
    }

    #[test]
    fn finds_private_declarations() {
        assert!(declared_private("    private var count = 0", "count"));
        assert!(declared_private("  private static final int count = 1;", "count"));
        assert!(declared_private("private fun helper() {}", "helper"));
        assert!(!declared_private("    var count = 0 // private", "count"));
        assert!(!declared_private("    internal val privateCount = 0", "privateCount"));
        assert!(!declared_private("fun inc() { count += 1 }", "count"));
        assert!(declared_with("    internal val privateCount = 0", "privateCount", "internal"));
        assert!(declared_with("internal fun helper() {}", "helper", "internal"));
        assert!(!declared_with("fun internalHelper() = internal()", "internalHelper", "internal"));
    }

    #[test]
    fn a_comments_full_stop_starts_no_member() {
        let found = |text: &str| qualifier(text, text.len()).map(|(word, _)| word);
        assert_eq!(found("load()\n    // Loads all of them.\n    "), None);
        assert_eq!(found("load() /* All of them. */\n    "), None);
        assert_eq!(found("topics // All of them.\n    // And more.\n    .").as_deref(), Some("topics"));
        assert_eq!(found("val url = \"https://a.b\"\n    .").as_deref(), None);
        assert_eq!(found("topics\n    .map { it }\n    ?.").as_deref(), Some("map"));
        // In the comment itself.
        assert_eq!(found("// See Topic.").as_deref(), Some("Topic"));
    }

    #[test]
    fn lexes_comments_and_strings() {
        let src = "a /* b */ c // d\ne \"f $g ${h}\" 'i' x<'a>";
        let ranges = comments_and_strings(src, Lang::Kotlin);
        let parts: Vec<&str> = ranges.iter().map(|r| &src[r.clone()]).collect();
        assert_eq!(parts, ["/* b */", "// d", "\"f $", " ${", "}\"", "'i'", "'a>"]);
        let rust = "fn f<'a>(x: &'a str) -> char { 'x' }";
        let parts: Vec<&str> = comments_and_strings(rust, Lang::Rust).iter().map(|r| &rust[r.clone()]).collect();
        assert_eq!(parts, ["'x'"]);
        // Those in a template's code; a quote in a quoted name; one not closed.
        let kotlin = "f(\"a ${b(\", \") /* c */}\", `isn't`, 'd)\ne('f')";
        let parts: Vec<&str> = comments_and_strings(kotlin, Lang::Kotlin).iter().map(|r| &kotlin[r.clone()]).collect();
        assert_eq!(parts, ["\"a ${", "\", \"", "/* c */", "}\"", "'d)", "'f'"]);
        // Multi-byte characters inside a triple-quoted string (a panic once).
        let emoji = "val s = \"\"\"\n  \u{1F44D} ok\n\"\"\"\nval t = \"\u{1F44D}\" // \u{1F44D}";
        let parts: Vec<&str> = comments_and_strings(emoji, Lang::Kotlin).iter().map(|r| &emoji[r.clone()]).collect();
        assert_eq!(parts, ["\"\"\"\n  \u{1F44D} ok\n\"\"\"", "\"\u{1F44D}\"", "// \u{1F44D}"]);
    }

    #[test]
    fn fuzzy_matching() {
        assert!(fuzzy_score("rc", "RepoCache").unwrap() > fuzzy_score("rc", "parcel").unwrap_or(-100));
        assert!(fuzzy_score("xyz", "RepoCache").is_none());
        assert!(fuzzy_score("repo", "repo").unwrap() > fuzzy_score("repo", "repository_view").unwrap());
    }
}

#[cfg(test)]
#[test]
fn a_call_with_a_data_class_s_arguments_is_its_constructor() {
    let declared = "package a\n\ndata class Message(val author: String, val content: String, val image: Int? = null)\n";
    let user = "package a\n\nfun f(me: String) {\n    add(Message(me, \"hi\"))\n}\n\n@Composable\nfun Message(\n    onClick: (String) -> Unit,\n    msg: Message,\n    isMe: Boolean,\n    onVideo: (uri: String, text: String) -> Unit = { _, _ -> },\n) {}\n";
    let (dir, index) = tests::project(&[("src/a/D.kt", declared), ("src/a/U.kt", user)]);
    let found = definitions(&index, "src/a/U.kt", Lang::Kotlin, user, user.find("Message(me").unwrap());
    assert_eq!(found.iter().map(|t| (t.path.as_str(), t.line)).collect::<Vec<_>>(), [("src/a/D.kt", 2)]);
    std::fs::remove_dir_all(dir).ok();
}
