//! What a name in a KDoc or Javadoc comment refers to, by the rules of
//! Kotlin's `KDocReferenceResolver` and IntelliJ's `PsiDocMethodOrFieldRef`:
//! first what the comment is about and its parameters, then the classes
//! around it, then the imports and the package.

use std::ops::Range;

use super::doc_references::{self, DocName};
use super::lang::Lang;
use super::nav::{self, Target};
use super::store::{FileEntry, ProjectIndex};
use super::symbols::{self, EXTENDS, Symbol, SymbolKind};
use super::{file_facts, overloads, sources};

/// A symbol and the file it is declared in.
type Found<'a> = (&'a str, &'a FileEntry, &'a Symbol);

/// What `name`, in a doc comment of the Java or Kotlin file `path`, refers
/// to; a parameter only when it is a property too.
pub fn definitions(index: &ProjectIndex, path: &str, lang: Lang, text: &str, name: &DocName) -> Vec<Target> {
    let mut found = Search { index, path, lang, text }.named(name).unwrap_or_default();
    found.sort_by(|a, b| (a.0 != path, a.0, a.2.line).cmp(&(b.0 != path, b.0, b.2.line)));
    found.iter().map(|(path, entry, symbol)| nav::symbol_target(path, entry.lang, symbol)).collect()
}

struct Search<'a> {
    index: &'a ProjectIndex,
    path: &'a str,
    lang: Lang,
    text: &'a str,
}

impl<'a> Search<'a> {
    fn named(&self, name: &DocName) -> Option<Vec<Found<'a>>> {
        let (entry, text) = (self.index.files.get_key_value(self.path).map(|(_, e)| e).or_else(|| self.index.file(self.path))?, self.text);
        let word = &text[name.range.clone()];
        let facts = file_facts::of(self.lang, text);
        let comment = facts.prose().iter().find(|c| c.contains(&name.range.start))?;
        let tree = symbols::parse(self.lang, text)?;
        let at = |offset: usize| {
            let (line, col) = nav::position(text, offset);
            entry.symbols.iter().find(|s| (s.line, s.col) == (line, col))
        };
        let documented = doc_references::name_of_documented(&tree, text, comment).and_then(at);
        if let Some(parameter) = doc_references::local(self.lang, &tree, text, comment, name) {
            return Some(at(parameter).map(|s| (self.path, entry, s)).into_iter().collect());
        }
        if name.param {
            return None;
        }

        // The classes whose members are seen, from the inside.
        let line = nav::position(text, comment.start).0;
        let mut around: Vec<&Symbol> = entry.symbols.iter().filter(|s| s.kind.is_type() && s.line <= line && line <= s.end_line).collect();
        around.reverse();
        around.splice(0..0, documented.filter(|s| s.kind.is_type()));
        let around: Vec<Found> = around.into_iter().map(|s| (self.path, entry, s)).collect();

        // `a.B#` before it.
        let from = text[..name.range.start].trim_end_matches(|c: char| nav::is_word_char(c) || matches!(c, '.' | '#')).len();
        let before: Vec<&str> = text[from..name.range.start].split(['.', '#']).filter(|part| !part.is_empty()).collect();
        let of_class = text[..name.range.start].ends_with('#');
        if self.lang == Lang::Java {
            if !of_class {
                return Some(self.types(&before, word, &around));
            }
            let classes = if before.is_empty() { around } else { self.types(&before[..before.len() - 1], before[before.len() - 1], &around) };
            if classes.is_empty() {
                // `UtilsKt#load`: Kotlin's top level.
                let facade = before.last()?;
                let written: Vec<Found> = self.all(word).into_iter().filter(|f| f.2.container.is_none() && nav::is_facade(self.index, f.0, facade)).collect();
                return Some(self.with_signature(written, name.range.end));
            }
            let mut members = classes.iter().map(|class| self.members(class, word)).find(|m| !m.is_empty()).unwrap_or_default();
            if members.is_empty() {
                // One that isn't written.
                members = classes.into_iter().filter(|c| c.2.name == word).take(1).collect();
            }
            return Some(self.with_signature(members, name.range.end));
        }

        if before.is_empty() {
            if let Some(this) = documented.filter(|s| s.name == word) {
                let alike = entry.symbols.iter().filter(|s| s.name == word && s.container == this.container && s.kind == this.kind);
                return Some(alike.map(|s| (self.path, entry, s)).collect());
            }
            if let Some(members) = around.iter().map(|class| best(self.members(class, word))).find(|m| !m.is_empty()) {
                return Some(members);
            }
            if let Some(class) = around.iter().find(|c| c.2.name == word) {
                return Some(vec![*class]);
            }
            return Some(best(self.in_scope(word, &|_| true)));
        }
        let classes = self.types(&before[..before.len() - 1], before[before.len() - 1], &around);
        for class in &classes {
            let members = best(self.members(class, word));
            if !members.is_empty() {
                return Some(members);
            }
        }
        if let Some(class) = classes.first() {
            // `[String.trimmed]`: an extension.
            let ours = |s: &Symbol| s.supers.iter().any(|on| on.strip_prefix(EXTENDS) == Some(class.2.name.as_str()));
            return Some(self.in_scope(word, &ours).into_iter().filter(|f| ours(f.2)).collect());
        }
        Some(best(self.in_package(&before.join("/"), word)))
    }

    /// The declarations of `word` that others can name.
    fn all(&self, word: &str) -> Vec<Found<'a>> {
        let mut found: Vec<Found> = self
            .index
            .symbols_named(word)
            .filter(|(_, e, _)| matches!(e.lang, Lang::Java | Lang::Kotlin))
            .filter(|(p, e, s)| if s.container.is_none() { *p == self.path || !e.is_local(s) } else { e.holding_member(s).is_none() || *p == self.path && s.kind.is_type() })
            .collect();
        let visible = |f: &Found| self.index.modules.visible(self.path, f.0);
        if found.iter().any(visible) {
            found.retain(visible);
        }
        found
    }

    /// The members called `word` of a class, else of the nearest one above
    /// it that has any.
    fn members(&self, class: &Found<'a>, word: &str) -> Vec<Found<'a>> {
        let all = self.all(word);
        let path = super::nested_types::path_of(class.2);
        let companion = format!("{path}.Companion");
        let own: Vec<Found> = all.iter().filter(|(p, _, s)| *p == class.0 && s.container.as_deref().is_some_and(|c| c == path || c == companion)).copied().collect();
        if !own.is_empty() || all.is_empty() {
            return own;
        }
        let above = nav::with_supers(self.index, path);
        let of = |class: &String| all.iter().filter(|(_, _, s)| s.kind != SymbolKind::Constructor && nav::owned_by(s.container.as_deref(), class)).copied().collect::<Vec<_>>();
        above.iter().skip(1).map(of).find(|found| !found.is_empty()).unwrap_or_default()
    }

    /// The classes that `word` after `before` (`a.b`, `Outer`) names.
    fn types(&self, before: &[&str], word: &str, around: &[Found<'a>]) -> Vec<Found<'a>> {
        let is_type = |f: &Found| f.2.kind.is_type();
        if let Some((last, first)) = before.split_last() {
            let outer = self.types(first, last, around);
            let found = match outer.first() {
                Some(outer) => self.members(outer, word),
                None => self.in_package(&before.join("/"), word),
            };
            return found.into_iter().filter(is_type).collect();
        }
        if let Some(class) = around.iter().find(|c| c.2.name == word) {
            return vec![*class];
        }
        let nested = around.iter().map(|class| self.members(class, word).into_iter().filter(is_type).collect::<Vec<_>>());
        nested.into_iter().find(|n| !n.is_empty()).unwrap_or_else(|| self.in_scope(word, &|s| s.kind.is_type()).into_iter().filter(is_type).collect())
    }

    /// What `word` names by the file's imports and package.
    fn in_scope(&self, word: &str, wanted: &dyn Fn(&Symbol) -> bool) -> Vec<Found<'a>> {
        let all = self.all(word);
        for packages in nav::jvm_type_scopes(self.lang, self.text, 0, word) {
            let found: Vec<Found> = all.iter().filter(|f| packages.iter().any(|p| self.is_in(f, p))).copied().collect();
            if found.iter().any(|f| wanted(f.2)) {
                return self.actual(found);
            }
        }
        Vec::new()
    }

    fn in_package(&self, package: &str, word: &str) -> Vec<Found<'a>> {
        self.all(word).into_iter().filter(|f| f.2.container.is_none() && self.is_in(f, package)).collect()
    }

    /// Without Kotlin's `expect` ones where the actual ones are there.
    fn actual(&self, found: Vec<Found<'a>>) -> Vec<Found<'a>> {
        if found.len() < 2 {
            return found;
        }
        let expected = |f: &Found| f.1.lang == Lang::Kotlin && self.index.read_text(f.0).is_some_and(|text| overloads::modified(&text, f.2, "expect"));
        let (expected, actual): (Vec<_>, Vec<_>) = found.into_iter().partition(expected);
        if actual.is_empty() { expected } else { actual }
    }

    /// Whether `package` (`a/b`, or a class `a/Outer`) has the symbol.
    fn is_in(&self, (path, entry, symbol): &Found, package: &str) -> bool {
        let Some(container) = symbol.container.as_deref() else {
            // Kotlin's folders needn't be the package's.
            let written = || self.index.read_text(path).is_some_and(|text| sources::package(&text).unwrap_or_default().replace('.', "/") == package);
            let is_class = package.rsplit('/').next().is_some_and(|p| p.starts_with(|c: char| c.is_ascii_uppercase()));
            return !is_class && (nav::in_jvm_package(path, package) || entry.lang == Lang::Kotlin && written());
        };
        let holder = container.trim_end_matches(".Companion").replace('.', "/");
        package.strip_suffix(holder.as_str()).and_then(|outer| outer.strip_suffix('/')).is_some_and(|outer| nav::in_jvm_package(path, outer))
    }

    /// Java: the method that the `(int, String)` at `at` tells, else the
    /// field, else the first.
    fn with_signature(&self, found: Vec<Found<'a>>, at: usize) -> Vec<Found<'a>> {
        let Some(list) = self.text[at..].strip_prefix('(').and_then(|rest| rest.split_once(')')).map(|(list, _)| list) else {
            let first = found.iter().find(|f| !f.2.kind.is_callable()).or_else(|| found.iter().min_by_key(|f| f.2.line));
            return first.copied().into_iter().collect();
        };
        // `@NonNull java.util.List<String> names`: List.
        let simple = |ty: &str| {
            let ty = ty.split('<').next().unwrap_or_default().trim();
            let array = ty.contains("[]") || ty.ends_with("...");
            let ty = ty.trim_end_matches("...");
            let end = ty.find(|c: char| !(nav::is_word_char(c) || c == '.')).unwrap_or(ty.len());
            (ty[..end].rsplit('.').next().unwrap_or_default().to_owned(), array)
        };
        let wanted: Vec<_> = list.split(',').map(|ty| ty.trim_start_matches(['*', '\n', ' '])).filter(|ty| !ty.is_empty()).map(simple).collect();
        let has = |f: &&Found| {
            let Some(text) = self.index.read_text(f.0) else { return false };
            let Some(parameters) = overloads::parameters(f.1.lang, &text, f.2) else {
                // Kotlin's `val isShown` as Java calls it.
                return f.1.lang == Lang::Kotlin && !f.2.kind.is_type() && wanted.is_empty();
            };
            // `<T extends View> T find(T view)`: erased, it takes a View.
            let same = |ty: &str, wanted: &str| ty == wanted || overloads::is_type_parameter(ty);
            parameters.len() == wanted.len() && (f.1.lang == Lang::Kotlin || parameters.iter().zip(&wanted).all(|(p, (ty, array))| same(&simple(overloads::unmarked(&p.ty)).0, ty) && (p.vararg || simple(&p.ty).1) == *array))
        };
        found.iter().find(has).copied().into_iter().collect()
    }
}

/// A scope's classes hide its functions, and they its properties.
fn best(found: Vec<Found>) -> Vec<Found> {
    let rank = |f: &Found| match f.2.kind {
        kind if kind.is_type() => 0,
        SymbolKind::Constructor => 3,
        kind if kind.is_callable() => 1,
        _ => 2,
    };
    let least = found.iter().map(rank).min();
    found.into_iter().filter(|f| Some(rank(f)) == least).collect()
}

/// The range of the name, for callers that have only where it is.
pub fn at(index: &ProjectIndex, path: &str, lang: Lang, text: &str, offset: usize) -> Option<(Range<usize>, Vec<Target>)> {
    let name = doc_references::at(lang, text, file_facts::of(lang, text).prose(), offset)?;
    let found = definitions(index, path, lang, text, &name);
    Some((name.range, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files and lines that the names of `text`'s doc comments mean.
    fn found(files: &[(&str, &str)], path: &str) -> Vec<(String, Vec<String>)> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("junction-doc-links-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        for (path, text) in files {
            std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
            std::fs::write(dir.join(path), text).unwrap();
        }
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        let text = files.iter().find(|(p, _)| *p == path).unwrap().1;
        let lang = Lang::from_path(path).unwrap();
        let names = doc_references::all(lang, text, file_facts::of(lang, text).prose());
        let shown = |t: Target| format!("{}:{}", t.path.rsplit('/').next().unwrap(), t.line + 1);
        let out = names.iter().map(|n| (text[n.range.clone()].to_owned(), definitions(&index, path, lang, text, n).into_iter().map(shown).collect())).collect();
        std::fs::remove_dir_all(&dir).ok();
        out
    }

    fn check(files: &[(&str, &str)], path: &str, expected: &[(&str, &[&str])]) {
        let expected: Vec<(String, Vec<String>)> = expected.iter().map(|(word, at)| (word.to_string(), at.iter().map(|a| a.to_string()).collect())).collect();
        assert_eq!(found(files, path), expected);
    }

    #[test]
    fn kdoc_links() {
        let files = [
            ("src/a/Use.kt", "package a\n\nimport b.Item\nimport b.shown\n\n/** [Item], [Item.id], [Item.of], [Item.shown], [shown], [b.Item], [Hidden]. */\nclass Use : Base() {\n    /** [id], [size], [Use], [load], [Base.load]. */\n    val id = 1\n    fun load() {}\n    fun load(a: Int) {}\n}\n"),
            ("src/a/Base.kt", "package a\n\nopen class Base {\n    val size = 1\n    open fun load() {}\n}\n"),
            // Its folder isn't the package's.
            ("common/Item.kt", "package b\n\nclass Item(val id: Int) {\n    companion object {\n        fun of() = Item(1)\n    }\n}\nfun Item.shown() = 1\nclass Hidden\n"),
        ];
        check(
            &files,
            "src/a/Use.kt",
            &[
                ("Item", &["Item.kt:3"]),
                ("Item", &["Item.kt:3"]),
                ("id", &["Item.kt:3"]),
                ("Item", &["Item.kt:3"]),
                ("of", &["Item.kt:5"]),
                ("Item", &["Item.kt:3"]),
                ("shown", &["Item.kt:8"]),
                ("shown", &["Item.kt:8"]),
                ("b", &[]),
                ("Item", &["Item.kt:3"]),
                ("Hidden", &[]),
                ("id", &["Use.kt:9"]),
                ("size", &["Base.kt:4"]),
                ("Use", &["Use.kt:7"]),
                ("load", &["Use.kt:10", "Use.kt:11"]),
                ("Base", &["Base.kt:3"]),
                ("load", &["Base.kt:5"]),
            ],
        );
    }

    #[test]
    fn javadoc_links() {
        let files = [
            ("a/Use.java", "package a;\n\n/**\n * {@link #load(int)}, {@link #load(String, int...)}, {@link #load(long)}, {@link #find(Use)}.\n * @see b.Item#id\n * @see UtilsKt#shown\n * @see Use#Use()\n */\nclass Use {\n    Use() {}\n    void load(int a) {}\n    void load(final String a, int... b) {}\n    <T extends Use> T find(T like) { return like; }\n}\n"),
            ("b/Item.java", "package b;\n\npublic class Item {\n    public int id() { return id; }\n    public int id;\n}\n"),
            ("a/Utils.kt", "package a\n\nfun shown() = 1\n"),
        ];
        check(
            &files,
            "a/Use.java",
            &[
                ("load", &["Use.java:11"]),
                ("int", &[]),
                ("load", &["Use.java:12"]),
                ("String", &[]),
                ("int", &[]),
                ("load", &[]),
                ("long", &[]),
                ("find", &["Use.java:13"]),
                ("Use", &["Use.java:9"]),
                ("b", &[]),
                ("Item", &["Item.java:3"]),
                ("id", &["Item.java:5"]),
                ("UtilsKt", &[]),
                ("shown", &["Utils.kt:3"]),
                ("Use", &["Use.java:9"]),
                ("Use", &["Use.java:10"]),
            ],
        );
    }
}
