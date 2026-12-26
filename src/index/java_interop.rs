//! What Kotlin and Java see of each other's libraries: which Java members a
//! name in a Kotlin file can mean, and which of the two `String`s or
//! `List`s, the JDK's or Kotlin's own.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::ops::Range;

use super::extensions;
use super::lang::Lang;
use super::nav::{Target, code_before, is_word_char};
use super::overloads;
use super::store::{FileEntry, ProjectIndex};
use super::symbols::{Symbol, SymbolKind};

/// The JDK's classes that Kotlin has types of its own for
/// (`JavaToKotlinClassMap`), by package.
const MAPPED: &[(&str, &[&str])] = &[
    ("java/lang", &["Object", "String", "CharSequence", "Throwable", "Cloneable", "Number", "Comparable", "Enum", "Iterable", "Boolean", "Character", "Byte", "Short", "Integer", "Long", "Float", "Double"]),
    ("java/util", &["Iterator", "Collection", "Set", "List", "Map", "ListIterator"]),
];

/// Those Kotlin has a type alias for (`isJavaClassWithKotlinTypeAlias`), and
/// the annotations it has its own of (`javaToKotlinNameMap`).
const ALIASED: &[(&str, &[&str])] = &[
    (
        "java/lang",
        &[
            "Error", "Exception", "RuntimeException", "IllegalArgumentException", "IllegalStateException", "IndexOutOfBoundsException", "UnsupportedOperationException", "ArithmeticException", "NumberFormatException",
            "NullPointerException", "ClassCastException", "AssertionError", "Appendable", "StringBuilder", "Deprecated",
        ],
    ),
    ("java/lang/annotation", &["Annotation", "Target", "Retention", "Documented"]),
    ("java/util", &["NoSuchElementException", "ConcurrentModificationException", "Comparator", "RandomAccess", "ArrayList", "LinkedHashMap", "HashMap", "LinkedHashSet", "HashSet"]),
    ("java/nio/charset", &["CharacterCodingException"]),
];

/// Kotlin's types that no class file is for: Java has none of them.
const BUILT_IN: &[&str] = &[
    "Any", "Nothing", "Boolean", "Char", "Byte", "Short", "Int", "Long", "Float", "Double", "String", "CharSequence", "Number", "Comparable", "Enum", "Annotation", "Throwable", "Cloneable", "Array", "BooleanArray", "CharArray",
    "ByteArray", "ShortArray", "IntArray", "LongArray", "FloatArray", "DoubleArray", "Iterable", "MutableIterable", "Collection", "MutableCollection", "List", "MutableList", "Set", "MutableSet", "Map", "MutableMap", "Iterator",
    "MutableIterator", "ListIterator", "MutableListIterator",
];

/// Whether the file at `path` is one of those classes, listed by package.
fn is_in(classes: &[(&str, &[&str])], path: &str) -> bool {
    let path = path.replace('\\', "/");
    let Some((folder, file)) = path.rsplit_once('/') else { return false };
    let Some(class) = file.strip_suffix(".java") else { return false };
    classes.iter().any(|(package, classes)| folder.strip_suffix(package).is_some_and(|f| f.ends_with('/')) && classes.contains(&class))
}

/// Whether the file at `path` is the JDK's class that Kotlin's type `class`
/// stands for.
pub fn is_mapped(path: &str) -> bool {
    is_in(MAPPED, path)
}

/// Whether a `lang` file isn't to use the library type `symbol` of the file
/// at `path`, as it has another for it: Kotlin its own `List`
/// (`isJavaClassNotToBeUsedInKotlin`), Java the JDK's.
pub fn has_another(index: &ProjectIndex, lang: Lang, path: &str, symbol: &Symbol) -> bool {
    if !symbol.kind.is_type() || !ProjectIndex::is_external(path) {
        return false;
    }
    let top_level = symbol.container.is_none();
    if lang == Lang::Java {
        // `kotlin.collections.Map.Entry` goes with its `Map`.
        let class = symbol.container.as_deref().map_or(symbol.name.as_str(), |c| c.split('.').next().unwrap_or(c));
        return is_kotlin_own(path) && (BUILT_IN.contains(&class) || Seen::of(index, lang, path, class) == Seen::Nothing);
    }
    let kotlins = |name: &str| index.symbols_named(name).any(|(p, _, s)| s.kind.is_type() && s.container.is_none() && is_kotlin_own(p));
    // What isn't meant to be called from code (`isExcludedFromAutoImport`).
    if is_kotlin_own(path) {
        let path = path.replace('\\', "/");
        return ["/kotlin/jvm/internal/", "/kotlin/coroutines/intrinsics/", "/kotlin/coroutines/jvm/internal/", "/kotlin/reflect/jvm/internal/"].iter().any(|package| path.contains(package));
    }
    if is_mapped(path) {
        return (top_level || symbol.name == "Entry") && kotlins("List");
    }
    top_level && is_in(ALIASED, path) && kotlins(&symbol.name)
}

/// Whether the file at `path` is of the Kotlin standard library.
pub fn is_kotlin_own(path: &str) -> bool {
    let path = path.replace('\\', "/");
    ProjectIndex::is_external(&path) && path.rsplit_once('/').is_some_and(|(folder, _)| folder.ends_with("/kotlin") || folder.contains("/kotlin/"))
}

/// A name used in a file, and the classes of the value it is used on, the
/// nearest first (none when they aren't known).
pub struct Use<'a> {
    pub index: &'a ProjectIndex,
    pub lang: Lang,
    pub text: &'a str,
    pub range: &'a Range<usize>,
    pub receivers: &'a [String],
    /// What the file imports, once asked for.
    scope: OnceCell<overloads::Scope>,
    /// Whether the file sees the top level of the library files asked about.
    seen: RefCell<HashMap<String, bool>>,
}

impl<'a> Use<'a> {
    pub fn new(index: &'a ProjectIndex, lang: Lang, text: &'a str, range: &'a Range<usize>, receivers: &'a [String]) -> Use<'a> {
        Use { index, lang, text, range, receivers, scope: OnceCell::new(), seen: RefCell::default() }
    }

    /// Whether the name can mean `symbol` of the library file at `path`, not
    /// known to be a member of one of the receivers: another class's nested
    /// class can't be meant by its name alone, nor, in Kotlin, another Java
    /// class's member or an extension that isn't imported.
    pub fn reaches(&self, path: &str, entry: &FileEntry, symbol: &Symbol) -> bool {
        let before = &self.text[..code_before(self.text, self.range.start)];
        let accessed = before.ends_with('.') || before.ends_with("::");
        let known = accessed && !self.receivers.is_empty();
        let Some(class) = symbol.container.as_deref().map(|c| c.rsplit('.').next().unwrap_or(c)) else {
            if self.lang != Lang::Kotlin || entry.lang != Lang::Kotlin || symbol.kind.is_type() || symbol.kind == SymbolKind::Constructor {
                return true;
            }
            let extension = extensions::says(symbol, "extension");
            return if extension { self.sees(path, symbol) } else { !known };
        };
        if symbol.kind.is_type() {
            let mentioned = || self.text.match_indices(class).any(|(i, _)| !self.text[..i].ends_with(is_word_char) && !self.text[i + class.len()..].starts_with(is_word_char));
            return !known && mentioned();
        }
        if self.lang != Lang::Kotlin || symbol.kind == SymbolKind::Constructor {
            return true;
        }
        // Another type's, or a class's that has none of the name.
        if known {
            return extensions::says(symbol, "extension");
        }
        if entry.lang != Lang::Java {
            return true;
        }
        // Only a Kotlin function can be `infix`.
        if overloads::infix(self.text, self.range).is_some() {
            return false;
        }
        if !accessed {
            return self.imports(class, &symbol.name);
        }
        // A method isn't read like a property.
        if symbol.kind.is_callable() && !before.ends_with("::") && !self.text[super::nav::after_name(self.text, self.range.end)..].trim_start_matches([' ', '\t']).starts_with(['(', '{', '<']) {
            return false;
        }
        // A static one is reached through its class alone.
        symbol.kind != SymbolKind::EnumMember && !self.index.read_text(path).is_some_and(|source| overloads::modified(&source, symbol, "static"))
    }

    /// Whether the file sees `symbol`, declared at the top level of the file
    /// at `path`, without its package's name.
    fn sees(&self, path: &str, symbol: &Symbol) -> bool {
        *self.seen.borrow_mut().entry(path.to_owned()).or_insert_with(|| {
            let scope = self.scope.get_or_init(|| overloads::Scope::of(self.text));
            self.index.read_text(path).is_none_or(|source| scope.level(&symbol.name, symbol, &source) < overloads::Scope::UNKNOWN)
        })
    }

    /// Whether the file imports `class.name`, or all of `class`.
    fn imports(&self, class: &str, name: &str) -> bool {
        let facts = super::file_facts::of(self.lang, self.text);
        let header = facts.header();
        let last = |q: &str| q.rsplit('.').next() == Some(class);
        header.imports.iter().any(|(n, q)| *n == *name && q.rsplit_once('.').is_some_and(|(holder, _)| last(holder))) || header.wildcards.iter().any(|w| last(w))
    }
}

/// Kotlin's words that are modifiers where a declaration or a type follows.
const MODIFIERS: &[&str] = &[
    "abstract", "actual", "annotation", "companion", "const", "crossinline", "data", "enum", "expect", "external", "final", "infix", "inline", "inner", "internal", "lateinit", "noinline", "open", "operator", "out", "override", "private",
    "protected", "public", "reified", "sealed", "suspend", "tailrec", "value", "vararg",
];

/// Whether the name at `range` of a Kotlin file is a modifier there:
/// `data class`, `suspend () -> Unit`.
pub fn is_modifier(text: &str, range: &Range<usize>) -> bool {
    let after = &text[range.end..];
    let word = &text[range.clone()];
    if !MODIFIERS.contains(&word) || !after.starts_with([' ', '\t']) || after.trim_start_matches([' ', '\t']).starts_with(['\r', '\n']) || text[..code_before(text, range.start)].ends_with('.') {
        return false;
    }
    let next: String = after.trim_start().chars().take_while(|c| is_word_char(*c)).collect();
    word == "suspend" && after.trim_start().starts_with('(') || MODIFIERS.contains(&next.as_str()) || matches!(next.as_str(), "class" | "interface" | "object" | "fun" | "val" | "var" | "constructor" | "typealias")
}

/// Those of `members`, of the first of `types` or the types above it, that
/// aren't what a `lang` file means as the other library has them too: Java
/// has the JDK's `String` and never Kotlin's; Kotlin has its own `String`,
/// with its extensions, and the JDK's where its own is only `expect`ed.
pub fn foreign(index: &ProjectIndex, lang: Lang, types: &[String], name: &str, members: &[&Target]) -> Vec<Target> {
    let class = |t: &Target| t.container.as_deref().and_then(|c| c.rsplit('.').next()).map(str::to_owned);
    let twin = |t: &Target| members.iter().any(|o| is_kotlin_own(&o.path) != is_kotlin_own(&t.path) && class(o) == class(t));
    let own = members.iter().any(|t| !is_mapped(&t.path));
    let extended = OnceCell::new();
    let is_foreign = |t: &Target| {
        if lang == Lang::Java {
            return is_kotlin_own(&t.path) && twin(t);
        }
        if is_mapped(&t.path) {
            // `name.isBlank()`: Kotlin's extension.
            return own || *extended.get_or_init(|| !extensions::applying(index, types, &|n| n == name).is_empty());
        }
        is_kotlin_own(&t.path) && twin(t) && class(t).is_some_and(|c| is_expected(index, &t.path, &c))
    };
    members.iter().filter(|t| is_foreign(t)).map(|t| (*t).clone()).collect()
}

/// Whether the `class` the file at `path` declares is an `expect` one.
fn is_expected(index: &ProjectIndex, path: &str, class: &str) -> bool {
    let (Some(entry), Some(text)) = (index.file(path), index.read_text(path)) else { return false };
    entry.symbols.iter().find(|s| s.kind.is_type() && s.container.is_none() && s.name == class).is_some_and(|s| overloads::modified(&text, s, "expect"))
}

/// What Kotlin sees of the JDK's classes it has types of its own for
/// besides those types' members (`JvmBuiltInsSignatures`), by name.
const ADDED: &[&str] = &[
    "chars", "codePoints", "forEach", "spliterator", "stream", "parallelStream", "getOrDefault", "setStackTrace", "fillInStackTrace", "getLocalizedMessage", "printStackTrace", "getStackTrace", "initCause", "getSuppressed", "addSuppressed",
];

/// Those only the mutable collections have.
const ADDED_MUTABLE: &[&str] = &["removeIf", "replaceAll", "merge", "compute", "computeIfAbsent", "computeIfPresent", "putIfAbsent", "replace", "addFirst", "addLast", "removeFirst", "removeLast"];

/// Whether the member `symbol` of the Java file at `path` is `private`: no
/// other file has it, the getter of its name is meant.
pub fn is_private(index: &ProjectIndex, path: &str, symbol: &Symbol) -> bool {
    index.read_text(path).is_some_and(|text| overloads::modified(&text, symbol, "private"))
}

/// Whether Kotlin has the method `name` of a Java class under another name,
/// as a property mostly, a value of the first of `types` being one of its
/// own collections: `map.keys`, not `keySet()`.
pub fn is_renamed(name: &str, types: &[String]) -> bool {
    let is = |ty: &str| types.iter().any(|t| t.rsplit('.').next() == Some(ty));
    match name {
        "size" => is("Collection") || is("Map"),
        "keySet" | "entrySet" | "values" => is("Map"),
        "length" | "charAt" => is("CharSequence"),
        _ => false,
    }
}

/// How much of a class a file of the other language's library sees.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    All,
    /// What Kotlin's own type of the name hasn't: `chars()`, `stream()`.
    Added,
    Nothing,
}

impl Seen {
    /// Of the library file at `path`'s top-level `class`, when the JDK and
    /// Kotlin both have one: as [`foreign`], for a list of its members.
    pub fn of(index: &ProjectIndex, lang: Lang, path: &str, class: &str) -> Seen {
        let twin = |fits: &dyn Fn(&str) -> bool| index.symbols_named(class).any(|(p, _, s)| s.kind.is_type() && s.container.is_none() && fits(p));
        let is_jdk = |p: &str| ProjectIndex::is_external(p) && p.replace('\\', "/").contains("/java/") && p.ends_with(".java");
        if is_kotlin_own(path) {
            let gone = if lang == Lang::Java { twin(&is_mapped) || twin(&is_jdk) && is_expected(index, path, class) } else { twin(&is_jdk) && is_expected(index, path, class) };
            return if gone { Seen::Nothing } else { Seen::All };
        }
        if lang == Lang::Kotlin && is_mapped(path) && twin(&|p| is_kotlin_own(p) && !is_expected(index, p, class)) { Seen::Added } else { Seen::All }
    }

    /// Whether the class's member `name` is seen on a value of the first of
    /// `types`, the rest being the types above it.
    pub fn has(self, name: &str, types: &[String]) -> bool {
        match self {
            Seen::All => true,
            Seen::Nothing => false,
            Seen::Added => ADDED.contains(&name) || ADDED_MUTABLE.contains(&name) && types.iter().any(|t| t.contains("Mutable")),
        }
    }
}

/// Whether `at` is in a comment or a string, but not where a doc comment
/// links to a declaration: `[Topic]`, `{@link Topic#name}`, `@see Topic`.
pub fn is_prose(text: &str, lang: Lang, at: usize) -> bool {
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let Some(range) = super::file_facts::of(lang, text).prose().iter().find(|r| r.start <= at && at < r.end).cloned() else { return false };
    // The name of a `$name` template.
    if text[..at].ends_with('$') {
        return false;
    }
    if !text[range.start..].starts_with("/**") {
        return true;
    }
    let before = text[line..at].trim_end_matches(|c: char| is_word_char(c) || matches!(c, '.' | '#'));
    let tag = before.trim_end().rsplit(|c: char| c.is_whitespace() || c == '{').next().unwrap_or_default();
    // Java's types in a link's parentheses: `{@link Topic#load(String)}`.
    let open = before.rfind("{@").is_some_and(|i| !before[i..].contains('}') && before[i..].starts_with("{@link"));
    !(before.ends_with('[') || open || matches!(tag, "@see" | "@param" | "@throws" | "@exception" | "@sample" | "@property" | "@link" | "@linkplain" | "@value"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_is_not_code() {
        let prose = |lang: Lang, code: &str| {
            let at = code.find('|').unwrap();
            is_prose(&code.replacen('|', "", 1), lang, at)
        };
        assert!(prose(Lang::Kotlin, "val s = \"paged |with care\"\n"));
        assert!(!prose(Lang::Kotlin, "val s = \"paged ${|with(x)}\"\n"));
        assert!(!prose(Lang::Kotlin, "val s = \"paged $|name\"\n"));
        assert!(!prose(Lang::Kotlin, "val s = \"a\" |to 1\n"));
        assert!(prose(Lang::Kotlin, "// the |name\nval a = 1\n"));
        assert!(prose(Lang::Kotlin, "/** The |name of [Topic.name]. */\nval a = 1\n"));
        assert!(!prose(Lang::Kotlin, "/** The name of [Topic.|name]. */\nval a = 1\n"));
        assert!(!prose(Lang::Kotlin, "/**\n * @param |name its name\n */\nfun f(name: String) {}\n"));
        assert!(prose(Lang::Java, "/** Loads the |topic. */\nclass A {}\n"));
        assert!(!prose(Lang::Java, "/** Loads {@link Topic#|load(String, int)}. */\nclass A {}\n"));
        assert!(!prose(Lang::Java, "/** Loads {@link Topic#load(String, |Topic)}. */\nclass A {}\n"));
        assert!(!prose(Lang::Java, "/** @see |Topic */\nclass A {}\n"));
    }

    #[test]
    fn modifiers_are_not_names() {
        let modifier = |code: &str| {
            let at = code.find('|').unwrap();
            let text = code.replacen('|', "", 1);
            is_modifier(&text, &super::super::nav::word_at(&text, at).unwrap().1)
        };
        assert!(modifier("|data class A") && modifier("|suspend inline fun f()") && modifier("fun f(block: |suspend () -> Unit)"));
        assert!(!modifier("|data = 1") && !modifier("|suspend { }") && !modifier("val a = |data\nval b = 1") && !modifier("topic.|value\nval b = 1"));
    }

    #[test]
    fn the_jdks_own_and_kotlins() {
        assert!(is_mapped("/c/jdk/21/java/lang/String.java") && is_mapped("C:\\c\\java\\util\\List.java"));
        assert!(!is_mapped("/c/jdk/21/java/lang/StringBuilder.java") && !is_mapped("/c/kotlin/String.kt"));
        let library = std::env::temp_dir().join("stdlib/kotlin/text/Strings.kt");
        assert!(is_kotlin_own(&library.to_string_lossy()) && !is_kotlin_own("app/src/main/kotlin/App.kt"));
    }

    /// A project's folder and index with these files as a library.
    fn with_library(files: &[(&str, &str)]) -> (std::path::PathBuf, ProjectIndex) {
        let (dir, mut index) = super::super::nav::tests::project(&[("app/Main.kt", "package app\n")]);
        let root = dir.join("library");
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let library = crate::index::libraries::Library { name: "lib".into(), group: "JDK", root, exclude: vec![], only: None, root_label: None, location: None, aar: None };
        index.external = std::sync::Arc::new(crate::index::libraries::ExternalIndex::build(vec![library], 1, None, &|_, _| {}));
        (dir, index)
    }

    /// The JDK's classes and Kotlin's of the same names.
    #[test]
    fn a_name_goes_to_the_library_its_language_means() {
        let files = [
            ("java/lang/String.java", "package java.lang;\n\npublic final class String implements CharSequence {\n    public int length() { return 0; }\n    public boolean isBlank() { return true; }\n    public IntStream chars() { return null; }\n}\n"),
            ("java/lang/StringBuilder.java", "package java.lang;\n\npublic final class StringBuilder {\n    public StringBuilder append(String s) { return this; }\n}\n"),
            ("java/lang/Redirect.java", "package java.lang;\n\npublic class Redirect {\n    public static Redirect to(String file) { return null; }\n    public String file() { return null; }\n    public static class Config {}\n}\n"),
            ("kotlin/String.kt", "package kotlin\n\npublic class String : CharSequence {\n    public override val length: Int\n}\n"),
            ("kotlin/text/Strings.kt", "package kotlin.text\n\npublic fun CharSequence.isBlank(): Boolean = true\npublic fun emptyText(): String = \"\"\n"),
            ("kotlin/text/StringBuilder.kt", "package kotlin.text\n\nexpect class StringBuilder {\n    fun append(value: String?): StringBuilder\n}\n"),
            ("kotlin/io/path/Paths.kt", "package kotlin.io.path\n\npublic val Path.name: String get() = \"\"\npublic fun held(): Any = object : Runnable {\n    override val size: Int get() = 1\n}\n"),
            ("kotlin/Tuples.kt", "package kotlin\n\npublic infix fun <A, B> A.to(that: B): Pair<A, B> = Pair(this, that)\n"),
        ];
        let (dir, index) = with_library(&files);
        let goes_to = |lang: Lang, code: &str| -> Vec<String> {
            let at = code.find('|').unwrap();
            let text = code.replacen('|', "", 1);
            let path = if lang == Lang::Java { "app/A.java" } else { "app/A.kt" };
            super::super::nav::definitions(&index, path, lang, &text, at).iter().map(|t| format!("{}:{}", t.path.replace('\\', "/").rsplit('/').next().unwrap(), t.line)).collect()
        };
        let java = |body: &str| goes_to(Lang::Java, &format!("package app;\n\nclass A {{\n    void run(String name, StringBuilder out) {{\n        {body}\n    }}\n}}\n"));
        let kotlin = |body: &str| goes_to(Lang::Kotlin, &format!("package app\n\nfun run(name: String, out: StringBuilder) {{\n    {body}\n}}\n"));
        assert_eq!(java("name.|length();"), ["String.java:3"]);
        assert_eq!(java("out.|append(name);"), ["StringBuilder.java:3"]);
        assert_eq!(kotlin("name.|length"), ["String.kt:3"]);
        assert_eq!(kotlin("name.|isBlank()"), ["Strings.kt:2"]);
        assert_eq!(kotlin("name.|chars()"), ["String.java:5"], "Kotlin has none of its own");
        assert_eq!(kotlin("out.|append(name)"), ["StringBuilder.java:3"], "what `expect` stands for");
        assert_eq!(kotlin("val a = name |to 1"), ["Tuples.kt:2"]);
        assert_eq!(kotlin("val a = unknown.|file"), Vec::<String>::new());
        assert_eq!(kotlin("val a = unknown.|name"), Vec::<String>::new(), "an extension that isn't imported");
        assert_eq!(goes_to(Lang::Kotlin, "package app\n\nimport kotlin.io.path.name\n\nfun run(path: Path) = path.|name\n"), ["Paths.kt:2"]);
        assert_eq!(kotlin("val a = unknown.|size"), Vec::<String>::new(), "an anonymous class's");
        assert_eq!(kotlin("val a: Any = unknown ?: |emptyText()"), ["Strings.kt:3"], "`?:` isn't a `::`");
        assert_eq!(kotlin("val a = \"write |to it\""), Vec::<String>::new());
        assert_eq!(kotlin("val a = |Config()"), Vec::<String>::new());
        assert_eq!(kotlin("val a = Redirect.|to(name)"), ["Redirect.java:3"]);
        std::fs::remove_dir_all(dir).ok();
    }
}
