//! The colors of the names in Kotlin code that take knowing what they refer
//! to, as IntelliJ's Kotlin plugin gives them once it has analyzed a file
//! (`KotlinSemanticHighlightingVisitor`: calls, variables and types; the
//! Compose plugin's `ComposableNameHighlighter`…; `KotlinDslSemanticAnalyzer`).
//! What the file itself tells is colored as it is typed
//! ([`super::kotlin_syntax`]).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

use regex::Regex;

use super::kotlin_syntax::{Reference, Used, is_composable_type, references};
use super::lang::Lang;
use super::nav::{self, Target};
use super::store::ProjectIndex;
use super::symbols::{EXTENDS, Symbol, SymbolKind};
use super::{kotlin_signature, overloads, sources};

/// The theme's name of a color.
pub type Style = &'static str;
/// A colored name.
pub type Colored = (Range<usize>, Style);

const ANNOTATION: Style = "attribute";
use super::kotlin_syntax::COMPOSABLE;
/// `CUSTOM_KEYWORD1` … `4`.
const DSL: [Style; 4] = ["function.dsl1", "function.dsl2", "function.dsl3", "function.dsl4"];
const EXTENSION: Style = "function.extension";
const MUTABLE: Style = "variable.mutable";
/// The text's own color.
const PLAIN: Style = "function.member";
const PROPERTY: Style = "property";
/// Of an object, a file or an extension.
const STATIC: Style = "constant";
/// The background of a value used as what it was checked to be.
const SMART_CAST: Style = "variable.smartcast";
const TOP_LEVEL: Style = "function.top";

/// How far above a type a DSL's mark is looked for; only right above a
/// function's own class.
const DEPTH: usize = 6;

/// The color of one name, and whether it is written each time as a
/// variable that can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Look {
    style: Style,
    mutable: bool,
}

const fn look(style: Style) -> Look {
    Look { style, mutable: false }
}

/// What declarations look like, as far as they were asked for.
#[derive(Default)]
pub struct Looks {
    texts: HashMap<String, Option<Arc<str>>>,
    /// What all declarations of a name look like, for a use of that kind.
    named: HashMap<(String, Used, bool), Option<Look>>,
    declared: HashMap<(String, u32, u32), Declared>,
    /// The DSL a class is part of, by how far above it was looked.
    dsl: HashMap<(String, u32, usize), Option<Style>>,
}

/// What a declaration's text says about uses of it.
#[derive(Clone, Copy)]
enum Declared {
    Function {
        composable: bool,
        suspend: bool,
        /// Its own, a parameter's or its receiver's.
        dsl: Option<Style>,
        /// Its class's, for calls that don't name what they are on.
        of_class: Option<Style>,
    },
    Variable {
        composable: bool,
        /// Its value is a composable function.
        invoked: bool,
        mutable: bool,
    },
    /// A class; whether it is an annotation's.
    Class { annotation: bool },
}

/// The colored names of the Kotlin file at `path`, by where they start: for
/// each range its styles, one over the other. Names whose declaration can't
/// be told aren't in it. Then the values that are smart cast. `index` gives the project's for one name at a time,
/// None to give up.
pub fn colors<'i, G: std::ops::Deref<Target = ProjectIndex>>(index: impl Fn() -> Option<G> + 'i, path: &str, text: &str, script: bool, looks: &mut Looks) -> Option<Vec<Colored>> {
    let _keeping = super::file_facts::keep(text);
    let mut out = Vec::new();
    for reference in references(text, script) {
        let index = index()?;
        if let Some(look) = looks.of(&index, path, text, &reference) {
            out.push((reference.range.clone(), look.style));
            if look.mutable {
                out.push((reference.range, MUTABLE));
            }
        }
    }
    let painted = super::kotlin_smart_casts::smart_casts(&index, text)?;
    out.extend(painted.into_iter().map(|range| (range, SMART_CAST)));
    Some(out)
}

impl Looks {
    fn of(&mut self, index: &ProjectIndex, path: &str, text: &str, reference: &Reference) -> Option<Look> {
        if reference.used == Used::Import && text[reference.range.end..].trim_start().starts_with('.') {
            return None;
        }
        let word = text[reference.range.clone()].trim_matches('`');
        let key = (word.to_owned(), reference.used, reference.called);
        let all = match self.named.get(&key) {
            Some(all) => *all,
            None => {
                let all = self.of_all(index, word, reference);
                self.named.insert(key, all);
                all
            }
        };
        all.or_else(|| {
            let targets = nav::definitions_until(index, path, Lang::Kotlin, text, reference.range.start, &mut |targets| {
                let mut looks = targets.iter().map(|target| self.of_target(index, target, reference));
                let first = looks.next().flatten();
                first.is_some() && looks.all(|look| look == first)
            });
            // With nothing known of the value it is on: what most are.
            let mut found: Vec<(Look, usize)> = Vec::new();
            for look in targets.iter().filter_map(|target| self.of_target(index, target, reference)) {
                match found.iter_mut().find(|(other, _)| *other == look) {
                    Some((_, count)) => *count += 1,
                    None => found.push((look, 1)),
                }
            }
            found.into_iter().rev().max_by_key(|(_, count)| *count).map(|(look, _)| look)
        })
    }

    /// What every declaration of that name looks like, when they agree.
    fn of_all(&mut self, index: &ProjectIndex, word: &str, reference: &Reference) -> Option<Look> {
        let mut found = None;
        for (path, entry, symbol) in index.symbols_named(word).filter(|(_, e, _)| matches!(e.lang, Lang::Kotlin | Lang::Java)) {
            let look = self.of_symbol(index, path, entry.lang, symbol, reference);
            if look.is_none() || found.is_some_and(|found| Some(found) != look) {
                return None;
            }
            found = look;
        }
        found
    }

    fn of_target(&mut self, index: &ProjectIndex, target: &Target, reference: &Reference) -> Option<Look> {
        let entry = index.file(&target.path)?;
        let symbol = entry.symbols.iter().find(|s| s.line == target.line && s.col == target.col)?;
        self.of_symbol(index, &target.path, entry.lang, symbol, reference)
    }

    fn of_symbol(&mut self, index: &ProjectIndex, path: &str, lang: Lang, symbol: &Symbol, reference: &Reference) -> Option<Look> {
        use SymbolKind as S;
        let java = lang == Lang::Java;
        let extension = symbol.supers.iter().any(|s| s.starts_with(EXTENDS));
        let member = symbol.container.is_some();
        match self.declared(index, path, lang, symbol)? {
            Declared::Function { composable, suspend, dsl, of_class } => {
                if java && !reference.called && !matches!(reference.used, Used::Reference | Used::Import) {
                    // `view.text` of `getText()`.
                    let setter = symbol.name.strip_prefix("get").or(symbol.name.strip_prefix("is")).map(|name| format!("set{name}"));
                    let entry = index.file(path)?;
                    let mutable = setter.is_some_and(|setter| entry.symbols.iter().any(|s| s.name == setter && s.container == symbol.container));
                    return Some(Look { style: STATIC, mutable });
                }
                if !reference.called && reference.used != Used::Infix || symbol.kind == S::Constructor {
                    return Some(look(PLAIN));
                }
                let of_class = of_class.filter(|_| reference.used == Used::Name);
                Some(look(match dsl.or(of_class) {
                    Some(dsl) => dsl,
                    None if composable => COMPOSABLE,
                    None if suspend => PLAIN,
                    None if extension => EXTENSION,
                    None if !member && !java => TOP_LEVEL,
                    None => PLAIN,
                }))
            }
            Declared::Variable { composable: true, .. } => Some(look(COMPOSABLE)),
            Declared::Variable { invoked: true, .. } if reference.called => Some(look(COMPOSABLE)),
            // Another function that isn't known has its name.
            Declared::Variable { .. } if reference.called && extension => None,
            Declared::Variable { mutable, .. } => {
                let of_object = if java { self.has(index, path, symbol, "static") || overloads::in_interface(index, path, symbol) } else { !member || extension };
                Some(Look { style: if of_object || symbol.kind == S::EnumMember { STATIC } else { PROPERTY }, mutable })
            }
            Declared::Class { annotation } => Some(look(if annotation && !reference.called { ANNOTATION } else { PLAIN })),
        }
    }

    fn text(&mut self, index: &ProjectIndex, path: &str) -> Option<Arc<str>> {
        if let Some(text) = self.texts.get(path) {
            return text.clone();
        }
        let text: Option<Arc<str>> = index.read_text(path).map(Into::into);
        self.texts.insert(path.to_owned(), text.clone());
        text
    }

    fn has(&mut self, index: &ProjectIndex, path: &str, symbol: &Symbol, modifier: &str) -> bool {
        self.text(index, path).is_some_and(|text| overloads::modified(&text, symbol, modifier))
    }

    fn declared(&mut self, index: &ProjectIndex, path: &str, lang: Lang, symbol: &Symbol) -> Option<Declared> {
        let key = (path.to_owned(), symbol.line, symbol.col);
        if let Some(declared) = self.declared.get(&key) {
            return Some(*declared);
        }
        let declared = self.read(index, path, lang, symbol)?;
        self.declared.insert(key, declared);
        Some(declared)
    }

    fn read(&mut self, index: &ProjectIndex, path: &str, lang: Lang, symbol: &Symbol) -> Option<Declared> {
        use SymbolKind as S;
        let text = self.text(index, path)?;
        let at = crate::domain::rename::offset_of(&text, symbol.line, symbol.col)?;
        let header = header(&text, at);
        if symbol.kind.is_type() {
            static ANNOTATION_CLASS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\bannotation\s+(?:\w+\s+)*class|@interface)\s*$").unwrap());
            return Some(Declared::Class { annotation: ANNOTATION_CLASS.is_match(header) });
        }
        if lang == Lang::Java {
            return Some(match symbol.kind {
                S::EnumMember => Declared::Variable { composable: false, invoked: false, mutable: false },
                kind if kind.is_callable() => Declared::Function { composable: annotations(header).any(|a| a == "Composable"), suspend: false, dsl: None, of_class: None },
                _ => Declared::Variable { composable: false, invoked: false, mutable: !overloads::modified(&text, symbol, "final") },
            });
        }
        Some(match symbol.kind {
            kind if kind.is_callable() => {
                let composable = annotations(header).any(|a| a == "Composable");
                static SUSPEND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bsuspend\s+(?:\w+\s+)*fun\b").unwrap());
                let mut dsl = None;
                if symbol.kind != S::Constructor {
                    let parameters = overloads::parameters(lang, &text, symbol).unwrap_or_default();
                    let receivers = parameters.iter().filter_map(|p| kotlin_signature::function_type(&p.ty)?.receiver);
                    let on = symbol.detail.as_deref().and_then(|d| d.split(' ').find_map(|w| w.strip_prefix("on:"))).map(str::to_owned);
                    dsl = receivers.chain(on).find_map(|ty| self.dsl_of(index, &ty, 0));
                    dsl = dsl.or_else(|| annotations(header).find_map(|a| self.marker(index, a)));
                }
                let of_class = symbol.container.as_deref().and_then(|c| self.dsl_of(index, c.rsplit('.').next().unwrap_or(c), DEPTH - 1));
                Declared::Function { composable, suspend: SUSPEND.is_match(header), dsl, of_class }
            }
            S::EnumMember => Declared::Variable { composable: false, invoked: false, mutable: false },
            _ => {
                static VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bvar\s+(?:<[^>\n]*>\s*)?(?:[\w.<>?, *]+\.)?`?$").unwrap());
                static NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*(?:@[\w.()]+\s+|[a-z]+\s+)*(?:val|var|fun|class|object|interface)\s").unwrap());
                static GETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@Composable\s+(?:@[\w.]+(?:\([^)\n]*\))?\s+|inline\s+)*get\b").unwrap());
                // Its getter may be on the lines below.
                let lines = (symbol.end_line - symbol.line) as usize + 4;
                let end = text[at..].match_indices('\n').nth(lines - 1).map_or(text.len(), |(i, _)| at + i);
                let body = &text[at..end];
                let next = NEXT.find(body).map_or(body.len(), |next| next.start());
                let composable = header.contains("@get:Composable") || GETTER.is_match(&body[..next]);
                Declared::Variable { composable, invoked: is_composable_type(&text[at + symbol.name.len()..]), mutable: VAR.is_match(header) }
            }
        })
    }

    /// The color of the DSL that a type, its class or what that extends is
    /// marked as part of.
    fn dsl_of(&mut self, index: &ProjectIndex, ty: &str, depth: usize) -> Option<Style> {
        let name = ty.trim_end_matches('?').split('<').next()?.rsplit('.').next()?.trim();
        if depth > DEPTH || name.len() < 2 {
            return None;
        }
        let classes: Vec<(String, Symbol)> = index.symbols_named(name).filter(|(_, e, s)| e.lang == Lang::Kotlin && s.kind.is_type()).map(|(path, _, s)| (path.to_owned(), s.clone())).collect();
        for (path, class) in classes {
            let key = (path, class.line, (DEPTH - depth).min(2));
            if let Some(known) = self.dsl.get(&key) {
                if known.is_some() {
                    return *known;
                }
                continue;
            }
            self.dsl.insert(key.clone(), None);
            let found = self.text(index, &key.0).and_then(|text| {
                let at = crate::domain::rename::offset_of(&text, class.line, class.col)?;
                annotations(header(&text, at)).find_map(|a| self.marker(index, a))
            });
            let found = found.or_else(|| class.supers.iter().find_map(|s| self.dsl_of(index, s, depth + 1)));
            self.dsl.insert(key, found);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// The color of the DSL that `annotation` marks, if it does.
    fn marker(&mut self, index: &ProjectIndex, annotation: &str) -> Option<Style> {
        let classes: Vec<(String, Symbol)> = index.symbols_named(annotation).filter(|(_, e, s)| e.lang == Lang::Kotlin && s.kind.is_type()).map(|(path, _, s)| (path.to_owned(), s.clone())).collect();
        classes.into_iter().find_map(|(path, class)| {
            let text = self.text(index, &path)?;
            let at = crate::domain::rename::offset_of(&text, class.line, class.col)?;
            if !annotations(header(&text, at)).any(|a| a == "DslMarker") {
                return None;
            }
            let container = class.container.as_deref().map(|c| format!("{c}.")).unwrap_or_default();
            let name = format!("{container}{}", class.name);
            Some(dsl_style(&match sources::package(&text) {
                Some(package) if !package.is_empty() => format!("{package}.{name}"),
                _ => name,
            }))
        })
    }
}

/// `KotlinDslSemanticAnalyzer.styleId`: by the marker's name.
fn dsl_style(marker: &str) -> Style {
    let hash = marker.encode_utf16().fold(0i32, |hash, c| hash.wrapping_mul(31).wrapping_add(c.into()));
    DSL[(hash % 4).unsigned_abs() as usize]
}

/// A declaration up to its name at `at`: its line and the annotations and
/// modifiers on those above.
fn header(text: &str, at: usize) -> &str {
    let mut start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut open = 0i32;
    while start > 0 {
        let above = text[..start - 1].rfind('\n').map_or(0, |i| i + 1);
        let line = text[above..start - 1].trim();
        open += line.matches(')').count() as i32 - line.matches('(').count() as i32;
        let words_only = !line.is_empty() && line.split(' ').all(|w| w.starts_with(|c: char| c.is_ascii_lowercase()) && w.bytes().all(|b| b.is_ascii_lowercase()));
        let part = if open > 0 { !line.contains(['{', '}']) } else { line.starts_with('@') || line.starts_with("//") || words_only };
        if !part {
            break;
        }
        start = above;
    }
    &text[start..at]
}

/// The simple names of the annotations in a [`header`].
fn annotations(header: &str) -> impl Iterator<Item = &str> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@(?:[\w]+:)?(?:\w+\.)*(\w+)").unwrap());
    NAME.captures_iter(header).filter_map(|c| c.get(1)).map(|m| m.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    /// The names of each color, in order.
    fn colored(files: &[(&str, &str)], text: &str) -> Vec<(Style, Vec<String>)> {
        let mut files = files.to_vec();
        files.push(("demo/Use.kt", text));
        let (dir, index) = project(&files);
        let found = colors(|| Some(&index), "demo/Use.kt", text, false, &mut Looks::default()).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let mut out: std::collections::BTreeMap<Style, Vec<String>> = Default::default();
        for (range, style) in found {
            out.entry(style).or_default().push(text[range].to_owned());
        }
        out.into_iter().collect()
    }

    fn names(words: &str) -> Vec<String> {
        words.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn calls_and_variables_by_what_they_refer_to() {
        let other = "package demo\n\nannotation class Tag\n\nclass Model(val title: String, var count: Int) {\n    fun load() = 1\n    suspend fun wait() = 1\n    companion object {\n        val EMPTY = Model(\"\", 0)\n    }\n}\n\n\
                     enum class Level { Low, High }\n\nval limit = 3\nvar total = 3\nval Model.short: String get() = title\nfun Model.save() = 1\nfun top() = 1\ninfix fun Int.upTo(end: Int) = end\n";
        let uses = "package demo\n\nimport demo.Level.High\n\n@Tag\nfun use(m: Model, f: () -> Unit) {\n    m.load(); m.wait(); m.save(); top(); Model(\"\", limit)\n    m.count = total + 1 upTo 2\n    f()\n    print(\"$limit ${m.title} ${m.short}\")\n    \
                    val level = Level.Low\n    top(level, High)\n}\n";
        let found = colored(&[("demo/Other.kt", other)], uses);
        let expected = vec![
            ("attribute", names("Tag")),
            ("constant", names("High limit total limit short Low High")),
            ("function.extension", names("save upTo")),
            ("function.top", names("top top")),
            ("property", names("count title")),
            ("variable.mutable", names("count total")),
        ];
        let found: Vec<_> = found.into_iter().filter(|(style, _)| *style != PLAIN).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn composable_and_dsl_calls() {
        let other = "package demo\n\nannotation class Composable\n\n@DslMarker\nannotation class Mark\n\n@Mark\nclass Html {\n    fun text(s: String) = 1\n}\n\nfun html(build: Html.() -> Unit) = 1\n\n\
                     @Composable\nfun Row(content: @Composable () -> Unit) = 1\n\nobject Theme {\n    val shapes: Int\n        @Composable\n        get() = 1\n}\n";
        let uses = "package demo\n\nfun use(page: Html) {\n    html { text(\"\") }\n    page.text(\"\")\n    Row { Theme.shapes }\n}\n";
        let found = colored(&[("demo/Other.kt", other)], uses);
        let expected = vec![("function.composable", names("Row shapes")), (dsl_style("demo.Mark"), names("html text")), ("function.member", names("Html text Theme"))];
        assert_eq!(found, expected);
        // As `KotlinDslSemanticAnalyzer` numbers them.
        assert_eq!(["demo.Mark", "androidx.compose.foundation.lazy.LazyScopeMarker"].map(dsl_style), ["function.dsl1", "function.dsl3"]);
    }

    #[test]
    fn what_cannot_be_told_has_no_color() {
        // A property's name on a call, and names nothing declares.
        let other = "package demo\n\nval String.tag get() = 1\n";
        assert_eq!(colored(&[("demo/Other.kt", other)], "package demo\n\nfun use(a: Unknown) = a.tag(\"\").b(c)\n"), []);
    }

    #[test]
    fn stops_when_no_longer_wanted() {
        assert_eq!(colors(|| None::<&ProjectIndex>, "A.kt", "val a = b\n", false, &mut Looks::default()), None);
    }
}
