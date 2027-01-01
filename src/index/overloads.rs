//! Which of a name's declarations a call means, as far as the index can
//! tell: Go to Declaration and quick documentation go to the one the
//! compiler would pick instead of listing every `partition` of the standard
//! library. Kotlin's rules, in their order: an extension applies to the
//! receiver, a member goes before an extension, an import by name before
//! the file's package, `.*` imports and the default ones, the arguments fit
//! the parameters, then the most specific receiver and parameters. What
//! can't be told rules nothing out: several may remain.

use std::collections::HashMap;
use std::ops::Range;

use super::kotlin_signature::{self as signature, arguments, closing, find_top, parts, split_code};
use super::lang::Lang;
use super::nav::{Target, is_word_char};
use super::store::ProjectIndex;
use super::symbols::{Symbol, SymbolKind};
use super::{extensions, implicit_receivers, kotlin_types, sources};
use crate::domain::imports;

/// The use of a name whose declarations are looked for.
pub struct Use<'a> {
    pub index: &'a ProjectIndex,
    pub path: &'a str,
    pub lang: Lang,
    pub text: &'a str,
    pub word: &'a str,
    pub range: Range<usize>,
    /// The receiver's classes, nearest first; empty when not known.
    pub receivers: &'a [String],
}

/// A declaration found, and whether it is a member of the receiver's type.
pub struct Found<'a> {
    pub target: &'a Target,
    pub member: bool,
}

/// What a call passes.
#[derive(Debug)]
struct Argument {
    name: Option<String>,
    ty: Option<String>,
    lambda: bool,
    null: bool,
    /// An integer literal, which any integer type takes.
    integer: bool,
}

#[derive(Debug)]
struct Call {
    args: Vec<Argument>,
    /// The lambda after the parentheses.
    trailing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Parameter {
    pub(super) name: String,
    pub(super) ty: String,
    pub(super) default: bool,
    pub(super) vararg: bool,
}

/// Costs of an argument's type against a parameter's, from the same class.
const ANY: u32 = 80;
const GENERIC: u32 = 90;
/// The argument's class isn't known, or the parameter's may be an alias.
const UNSURE: u32 = 50;
const UNLIKELY: u32 = 120;

/// What is left of the declarations found.
#[derive(Debug, Default)]
pub struct Chosen {
    pub keep: Vec<usize>,
    /// The file sees all of them, or they are the receiver's own: no guess
    /// by where they are declared is needed.
    pub visible: bool,
}

/// The positions in `found` of the declarations the use can mean, or None
/// when it says nothing.
pub fn choose(at: &Use, found: &[Found]) -> Option<Chosen> {
    if found.len() < 2 || !matches!(at.lang, Lang::Kotlin | Lang::Java) {
        return None;
    }
    let symbols: Vec<Option<(&Symbol, Lang)>> = found
        .iter()
        .map(|f| {
            let entry = at.index.file(&f.target.path)?;
            let s = entry.symbols.iter().find(|s| s.line == f.target.line && s.col == f.target.col && s.name == f.target.name)?;
            Some((s, entry.lang))
        })
        .collect();
    let mut keep: Vec<usize> = (0..found.len()).collect();
    // Keeps those a rule holds for, unless it holds for none.
    let narrow = |keep: &mut Vec<usize>, rule: &dyn Fn(usize) -> bool| {
        if keep.iter().any(|i| rule(*i)) {
            keep.retain(|i| rule(*i));
        }
    };
    let extension = |i: usize| symbols[i].is_some_and(|(s, lang)| lang == Lang::Kotlin && extensions::says(s, "extension"));
    let kind = |i: usize| symbols[i].map(|(s, _)| s.kind);
    let call = Call::at(at);
    let mut distances: HashMap<usize, usize> = HashMap::new();
    // Used on a value whose type isn't known: any class's member may be it.
    let mut unknown = false;
    let on_value = super::nav::qualifier(at.text, at.range.start).is_some() || infix(at.text, &at.range).is_some();
    if at.lang == Lang::Kotlin {
        let types = receiver_types(at);
        if !types.is_empty() {
            for e in extensions::applying(at.index, &types, &|name| name == at.word) {
                if let Some(i) = found.iter().position(|f| f.target.path == e.path && f.target.line == e.symbol.line && f.target.col == e.symbol.col) {
                    distances.insert(i, e.distance.unwrap_or(usize::MAX));
                }
            }
            // On the receiver's type: its members and the extensions of it.
            // Used by name alone, it may be a function without a receiver.
            if on_value {
                narrow(&mut keep, &|i| found[i].member || distances.contains_key(&i));
            } else if !distances.is_empty() {
                narrow(&mut keep, &|i| found[i].member || distances.contains_key(&i) || !extension(i));
            }
        }
        unknown = on_value && distances.is_empty();
        // A property is read, a function is called.
        let is_type = |i: usize| symbols[i].is_some_and(|(s, _)| s.kind.is_type());
        let callable = |i: usize| symbols[i].is_none_or(|(s, _)| s.kind.is_callable() || s.kind.is_type() && s.kind != SymbolKind::Interface);
        let reference = at.text[..at.range.start].trim_end().ends_with("::");
        if !reference {
            narrow(&mut keep, &|i| callable(i) == call.is_some() || call.is_none() && is_type(i));
        }
    }
    let mut texts: HashMap<&str, Option<String>> = HashMap::new();
    for i in &keep {
        let path = found[*i].target.path.as_str();
        texts.entry(path).or_insert_with(|| if path == at.path { Some(at.text.to_owned()) } else { at.index.read_text(path) });
    }
    let source = |i: usize| texts.get(found[i].target.path.as_str()).and_then(|t| t.as_deref());
    // Another file's `private` one can't be meant.
    let private = |i: usize| found[i].target.path != at.path && symbols[i].is_some_and(|(s, _)| s.container.is_none() && source(i).is_some_and(|t| modified(t, s, "private")));
    narrow(&mut keep, &|i| !private(i));
    // How well each takes the arguments; None: not at all.
    let mut fits: HashMap<usize, Option<(u32, bool)>> = HashMap::new();
    if let Some(call) = &call {
        let all: HashMap<usize, Vec<Parameter>> = keep.iter().filter_map(|i| Some((*i, parameters(symbols[*i]?.1, source(*i)?, symbols[*i]?.0)?))).collect();
        for i in &keep {
            let Some((symbol, _)) = symbols[*i] else { continue };
            let Some(mut declared) = all.get(i).cloned() else { continue };
            // The defaults of an `actual` are written at its `expect`.
            if source(*i).is_some_and(|t| modified(t, symbol, "actual")) {
                let named = |params: &[Parameter]| params.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
                for expected in keep.iter().filter(|e| symbols[**e].is_some_and(|(s, _)| source(**e).is_some_and(|t| modified(t, s, "expect")))).filter_map(|e| all.get(e)) {
                    if named(expected) == named(&declared) {
                        declared.iter_mut().zip(expected).for_each(|(p, e)| p.default |= e.default);
                    }
                }
            }
            fits.insert(*i, call.fit(at.index, at.lang, &declared, symbol.kind != SymbolKind::Function && symbol.kind != SymbolKind::Method));
        }
    }
    let fit = |i: usize| fits.get(&i).is_none_or(|f| f.is_some());
    // A member goes before an extension, if it takes the call.
    // Java looks no further than the class that has one of the name.
    if keep.iter().any(|i| found[*i].member && (fit(*i) || at.lang == Lang::Java)) {
        keep.retain(|i| found[*i].member);
    } else if keep.iter().any(|i| !found[*i].member && fit(*i) && distances.contains_key(i)) {
        keep.retain(|i| !found[*i].member);
    }
    narrow(&mut keep, &fit);
    // `A(1)` goes to the constructor of a class that says it in its body.
    if keep.iter().any(|i| kind(*i) == Some(SymbolKind::Constructor) && fits.get(i).is_some_and(|f| f.is_some())) {
        let bare = |i: usize| symbols[i].is_some_and(|(s, lang)| s.kind.is_type() && (lang == Lang::Java || source(i).is_none_or(|t| primary(t, s).is_none())));
        narrow(&mut keep, &|i| !bare(i));
    }
    // `x.apply { … }` is the extension of every type whatever `x` is.
    if unknown && call.as_ref().is_some_and(|c| c.trailing) && !keep.iter().any(|i| found[*i].member) {
        narrow(&mut keep, &|i| fit(i) && symbols[i].is_some_and(|(s, _)| s.detail.as_deref().is_some_and(|d| d.split(' ').any(|w| w == "on:*" || w == "on:*?"))));
    }
    let mut visible = keep.iter().all(|i| found[*i].member) || at.lang == Lang::Java && keep.iter().all(|i| kind(*i) == Some(SymbolKind::Constructor));
    if at.lang == Lang::Kotlin && !keep.iter().any(|i| found[*i].member) {
        let scope = Scope::of(at.text);
        let levels: HashMap<usize, u8> = keep.iter().filter_map(|i| Some((*i, scope.level(at.word, symbols[*i]?.0, source(*i)?)))).collect();
        let level = |i: usize| levels.get(&i).copied().unwrap_or(Scope::UNKNOWN);
        // An unrelated class's member of the name isn't what a visible
        // top-level declaration's name means.
        if let Some(best) = keep.iter().map(|i| level(*i)).min().filter(|l| *l < Scope::UNKNOWN) {
            keep.retain(|i| level(*i) == best || unknown && level(*i) == Scope::UNKNOWN && !extension(*i));
        }
        visible = !unknown && keep.iter().all(|i| level(*i) < Scope::UNKNOWN);
        // A multiplatform library's `expect` and the JVM's `actual` of it.
        let actual = |i: usize| symbols[i].is_some_and(|(s, _)| source(i).is_some_and(|t| modified(t, s, "actual")));
        if keep.iter().any(|i| actual(*i)) {
            narrow(&mut keep, &|i| !symbols[i].is_some_and(|(s, _)| source(i).is_some_and(|t| modified(t, s, "expect"))));
        }
    }
    // The most specific of those left.
    if let Some(nearest) = keep.iter().filter_map(|i| distances.get(i)).min().copied() {
        narrow(&mut keep, &|i| distances.get(&i) == Some(&nearest) || !on_value && !extension(i));
    }
    if visible
        && let Some(best) = keep.iter().filter_map(|i| *fits.get(i)?).min()
    {
        narrow(&mut keep, &|i| fits.get(&i).is_none_or(|f| *f == Some(best)));
    }
    Some(Chosen { keep, visible })
}

/// `target` among the overloads declared with it, in the order of the
/// source: those of its class, or of its file with the same receiver.
/// What a call may still become while its arguments are written.
pub fn declared_with(index: &ProjectIndex, target: &Target) -> Vec<Target> {
    let only = || vec![target.clone()];
    let Some(entry) = index.file(&target.path) else { return only() };
    let Some(own) = entry.symbols.iter().find(|s| s.line == target.line && s.col == target.col && s.name == target.name && s.kind.is_callable()) else { return only() };
    let receiver = |s: &Symbol| s.detail.as_deref().and_then(|d| d.split(' ').find(|w| w.starts_with("on:")).map(str::to_owned));
    let holder = |s: &Symbol| entry.holding_member(s).map(|m| m.line);
    let same = |s: &&Symbol| s.name == own.name && s.kind == own.kind && s.container == own.container && receiver(s) == receiver(own) && holder(s) == holder(own);
    entry.symbols.iter().filter(same).map(|s| super::nav::symbol_target(&target.path, entry.lang, s)).collect()
}

/// Whether the file at `path` imports `word` by name from somewhere else
/// than where `target` is declared: a library that isn't on this machine has
/// the one it means, not the `Text` of another package, nor the `Player`
/// nested in some class.
pub fn imported_from_elsewhere(index: &ProjectIndex, imports: &[(String, String)], word: &str, path: &str, target: &Target) -> bool {
    let mut packages = imports.iter().filter(|(name, _)| name == word).filter_map(|(_, q)| q.rsplit_once('.')).map(|(package, _)| package.trim_end_matches(".Companion")).peekable();
    if packages.peek().is_none() {
        return false;
    }
    // A member shadows an import of its name, as does what this file nests;
    // another file's nested class is only reached by its own import.
    if target.container.is_some() {
        let nested = index.file(&target.path).is_some_and(|e| e.symbols.iter().any(|s| (s.line, s.col) == (target.line, target.col) && s.kind.is_type()));
        if !nested || target.path == path {
            return false;
        }
    }
    let Some(declared) = declared_in(index, &target.path, target.container.as_deref()) else { return false };
    packages.all(|p| p != declared)
}

/// Whether a member `target` can be named `word` alone where the classes of
/// `scope` are around: it is one of theirs, the file imports it, or it is a
/// class (whose visibility its imports and package tell).
pub fn in_scope(index: &ProjectIndex, imports: &[(String, String)], word: &str, scope: &[String], target: &Target) -> bool {
    let Some(container) = target.container.as_deref() else { return true };
    let container = container.strip_suffix(".Companion").unwrap_or(container);
    let holder = container.rsplit(['.', ':']).next().unwrap_or(container);
    // (A constructor is named as its class is.)
    if holder == word || scope.iter().any(|class| class.rsplit('.').next() == Some(holder)) {
        return true;
    }
    if index.file(&target.path).is_some_and(|e| e.symbols.iter().any(|s| (s.line, s.col) == (target.line, target.col) && s.kind.is_type())) {
        return true;
    }
    let Some(declared) = declared_in(index, &target.path, Some(container)) else { return true };
    imports.iter().filter(|(name, _)| name == word).filter_map(|(_, q)| q.rsplit_once('.')).any(|(package, _)| package.trim_end_matches(".Companion") == declared)
}

/// Whether the declaration, or a class around it, is `private`: no other
/// file names it alone.
pub fn private_in_its_file(index: &ProjectIndex, target: &Target) -> bool {
    let Some(entry) = index.file(&target.path).filter(|e| matches!(e.lang, Lang::Java | Lang::Kotlin)) else { return false };
    let Some(text) = index.read_text(&target.path) else { return false };
    let lines: Vec<&str> = text.lines().collect();
    let private = |line: u32, name: &str| lines.get(line as usize).is_some_and(|l| super::nav::declared_private(l, name));
    private(target.line, &target.name)
        || entry.symbols.iter().any(|s| s.kind.is_type() && s.line < target.line && target.line <= s.end_line && private(s.line, &s.name))
}

/// What an import names the declarations of the file at `path` in
/// `container` by: `a.b`, or `a.b.Outer`.
fn declared_in(index: &ProjectIndex, path: &str, container: Option<&str>) -> Option<String> {
    let text = index.read_text(path)?;
    let package = sources::package(&text).unwrap_or_default();
    let holder = container.map(|c| c.replace(':', ".")).unwrap_or_default();
    let holder = holder.trim_end_matches(".Companion");
    Some(match (package.is_empty(), holder.is_empty()) {
        (_, true) => package.to_owned(),
        (true, false) => holder.to_owned(),
        (false, false) => format!("{package}.{holder}"),
    })
}

/// Whether the file imports `class` from a library the index doesn't have:
/// what it is asked for is nothing declared here but an extension.
pub fn of_missing_library(index: &ProjectIndex, imports: &[(String, String)], class: &str) -> bool {
    let mut named = imports.iter().filter(|(name, _)| name == class).filter_map(|(_, q)| q.rsplit_once('.')).peekable();
    named.peek().is_some()
        && named.all(|(package, name)| {
            let package = package.trim_end_matches(".Companion");
            // A generated class (a .proto's) isn't a library's.
            !index.symbols_named(name).any(|(path, entry, s)| !matches!(entry.lang, Lang::Kotlin | Lang::Java) || declared_in(index, path, s.container.as_deref()).is_none_or(|d| d == package))
        })
}

/// Whether the declaration has the modifier on the name's line.
pub(super) fn modified(text: &str, symbol: &Symbol, modifier: &str) -> bool {
    let Some(at) = crate::domain::rename::offset_of(text, symbol.line, symbol.col) else { return false };
    // Not what is before it on that line: `static class A { int b; }`.
    let start = text[..at].rfind(['\n', '{', '}', ';']).map_or(0, |i| i + 1);
    text[start..at].split_whitespace().any(|w| w == modifier)
}

/// Whether it is declared right in an interface.
pub(super) fn in_interface(index: &ProjectIndex, path: &str, symbol: &Symbol) -> bool {
    let Some((entry, container)) = index.file(path).zip(symbol.container.as_deref()) else { return false };
    entry.symbols.iter().any(|s| s.kind == SymbolKind::Interface && s.line <= symbol.line && symbol.line <= s.end_line && super::nested_types::path_of(s) == container)
}

/// The types of the value the name is used on, nearest first; of every
/// implied `this` when it is used by name alone.
fn receiver_types(at: &Use) -> Vec<String> {
    let mut out = match at.receivers.first() {
        Some(_) if super::nav::qualifier(at.text, at.range.start).is_some() => extensions::value_types(at.index, at.text, at.range.start, at.receivers),
        _ => match infix(at.text, &at.range) {
            Some((left, _)) => kotlin_types::type_ending(at.index, at.text, left).map(|ty| extensions::above(at.index, ty.trim_end_matches('?'))).unwrap_or_default(),
            None if super::nav::qualifier(at.text, at.range.start).is_none() => {
                implicit_receivers::at(at.index, at.lang, at.text, at.range.start).iter().flat_map(|r| extensions::above(at.index, r.ty.trim_end_matches('?'))).collect()
            }
            None => Vec::new(),
        },
    };
    // `Modifier.padding()`: the companion object's.
    if let Some(class) = at.receivers.first().filter(|r| super::nav::type_qualified(Lang::Kotlin, at.text, at.range.start, r)) {
        out.extend(extensions::object_types(at.index, class));
    }
    out
}

/// `left name right`, Kotlin's infix call: where the left operand ends, and
/// the right one when it is simple enough to see its end.
pub(super) fn infix(text: &str, name: &Range<usize>) -> Option<(usize, Range<usize>)> {
    let before = &text[..name.start];
    // `/* … */` may stand between an operand and the name.
    let mut left = before.trim_end_matches([' ', '\t']);
    while let Some((rest, _)) = left.strip_suffix("*/").and_then(|l| l.rsplit_once("/*")) {
        left = rest.trim_end_matches([' ', '\t']);
    }
    let mut after = text[name.end..].trim_start_matches([' ', '\t']);
    while let Some((_, rest)) = after.strip_prefix("/*").and_then(|a| a.split_once("*/")) {
        after = rest.trim_start_matches([' ', '\t']);
    }
    let from = text.len() - after.len();
    if left.len() == before.len() || from == name.end || !left.ends_with(|c: char| is_word_char(c) || matches!(c, ')' | ']' | '}' | '"' | '\'')) || !after.starts_with(|c: char| is_word_char(c) || matches!(c, '(' | '"' | '\'' | '{' | '-')) {
        return None;
    }
    let word = left.rsplit(|c: char| !is_word_char(c)).next().unwrap_or_default();
    const KEYWORDS: &[&str] = &["fun", "val", "var", "return", "in", "is", "as", "else", "if", "when", "while", "for", "do", "throw", "class", "object", "interface", "by", "import", "package", "where", "typealias", "case", "new"];
    let labeled = left[..left.len() - word.len()].ends_with('@');
    let next = after.split(|c: char| !is_word_char(c)).next().unwrap_or_default();
    if KEYWORDS.contains(&word) || labeled || matches!(next, "else" | "is" | "as" | "in") {
        return None;
    }
    // `if (a) name -1`: the condition isn't an operand.
    if left.ends_with(')') {
        let open = super::nav::unmatched_before(left, left.len() - 1, '(', ')');
        let head = open.map(|at| left[..at].trim_end()).unwrap_or_default();
        if ["if", "while", "for", "when", "catch"].iter().any(|k| head.strip_suffix(k).is_some_and(|b| !b.ends_with(|c: char| is_word_char(c) || c == '.'))) {
            return None;
        }
    }
    let mut depth = 0;
    let mut quoted = false;
    let end = after.char_indices().find(|(_, c)| {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return true,
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 && (c.is_whitespace() || *c == ',' || *c == ';') => return true,
            _ => {}
        }
        false
    });
    Some((left.len(), from..from + end.map_or(after.len(), |(i, _)| i)))
}

impl Call {
    /// The call of the name; None when it isn't called.
    fn at(at: &Use) -> Option<Call> {
        let text = at.text;
        let blank = |i: usize| i + (text[i..].len() - text[i..].trim_start_matches([' ', '\t']).len());
        let mut end = at.range.end;
        if at.lang == Lang::Kotlin
            && let Some((_, right)) = infix(text, &at.range)
        {
            return Some(Call { args: vec![Argument::read(at, None, right)], trailing: false });
        }
        // `emptyList<Int>()`.
        if text[end..].starts_with('<') {
            let mut depth = 0;
            let close = text[end..].char_indices().take(400).find_map(|(i, c)| {
                match c {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    ';' | '{' => return Some(None),
                    _ => {}
                }
                (depth == 0).then_some(Some(i))
            });
            if let Some(Some(i)) = close
                && text[blank(end + i + 1)..].starts_with(['(', '{'])
            {
                end += i + 1;
            }
        }
        let open = blank(end);
        let mut args = Vec::new();
        let mut called = false;
        if text[open..].starts_with('(') {
            let close = closing(text, open)?;
            args.extend(arguments(text, open + 1..close).into_iter().map(|(name, range)| Argument::read(at, name, range)));
            (called, end) = (true, close + 1);
        }
        let trailing = at.lang == Lang::Kotlin && text[blank(end)..].starts_with('{');
        (called || trailing).then_some(Call { args, trailing })
    }

    /// How well the parameters take the call: how far the arguments'
    /// classes are from theirs, and whether one is left to its default or
    /// is a vararg. `loose`: a `{` after it may be a class's body.
    fn fit(&self, index: &ProjectIndex, lang: Lang, params: &[Parameter], loose: bool) -> Option<(u32, bool)> {
        let fit = |trailing: bool| {
            let mut given = vec![false; params.len()];
            let mut cost = 0;
            let mut last = params.len();
            if trailing {
                last = last.checked_sub(1)?;
                let lambda = Argument { name: None, ty: None, lambda: true, null: false, integer: false };
                cost += lambda.cost(index, lang, &params[last].ty)?;
                given[last] = true;
            }
            let mut next = 0;
            for arg in &self.args {
                let i = match &arg.name {
                    Some(name) => params.iter().position(|p| p.name == *name)?,
                    None => {
                        let i = next;
                        if i >= last {
                            return None;
                        }
                        if !params[i].vararg {
                            next += 1;
                        }
                        i
                    }
                };
                if given[i] && !params[i].vararg {
                    return None;
                }
                given[i] = true;
                // Java passes an array for all of them: `of(names)`.
                let array = Some(&params[i]).filter(|p| p.vararg && lang == Lang::Java && arg.ty.as_deref().is_some_and(|t| t.ends_with("[]")));
                cost += array.and_then(|p| arg.cost(index, lang, &format!("{}[]", p.ty))).or_else(|| arg.cost(index, lang, &params[i].ty))?;
            }
            let left = params.iter().zip(&given).filter(|(_, given)| !**given);
            let mut loosely = params.iter().any(|p| p.vararg);
            for (p, _) in left {
                if !p.default && !p.vararg {
                    return None;
                }
                loosely = true;
            }
            Some((cost, loosely))
        };
        fit(self.trailing).or_else(|| if self.trailing && loose { fit(false) } else { None })
    }
}

impl Argument {
    fn read(at: &Use, name: Option<String>, range: Range<usize>) -> Argument {
        let text = at.text[range.clone()].trim();
        let lambda = if at.lang == Lang::Kotlin { text.starts_with('{') || text.starts_with("fun(") || text.starts_with("fun (") } else { java_lambda(text) };
        let reference = text.contains("::") && !text.contains('(') && !text.contains("::class");
        let integer = !text.is_empty() && text.trim_start_matches('-').chars().all(|c| c.is_ascii_digit() || c == '_');
        let ty = match at.lang {
            _ if lambda || reference || text == "null" => None,
            Lang::Kotlin => kotlin_types::expression_type(at.index, at.text, range),
            _ => super::java_types::expression_type(at.index, at.text, range).or_else(|| java_type(at.text, text)),
        };
        Argument { name, ty, lambda: lambda || reference, null: text == "null", integer }
    }

    /// How far this is from what a parameter of the type takes; None when it
    /// can't be passed.
    fn cost(&self, index: &ProjectIndex, lang: Lang, param: &str) -> Option<u32> {
        let nullable = param.ends_with('?');
        let function = param.contains("->");
        let param = unmarked(param);
        let (class, _) = parts(param);
        let generic = is_type_parameter(class);
        if self.null {
            return (nullable || lang == Lang::Java && !JAVA_PRIMITIVES.contains(&class) || generic).then_some(0);
        }
        if self.lambda {
            // `T` takes one too; a class of another name may be an alias of
            // a function type, or an interface with one method.
            return match class {
                _ if function => Some(0),
                _ if generic => Some(GENERIC),
                "Any" | "Object" => Some(ANY),
                _ if PLAIN.contains(&class) || JAVA_PRIMITIVES.contains(&class) => None,
                _ => Some(UNSURE),
            };
        }
        let Some(ty) = self.ty.as_deref().filter(|t| !matches!(*t, "" | "?")) else { return Some(0) };
        if ty.contains("->") {
            return if function { Some(0) } else if generic { Some(GENERIC) } else if class == "Any" { Some(ANY) } else { None };
        }
        if lang == Lang::Java {
            return java_cost(index, &java_name(param), ty);
        }
        let maybe_null = ty.ends_with('?');
        if generic {
            return Some(GENERIC);
        }
        if class == "Any" {
            return Some(ANY);
        }
        // Refused only by what is known all the way up.
        let ty = ty.trim_end_matches('?');
        let above = extensions::above(index, ty);
        let known = above.iter().all(|t| extensions::direct_supers(index, t).is_some());
        if function {
            return if known { None } else { Some(UNSURE) };
        }
        let null = if maybe_null && !nullable { 20 } else { 0 };
        if let Some(i) = above.iter().position(|t| parts(t).0 == class) {
            return Some(i as u32 + null);
        }
        if self.integer && matches!(class, "Long" | "Short" | "Byte" | "UInt" | "ULong") {
            return Some(10);
        }
        // An alias, a type parameter with a longer name, a class of a
        // library that isn't here.
        let named = kotlin_types::BASIC.contains(&class) || extensions::direct_supers(index, class).is_some() && !index.symbols_named(class).any(|(_, _, s)| s.kind == SymbolKind::TypeAlias);
        match known {
            true if named => None,
            // Hardly a `File` for a String, but it may be such an alias.
            true => Some(UNLIKELY),
            false => Some(UNSURE),
        }
    }
}

/// Library classes that are neither function types nor interfaces with one
/// method.
const PLAIN: &[&str] = &[
    "String", "CharSequence", "Int", "Long", "Short", "Byte", "Float", "Double", "Boolean", "Char", "Iterable", "Collection", "List", "Set", "Map", "MutableList", "MutableSet", "MutableMap", "MutableCollection", "Sequence",
    "Array", "Pair", "Regex", "IntRange", "Integer", "Throwable",
];

const JAVA_PRIMITIVES: &[&str] = &["byte", "short", "char", "int", "long", "float", "double", "boolean"];

/// Without the annotations before it: `@UnsafeVariance E`.
pub(super) fn unmarked(mut ty: &str) -> &str {
    while let Some(rest) = ty.trim_start().strip_prefix('@') {
        let word = rest.find(|c: char| !is_word_char(c) && !matches!(c, '.' | ':')).unwrap_or(rest.len());
        let after = if rest[word..].starts_with('(') { closing(rest, word).map_or(rest.len(), |i| i + 1) } else { word };
        ty = &rest[after..];
    }
    ty.trim_start()
}

/// `T`, `K`, `T1`, `E`.
pub(super) fn is_type_parameter(class: &str) -> bool {
    let mut chars = class.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase()) && chars.all(|c| c.is_ascii_digit())
}

/// `x -> …`, `(a, b) -> …`, `() -> { … }`.
fn java_lambda(text: &str) -> bool {
    text.split_once("->").is_some_and(|(head, _)| {
        let head = head.trim();
        head.chars().all(is_word_char) || head.starts_with('(') && head.ends_with(')') && !head[1..].contains('(')
    })
}

/// The type of a Java argument where a glance shows it: a literal, `new
/// A()`, a cast, a variable declared with one type in the file.
fn java_type(file: &str, arg: &str) -> Option<String> {
    let digits = |s: &str| s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_'));
    if arg.starts_with('"') {
        // `"a" + b` too; not `"a".length()`.
        let rest = arg[1..].split_once('"').map_or("", |(_, r)| r.trim_start());
        return (rest.is_empty() || rest.starts_with('+')).then(|| "String".to_owned());
    }
    if arg.starts_with('\'') && arg.ends_with('\'') && arg.len() <= 8 {
        return Some("char".into());
    }
    if matches!(arg, "true" | "false") {
        return Some("boolean".into());
    }
    if digits(arg.trim_start_matches('-')) {
        let hex = arg.contains("0x");
        return Some(match arg.chars().last() {
            Some('L' | 'l') => "long",
            Some('f' | 'F') if !hex => "float",
            Some('d' | 'D') if !hex => "double",
            _ if arg.contains('.') => "double",
            _ => "int",
        }
        .to_owned());
    }
    if let Some(rest) = arg.strip_prefix("new ") {
        let end = rest.find(|c: char| !(is_word_char(c) || c == '.')).unwrap_or(rest.len());
        return rest[end..].starts_with(['(', '<']).then(|| rest[..end].rsplit('.').next().unwrap_or_default().to_owned()).filter(|_| arg.ends_with([')', '}']) && !arg.contains(")."));
    }
    if !arg.is_empty() && arg.chars().all(is_word_char) {
        let mut types: Vec<String> = Vec::new();
        for (i, _) in file.match_indices(arg) {
            if file[..i].ends_with(is_word_char) || !file[i + arg.len()..].trim_start().starts_with([';', '=', ',', ')', ':']) || file[i + arg.len()..].trim_start().starts_with("==") {
                continue;
            }
            let line = &file[file[..i].rfind(['\n', '(', ';', '{']).map_or(0, |n| n + 1)..i];
            if !line.ends_with([' ', '\t']) {
                continue;
            }
            // `Map<K, V> name`: what comes after the last comma outside `<>`.
            let ty = line.trim().trim_start_matches("final ").trim();
            let from = ty.char_indices().rev().scan(0, |depth, (i, c)| {
                match c {
                    '>' => *depth += 1,
                    '<' => *depth -= 1,
                    _ => {}
                }
                Some((i, c, *depth))
            });
            let from = from.into_iter().find(|(_, c, depth)| *depth == 0 && (*c == ',' || c.is_whitespace())).map_or(0, |(i, c, _)| i + c.len_utf8());
            let ty = ty[from..].trim();
            let start = ty.trim_end_matches("[]");
            let name = start.split('<').next().unwrap_or_default();
            if name.is_empty() || !name.chars().all(|c| is_word_char(c) || c == '.') || matches!(name, "return" | "var" | "new" | "throw" | "case" | "else" | "instanceof" | "assert" | "yield") {
                continue;
            }
            types.push(ty.to_owned());
        }
        types.sort();
        types.dedup();
        if let [only] = &types[..] {
            return Some(only.clone());
        }
    }
    None
}

/// A Kotlin parameter's type as Java passes it: `Any` is `Object`.
fn java_name(ty: &str) -> String {
    let (class, args) = parts(ty);
    let simple = match class {
        "Any" => "Object",
        "Int" => "int",
        "Long" => "long",
        "Short" => "short",
        "Byte" => "byte",
        "Char" => "char",
        "Float" => "float",
        "Double" => "double",
        "Boolean" => "boolean",
        "MutableList" => "List",
        "MutableSet" => "Set",
        "MutableMap" => "Map",
        "MutableCollection" => "Collection",
        "MutableIterable" => "Iterable",
        "Array" if args.len() == 1 => return format!("{}[]", args[0]),
        _ => match class.strip_suffix("Array") {
            Some(of @ ("Int" | "Long" | "Short" | "Byte" | "Char" | "Float" | "Double" | "Boolean")) => return format!("{}[]", of.to_lowercase()),
            _ => return ty.trim_end_matches('?').to_owned(),
        },
    };
    simple.to_owned()
}

/// A Java argument's type against a parameter's: the same, widened, boxed
/// or a class above it.
pub(super) fn java_cost(index: &ProjectIndex, param: &str, ty: &str) -> Option<u32> {
    let (param, ty) = (param.trim(), ty.trim());
    if param.ends_with("[]") || ty.ends_with("[]") {
        let array = |t: &str| t.strip_suffix("[]").map(|e| parts(e).0.to_owned());
        return match (array(param), array(ty)) {
            (Some(a), Some(b)) if a == b => Some(0),
            (Some(a), Some(b)) if JAVA_PRIMITIVES.contains(&a.as_str()) || JAVA_PRIMITIVES.contains(&b.as_str()) => None,
            (Some(_), Some(_)) => Some(UNSURE),
            _ if matches!(parts(param).0, "Object") => Some(ANY),
            _ if is_type_parameter(parts(param).0) => Some(GENERIC),
            _ => None,
        };
    }
    let (want, has) = (parts(param).0, parts(ty).0);
    // `Entry` and `Dialog.Entry`: as each is written.
    let same = |a: &str, b: &str| a == b || a.contains('.') != b.contains('.') && a.rsplit('.').next() == b.rsplit('.').next();
    if same(want, has) {
        return Some(0);
    }
    const WIDER: &[&str] = &["byte", "short", "int", "long", "float", "double"];
    const BOXES: &[(&str, &str)] = &[("byte", "Byte"), ("short", "Short"), ("char", "Character"), ("int", "Integer"), ("long", "Long"), ("float", "Float"), ("double", "Double"), ("boolean", "Boolean")];
    let rank = |t: &str| WIDER.iter().position(|w| *w == t);
    if JAVA_PRIMITIVES.contains(&has) {
        if JAVA_PRIMITIVES.contains(&want) {
            let from = if has == "char" { Some(1) } else { rank(has) };
            return from.zip(rank(want)).filter(|(from, to)| from < to).map(|(from, to)| (to - from) as u32);
        }
        let boxed = BOXES.iter().find(|(p, _)| *p == has).map_or("", |(_, b)| b);
        return match want {
            _ if want == boxed => Some(40),
            "Number" | "Comparable" | "Serializable" => (want != "Number" || !matches!(has, "char" | "boolean")).then_some(60),
            "Object" => Some(ANY),
            _ if is_type_parameter(want) => Some(GENERIC),
            _ => None,
        };
    }
    if JAVA_PRIMITIVES.contains(&want) {
        return BOXES.iter().any(|(p, b)| *p == want && *b == has).then_some(40).or_else(|| extensions::direct_supers(index, ty).is_none().then_some(UNSURE));
    }
    if want == "Object" {
        return Some(ANY);
    }
    if is_type_parameter(want) {
        return Some(GENERIC);
    }
    match extensions::above(index, ty).iter().position(|t| same(parts(t).0, want)) {
        Some(i) => Some(i as u32),
        // Neither class is known to be another: a type parameter with a
        // longer name, `KeyT`.
        None if extensions::direct_supers(index, ty).is_none() => Some(UNSURE),
        None => extensions::direct_supers(index, want).is_none().then_some(UNLIKELY),
    }
}

/// Where the parameters of a Kotlin class's own constructor start.
fn primary(text: &str, symbol: &Symbol) -> Option<usize> {
    static BEFORE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\s*(?:(?:@[\w.]+(?:\([^()]*\))?|private|internal|protected|public)\s*)*(?:constructor\s*)?\(").unwrap());
    let at = crate::domain::rename::offset_of(text, symbol.line, symbol.col)?;
    let mut open = super::nav::after_name(text, super::nav::name_end(text, at));
    if text[open..].starts_with('<') {
        open += signature::type_params(&text[open..]).1;
    }
    Some(open + BEFORE.find(&text[open..])?.end() - 1)
}

/// The parameters of the function, constructor or class `symbol` declared in
/// `text`; None when they can't be told.
pub(super) fn parameters(lang: Lang, text: &str, symbol: &Symbol) -> Option<Vec<Parameter>> {
    let at = crate::domain::rename::offset_of(text, symbol.line, symbol.col)?;
    let mut open = super::nav::after_name(text, super::nav::name_end(text, at));
    if symbol.kind.is_type() {
        if lang != Lang::Kotlin || symbol.kind != SymbolKind::Class {
            return None;
        }
        match primary(text, symbol) {
            Some(at) => open = at,
            None => return Some(Vec::new()),
        }
    } else if !symbol.kind.is_callable() {
        return None;
    }
    open += text[open..].len() - text[open..].trim_start().len();
    if !text[open..].starts_with('(') {
        return None;
    }
    let close = closing(text, open)?;
    let list = split_code(text, open + 1..close).into_iter().filter(|p| !text[p.clone()].trim().is_empty());
    if lang == Lang::Java {
        return list.map(|p| java_parameter(&text[p])).collect();
    }
    list.map(|p| {
        let colon = find_top(text, &p, ":")?;
        let mut words = text[p.start..colon].split_whitespace().rev();
        let name = words.next()?.to_owned();
        let vararg = words.any(|w| w == "vararg");
        let rest = text[colon + 1..p.end].trim_start();
        let (ty, end) = signature::type_text(rest)?;
        Some(Parameter { name, ty, default: rest[end..].trim_start().starts_with('='), vararg })
    })
    .collect()
}

/// `final @Nullable Map<K, V> map`, `Object... args`.
fn java_parameter(text: &str) -> Option<Parameter> {
    let (ty, name) = text.trim().rsplit_once(|c: char| c.is_whitespace())?;
    let mut ty = ty.trim();
    loop {
        if let Some(rest) = ty.strip_prefix("final ") {
            ty = rest.trim_start();
        } else if ty.starts_with('@') {
            let word = ty.find(|c: char| !(is_word_char(c) || matches!(c, '@' | '.'))).unwrap_or(ty.len());
            let after = if ty[word..].starts_with('(') { closing(ty, word)? + 1 } else { word };
            ty = ty[after..].trim_start();
        } else {
            break;
        }
    }
    let vararg = ty.ends_with("...");
    let ty = ty.trim_end_matches("...").trim();
    // `Object @NotNull ... args`.
    let ty = super::java_types::clean(ty).unwrap_or_else(|| ty.to_owned());
    Some(Parameter { name: name.to_owned(), ty, default: false, vararg })
}

/// Where the file finds a top-level name.
pub(super) struct Scope {
    header: imports::Header,
    implicit: Vec<String>,
}

impl Scope {
    /// Not visible by its name alone, or a member.
    pub(super) const UNKNOWN: u8 = 4;

    pub(super) fn of(text: &str) -> Scope {
        Scope { header: super::file_facts::of(Lang::Kotlin, text).header().clone(), implicit: imports::implicit_packages(imports::ImportStyle::Kotlin) }
    }

    /// The order the compiler looks in: imported by name, of the file's
    /// package, imported with `.*`, imported by default.
    pub(super) fn level(&self, word: &str, symbol: &Symbol, source: &str) -> u8 {
        let package = sources::package(source).unwrap_or_default();
        let qualified = |container: &str| if package.is_empty() { container.to_owned() } else { format!("{package}.{container}") };
        let holder = match &symbol.container {
            Some(c) => qualified(c),
            None => package.to_owned(),
        };
        // An object's member is imported through it; a companion's too.
        let holders = [holder.clone(), format!("{holder}.Companion")];
        if self.header.imports.iter().any(|(name, q)| name == word && q.rsplit_once('.').is_some_and(|(from, _)| holders.iter().any(|h| h == from))) {
            return 0;
        }
        if symbol.container.is_none() && package == self.header.package {
            return 1;
        }
        if self.header.wildcards.iter().any(|w| holders.contains(w)) {
            return 2;
        }
        if symbol.container.is_none() && self.implicit.iter().any(|p| p == package) {
            return 3;
        }
        Self::UNKNOWN
    }
}

#[cfg(test)]
mod tests {
    use crate::index::lang::Lang;
    use crate::index::nav::{definitions, tests::project};

    /// What the name at `|` in `code` goes to, each as its declaration's
    /// line without the `fun `.
    fn goes_to(files: &[(&str, &str)], path: &str, code: &str) -> Vec<String> {
        let at = code.find('|').unwrap();
        let text = code.replacen('|', "", 1);
        let mut files = files.to_vec();
        files.push((path, &text));
        let (dir, index) = project(&files);
        let lang = if path.ends_with(".java") { Lang::Java } else { Lang::Kotlin };
        let mut out: Vec<String> = definitions(&index, path, lang, &text, at)
            .iter()
            .map(|t| index.read_text(&t.path).unwrap().lines().nth(t.line as usize).unwrap().trim().trim_start_matches("fun ").to_owned())
            .collect();
        out.sort();
        std::fs::remove_dir_all(&dir).ok();
        out
    }

    const LISTS: &str = "package lib\n\n\
        fun <T> Array<out T>.split(by: (T) -> Boolean): Pair<List<T>, List<T>> = TODO()\n\
        fun ByteArray.split(by: (Byte) -> Boolean): Pair<List<Byte>, List<Byte>> = TODO()\n\
        fun <T> Iterable<T>.split(by: (T) -> Boolean): Pair<List<T>, List<T>> = TODO()\n\
        fun <T> Iterable<T>.split(by: (T) -> Boolean, limit: Int): List<T> = TODO()\n\
        fun CharSequence.split(by: String): List<String> = TODO()\n\
        fun <T> Collection<T>.none(): Boolean = TODO()\n\
        fun <T> Iterable<T>.none(): Boolean = TODO()\n";

    fn kotlin(body: &str) -> Vec<String> {
        goes_to(&[("lib/Lists.kt", LISTS)], "app/Use.kt", &format!("package app\n\nimport lib.*\n\nfun use(topics: List<String>, name: String, bytes: ByteArray) {{\n    {body}\n}}\n"))
    }

    #[test]
    fn the_receivers_extension() {
        let list = ["<T> Iterable<T>.split(by: (T) -> Boolean): Pair<List<T>, List<T>> = TODO()"];
        assert_eq!(kotlin("topics.|split { it.isEmpty() }"), list);
        assert_eq!(kotlin("topics.|split({ it.isEmpty() })"), list);
        assert_eq!(kotlin("bytes.|split { it > 0 }"), ["ByteArray.split(by: (Byte) -> Boolean): Pair<List<Byte>, List<Byte>> = TODO()"]);
        assert_eq!(kotlin("name.|split(\",\")"), ["CharSequence.split(by: String): List<String> = TODO()"]);
        assert_eq!(kotlin("topics.|split({ true }, limit = 3)"), ["<T> Iterable<T>.split(by: (T) -> Boolean, limit: Int): List<T> = TODO()"]);
        assert_eq!(kotlin("topics.|none()"), ["<T> Collection<T>.none(): Boolean = TODO()"], "the nearest receiver's");
        assert_eq!(kotlin("other.|none()").len(), 2, "not known: both");
    }

    const LOADERS: &str = "package app\n\n\
        class Item\n\
        interface State<T>\n\
        fun <T> State(value: T): State<T> = TODO()\n\
        fun load(id: Int) {}\n\
        fun load(id: Long, force: Boolean = false) {}\n\
        fun load(name: String) {}\n\
        fun load(item: Item, done: () -> Unit) {}\n\
        fun load(vararg names: String) {}\n\
        fun load(any: Any?) {}\n\
        val load = 1\n\
        class Point(val x: Int, val y: Int) {\n    constructor(both: Int) : this(both, both)\n}\n";

    fn load(body: &str) -> Vec<String> {
        goes_to(&[("app/Load.kt", LOADERS)], "app/Use.kt", &format!("package app\n\nfun use(item: Item, name: String?) {{\n    {body}\n}}\n"))
    }

    #[test]
    fn the_overload_the_arguments_fit() {
        assert_eq!(load("|load(1)"), ["load(id: Int) {}"]);
        assert_eq!(load("|load(1L)"), ["load(id: Long, force: Boolean = false) {}"]);
        assert_eq!(load("|load(1, force = true)"), ["load(id: Long, force: Boolean = false) {}"]);
        assert_eq!(load("|load(\"a\")"), ["load(name: String) {}"]);
        assert_eq!(load("|load(\"a\", \"b\")"), ["load(vararg names: String) {}"]);
        assert_eq!(load("|load(item) { }"), ["load(item: Item, done: () -> Unit) {}"]);
        assert_eq!(load("|load(\n        // the first\n        item = item,\n        done = { },\n    )"), ["load(item: Item, done: () -> Unit) {}"]);
        assert_eq!(load("|load(null)"), ["load(any: Any?) {}"]);
        assert_eq!(load("|load(item)"), ["load(any: Any?) {}"]);
        assert_eq!(load("print(|load)"), ["val load = 1"]);
        assert_eq!(load("|State(1)"), ["<T> State(value: T): State<T> = TODO()"], "not the interface");
        assert_eq!(load("|Point(1)"), ["class Point(val x: Int, val y: Int) {"], "its own constructors aren't indexed");
        assert_eq!(load("|Point(1, 2)"), ["class Point(val x: Int, val y: Int) {"]);
    }

    #[test]
    fn a_class_that_isnt_here_is_the_last_choice() {
        let files = "package app\n\nfun File.child(relative: File): File = this\nfun File.child(relative: String): File = this\n";
        let child = |body: &str| goes_to(&[("app/Files.kt", files)], "app/Use.kt", &format!("package app\n\nfun use(dir: File, other: File) {{\n    {body}\n}}\n"));
        assert_eq!(child("dir.|child(\"a\")"), ["File.child(relative: String): File = this"]);
        assert_eq!(child("dir.|child(other)"), ["File.child(relative: File): File = this"]);
    }

    #[test]
    fn an_import_says_which() {
        let files = [("a/A.kt", "package a\n\nfun open(id: Int) = 1\nfun close() {}\n"), ("b/B.kt", "package b\n\nfun open(id: Int) = 2\nprivate fun close() {}\n")];
        let open = |head: &str| goes_to(&files, "c/C.kt", &format!("package c\n\n{head}\n\nfun use() {{\n    |open(1)\n}}\n"));
        assert_eq!(open("import b.open\nimport a.*"), ["open(id: Int) = 2"]);
        assert_eq!(open("import a.*"), ["open(id: Int) = 1"]);
        assert_eq!(open("import gone.open"), Vec::<String>::new(), "a library's that isn't here");
        assert_eq!(goes_to(&files, "c/C.kt", "package c\n\nimport a.*\nimport b.*\n\nfun use() {\n    |close()\n}\n"), ["close() {}"], "not a private one");
    }

    #[test]
    fn a_multiplatform_library_goes_to_the_jvms() {
        let files = [
            ("lib/commonMain/Run.kt", "package lib\n\npublic expect fun <T> run(context: Int = 0, block: () -> T): T\npublic expect fun max(a: Int, b: Int): Int\npublic expect fun max(a: Float, b: Float): Float\n"),
            ("lib/jvmMain/RunJvm.kt", "package lib\n\npublic actual fun <T> run(context: Int, block: () -> T): T = block()\npublic actual fun max(a: Int, b: Int): Int = a\npublic actual fun max(a: Float, b: Float): Float = a\n"),
        ];
        let go = |body: &str| goes_to(&files, "app/Use.kt", &format!("package app\n\nimport lib.*\n\nfun use() {{\n    {body}\n}}\n"));
        assert_eq!(go("|run { }"), ["public actual fun <T> run(context: Int, block: () -> T): T = block()"]);
        assert_eq!(go("|max(1f, 2f)"), ["public actual fun max(a: Float, b: Float): Float = a"]);
    }

    #[test]
    fn a_member_goes_before_an_extension() {
        let box_ = "package app\n\nclass Box {\n    fun put(id: Int) {}\n    fun put(id: String) {}\n    infix fun with(other: Box) {}\n}\nfun Box.put(id: Int) {}\nfun Box.put(id: Int, at: Int) {}\ninfix fun Box.with(other: String) {}\n";
        let put = |body: &str| goes_to(&[("app/Box.kt", box_)], "app/Use.kt", &format!("package app\n\nfun use(box: Box) {{\n    {body}\n}}\n"));
        assert_eq!(put("box.|put(1)"), ["put(id: Int) {}"]);
        assert_eq!(put("box.|put(\"a\")"), ["put(id: String) {}"]);
        assert_eq!(put("box.|put(1, 2)"), ["Box.put(id: Int, at: Int) {}"]);
        assert_eq!(put("box |with \"a\""), ["infix fun Box.with(other: String) {}"]);
    }

    #[test]
    fn a_java_call_goes_to_its_overload() {
        let shop = "package app;\n\npublic class Shop {\n    void buy(int id) {}\n    void buy(long id) {}\n    void buy(Object any) {}\n    void buy(String name, int... counts) {}\n    void buy(@NonNull final String name) {}\n    void buy(Runnable done, int id) {}\n}\n";
        let buy = |body: &str| goes_to(&[("app/Shop.java", shop)], "app/Use.java", &format!("package app;\n\nclass Use {{\n    void use(Shop shop, String name, java.util.Map<String, Long> all) {{\n        long big = 2;\n        {body}\n    }}\n}}\n"));
        assert_eq!(buy("shop.|buy(1);"), ["void buy(int id) {}"]);
        assert_eq!(buy("shop.|buy(big);"), ["void buy(long id) {}"]);
        assert_eq!(buy("shop.|buy('a');"), ["void buy(int id) {}"]);
        assert_eq!(buy("shop.|buy(name);"), ["void buy(@NonNull final String name) {}"]);
        assert_eq!(buy("shop.|buy(\"a\", 1, 2);"), ["void buy(String name, int... counts) {}"]);
        assert_eq!(buy("shop.|buy(() -> { }, 1);"), ["void buy(Runnable done, int id) {}"]);
        assert_eq!(buy("shop.|buy(all);"), ["void buy(Object any) {}"]);
        assert_eq!(buy("shop.|buy(new Shop());"), ["void buy(Object any) {}"]);
    }

    #[test]
    fn the_overloads_declared_with_one() {
        let java = "package app;\n\nclass Shop {\n    void buy(int id) {}\n    Runnable later = new Runnable() {\n        void buy(char c) {}\n    };\n    void buy(String name) {}\n    void sell() {}\n    static class Inner {\n        void buy(long id) {}\n    }\n}\n";
        let kotlin = "package app\n\nfun String.cut(n: Int) {}\nfun List<Int>.cut(n: Int) {}\nfun cut() {}\nfun String.cut() {}\n";
        let (dir, index) = super::super::nav::tests::project(&[("app/Shop.java", java), ("app/Cut.kt", kotlin)]);
        let lines = |name: &str, line: u32| {
            let (path, entry, s) = index.symbols_named(name).find(|(_, _, s)| s.line == line).unwrap();
            let target = super::super::nav::symbol_target(path, entry.lang, s);
            super::declared_with(&index, &target).iter().map(|t| t.line).collect::<Vec<_>>()
        };
        assert_eq!(lines("buy", 7), [3, 7]);
        assert_eq!(lines("buy", 10), [10]);
        assert_eq!(lines("cut", 2), [2, 5]);
        assert_eq!(lines("cut", 4), [4]);
        assert_eq!(lines("Shop", 2), [2], "a class");
        std::fs::remove_dir_all(dir).ok();
    }
}
