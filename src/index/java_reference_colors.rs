//! The colors of the names in Java code that take the project's other files
//! to be told: inherited fields and static methods, `A::b`, the classes of
//! annotations in an `import` (IntelliJ's `JavaNamesHighlightVisitor`). The
//! file itself tells the others ([`super::java_syntax`]).

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::java_syntax::{Kind, Unsure, unsure};
use super::kotlin_reference_colors::{Colored, Style};
use super::lang::Lang;
use super::store::ProjectIndex;
use super::symbols::{Symbol, SymbolKind};
use super::{nav, overloads};

const ANNOTATION: Style = "attribute";
const FIELD: Style = "property";
const STATIC_FIELD: Style = "constant";
const STATIC_METHOD: Style = "function.static";
/// A method that isn't static.
const PLAIN: Style = "function.member";

/// The colored names of the Java file at `path`, over what
/// [`super::java_syntax::colors`] gives. `index` gives the project's for one
/// name at a time, None to give up.
pub fn colors<'i, G: std::ops::Deref<Target = ProjectIndex>>(index: impl Fn() -> Option<G> + 'i, path: &str, text: &str) -> Option<Vec<Colored>> {
    let mut found = Members::default();
    let mut out = Vec::new();
    for name in unsure(text) {
        let index = index()?;
        if let Some(style) = found.style(&index, path, text, &name) {
            out.push((name.range, style));
        }
    }
    Some(out)
}

#[derive(Default)]
struct Members {
    texts: HashMap<String, Option<Arc<str>>>,
    /// A class and what is above it.
    supers: HashMap<String, Rc<[String]>>,
    named: HashMap<(Rc<[String]>, Kind, String), Found>,
}

#[derive(Clone, Copy)]
enum Found {
    Nothing,
    Style(Style),
    /// Methods of both kinds.
    Several,
}

impl Members {
    fn style(&mut self, index: &ProjectIndex, path: &str, text: &str, name: &Unsure) -> Option<Style> {
        let word = &text[name.range.clone()];
        let key = (name.classes.clone(), name.kind, word.to_owned());
        let found = match self.named.get(&key) {
            Some(found) => *found,
            None if name.kind == Kind::Class => {
                let called_so: Vec<(&str, u32)> = index.symbols_named(word).filter(|(_, e, s)| s.kind.is_type() && matches!(e.lang, Lang::Java | Lang::Kotlin)).map(|(path, _, s)| (path, s.line)).collect();
                let mut found = Found::Nothing;
                if called_so.into_iter().any(|(path, line)| self.is_annotation(index, path, line, word)) {
                    let targets = nav::definitions(index, path, Lang::Java, text, name.range.start);
                    // On its own name there is no other.
                    if targets.iter().any(|t| self.is_annotation(index, &t.path, t.line, word)) {
                        found = Found::Style(ANNOTATION);
                    }
                }
                self.named.insert(key, found);
                found
            }
            None => {
                let found = name.classes.iter().map(|class| self.member(index, class, name.kind, word)).find(|found| !matches!(found, Found::Nothing)).unwrap_or(Found::Nothing);
                self.named.insert(key, found);
                found
            }
        };
        match found {
            Found::Nothing => None,
            Found::Style(style) => Some(style),
            Found::Several => {
                let targets = nav::definitions(index, path, Lang::Java, text, name.range.start);
                let mut styles = targets.iter().filter_map(|target| {
                    let entry = index.file(&target.path)?;
                    let symbol = entry.symbols.iter().find(|s| s.line == target.line && s.col == target.col)?;
                    symbol.kind.is_callable().then(|| self.style_of(index, &target.path, entry.lang, symbol))?
                });
                let first = styles.next()?;
                styles.all(|style| style == first).then_some(first)
            }
        }
    }

    /// What the members called `word` of a class and those above it are.
    fn member(&mut self, index: &ProjectIndex, class: &str, kind: Kind, word: &str) -> Found {
        let supers = self.supers.entry(class.to_owned()).or_insert_with(|| nav::with_supers(index, class.to_owned()).into()).clone();
        let mut out = Found::Nothing;
        for (at, ty) in supers.iter().enumerate() {
            for (path, entry, symbol) in index.symbols_named(word) {
                let fits = match kind {
                    Kind::Field => !symbol.kind.is_callable() && !symbol.kind.is_type() && entry.lang == Lang::Java,
                    _ => symbol.kind.is_callable() && symbol.kind != SymbolKind::Constructor,
                };
                if !fits || !matches!(entry.lang, Lang::Java | Lang::Kotlin) || !nav::owned_by(symbol.container.as_deref(), ty) || at > 0 && self.has(index, path, symbol, "private") {
                    continue;
                }
                let Some(style) = self.style_of(index, path, entry.lang, symbol) else { continue };
                out = match out {
                    Found::Nothing => Found::Style(style),
                    Found::Style(before) if before == style => out,
                    _ => return Found::Several,
                };
            }
            // A field hides those above it.
            if kind == Kind::Field && !matches!(out, Found::Nothing) {
                break;
            }
        }
        out
    }

    fn style_of(&mut self, index: &ProjectIndex, path: &str, lang: Lang, symbol: &Symbol) -> Option<Style> {
        let is_static = match lang {
            Lang::Java => self.has(index, path, symbol, "static") || symbol.kind == SymbolKind::EnumMember || !symbol.kind.is_callable() && overloads::in_interface(index, path, symbol),
            // Only a companion's `@JvmStatic` and a file's functions are.
            _ => symbol.container.is_none(),
        };
        Some(match (symbol.kind.is_callable(), is_static) {
            (true, true) => STATIC_METHOD,
            (true, false) => PLAIN,
            (false, true) => STATIC_FIELD,
            (false, false) => FIELD,
        })
    }

    fn text(&mut self, index: &ProjectIndex, path: &str) -> Option<Arc<str>> {
        self.texts.entry(path.to_owned()).or_insert_with(|| index.read_text(path).map(Into::into)).clone()
    }

    fn has(&mut self, index: &ProjectIndex, path: &str, symbol: &Symbol, modifier: &str) -> bool {
        self.text(index, path).is_some_and(|text| overloads::modified(&text, symbol, modifier))
    }

    fn is_annotation(&mut self, index: &ProjectIndex, path: &str, line: u32, name: &str) -> bool {
        let text = self.text(index, path);
        let line = text.as_deref().and_then(|text| text.lines().nth(line as usize)).unwrap_or_default();
        line.contains("@interface") || nav::declared_with(line, name, "annotation")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    #[test]
    fn names_of_other_files() {
        let base = "package a;\n\npublic class Base implements Sizes {\n    protected int count;\n    static int total;\n    private int hidden;\n    static void log(String s) {}\n    void load() {}\n    static String of(int i) { return \"\"; }\n    public static class Part { int size; }\n}\n";
        let sizes = "package a;\n\ninterface Sizes {\n    int small = 1;\n}\n";
        let other = "package b;\n\nclass Other {\n    int missing;\n    static void away() {}\n}\n";
        let mark = "package a;\n\npublic @interface Mark {}\n";
        let uses = "package a;\n\nimport a.Mark;\nimport a.Base;\n\nclass Use extends Base {\n    static void own(int i) {}\n    void own(String s) {}\n    void f(int local) {\n        count = local + total + small + hidden + missing;\n        log(\"\");\n        load();\n        away();\n        own(1);\n        own(\"\");\n        \
                    map(Base::of);\n        map(Base::load);\n        f(Mark.class); new Part() { int g() { log(\"\"); return size + count; } };\n    }\n}\n";
        let (dir, index) = project(&[("a/Base.java", base), ("a/Sizes.java", sizes), ("b/Other.java", other), ("a/Mark.java", mark), ("a/Use.java", uses)]);
        let found = colors(|| Some(&index), "a/Use.java", uses).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let found: Vec<(&str, Style)> = found.into_iter().map(|(range, style)| (&uses[range], style)).collect();
        let expected = [
            ("Mark", ANNOTATION),
            ("count", FIELD),
            ("total", STATIC_FIELD),
            ("small", STATIC_FIELD),
            ("log", STATIC_METHOD),
            ("load", PLAIN),
            ("own", STATIC_METHOD),
            ("own", PLAIN),
            ("of", STATIC_METHOD),
            ("load", PLAIN),
            ("Mark", ANNOTATION),
            ("log", STATIC_METHOD),
            ("size", FIELD),
            ("count", FIELD),
        ];
        assert_eq!(found, expected);
        assert_eq!(colors(|| None::<&ProjectIndex>, "a/Use.java", uses), None);
    }
}
