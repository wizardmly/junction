//! From a decompiled stub to its library's downloaded sources, as IntelliJ
//! goes from a class file's declaration to the source's. A Java class is at
//! the same path; a Kotlin multiplatform library keeps its files under
//! `commonMain` / `jvmMain`, a facade (`DurationKt`) is another file's
//! (`Duration.kt`) or several files', and the built-in types' stub is none's,
//! so the declaration is looked for in the files of its package.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use super::lang::Lang;
use super::presentation;
use super::symbols::{self, Symbol};

/// Where the declaration `line` is in, in the stub `text`, is declared in
/// the sources unpacked in `root` (the 0-based line and column): the innermost
/// one around the line that they have; the stub's first when it is outside
/// any. `stub` is the stub's path in the library.
pub fn declaration(root: &Path, stub: &str, text: &str, line: u32) -> Option<(PathBuf, u32, u32)> {
    let lang = Lang::from_path(stub)?;
    let ours = symbols::extract(lang, text);
    let mut around: Vec<&Symbol> = ours.iter().filter(|s| s.line <= line && line <= s.end_line).collect();
    around.sort_by_key(|s| s.end_line - s.line);
    let known = !around.is_empty();
    if !known {
        around.extend(ours.first());
    }
    let signatures = signatures(lang, text);
    let package = package(text);
    let base = stub.rsplit_once('.').map_or(stub, |(base, _)| base);
    let files: Vec<(PathBuf, Lang, String)> = files(root).into_iter().filter_map(|(path, lang)| Some((std::fs::read_to_string(&path).ok()?, path, lang))).filter(|(text, ..)| self::package(text) == package).map(|(text, path, lang)| (path, lang, text)).collect();
    around.into_iter().find_map(|wanted| {
        let same = |s: &Symbol| s.name == wanted.name && s.container == wanted.container;
        let nth = ours.iter().filter(|s| same(s)).position(|s| std::ptr::eq(s, wanted));
        let signature = signatures.get(&(wanted.line, wanted.name.clone()));
        let mut best: Option<((bool, bool, bool, bool), PathBuf, u32, u32)> = None;
        for (path, lang, text) in files.iter().filter(|(_, _, text)| text.contains(&wanted.name)) {
            let theirs = symbols::extract(*lang, text);
            let signatures = self::signatures(*lang, text);
            let same_path = root.join(base) == path.with_extension("");
            for (i, s) in theirs.iter().filter(|s| same(s)).enumerate() {
                let rank = (signature == signatures.get(&(s.line, s.name.clone())), !expected(&theirs, text, s), same_path, Some(i) == nth);
                if best.as_ref().is_none_or(|(b, ..)| rank > *b) {
                    best = Some((rank, path.clone(), s.line, s.col));
                }
            }
        }
        best
    })
    // From outside any declaration: the file from its start.
    .map(|(_, path, line, col)| if known { (path, line, col) } else { (path, 0, 0) })
}

/// The Kotlin and Java files under `root`, in order.
fn files(root: &Path) -> Vec<(PathBuf, Lang)> {
    let mut out = Vec::new();
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(path);
            } else if let Some(lang @ (Lang::Kotlin | Lang::Java)) = path.to_str().and_then(Lang::from_path) {
                out.push((path, lang));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub(super) fn package(text: &str) -> Option<&str> {
    static PACKAGE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?m)^\s*package\s+([\w.`]+)").unwrap());
    Some(PACKAGE.captures(text)?.get(1)?.as_str())
}

/// What tells overloads apart, by the declaration's line and name: a Kotlin
/// function's receiver and parameters (a stub has their names), a Java
/// method's parameter types.
fn signatures(lang: Lang, text: &str) -> std::collections::HashMap<(u32, String), String> {
    let texts = presentation::completion_texts(lang, text, None).into_iter();
    texts
        .filter(|(_, t)| !t.is_type)
        .map(|(at, t)| {
            let params = t.params.unwrap_or_default();
            let params = if lang == Lang::Java { java_types(&params) } else { params };
            (at, format!("{}.{params}", t.receiver.unwrap_or_default()))
        })
        .collect()
}

/// `(Map<K, V> map, E... rest)` → `Map<K, V>,E...,`.
fn java_types(params: &str) -> String {
    let params = params.trim_start_matches('(').trim_end_matches(')');
    let (mut out, mut depth, mut start) = (String::new(), 0, 0);
    for (i, c) in params.char_indices().chain([(params.len(), ',')]) {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                if let Some((ty, _name)) = params[start..i].trim().rsplit_once(' ') {
                    out.push_str(ty.trim());
                    out.push(',');
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    out
}

/// Whether a declaration or one around it is Kotlin's `expect`, whose
/// `actual` is what the library was compiled from.
fn expected(all: &[Symbol], text: &str, symbol: &Symbol) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    all.iter()
        .filter(|s| s.line <= symbol.line && symbol.line <= s.end_line)
        .any(|s| lines.get(s.line as usize).is_some_and(|l| l.split(&s.name).next().unwrap_or_default().split_whitespace().any(|w| w == "expect")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sources' files in a temp folder of the test's own.
    fn found(files: &[(&str, &str)], stub: &str, text: &str, line: u32) -> Option<(String, u32, u32)> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("junction-sources-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let out = declaration(&root, stub, text, line).map(|(path, line, col)| (path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), line, col));
        std::fs::remove_dir_all(&root).ok();
        out
    }

    #[test]
    fn finds_the_same_member_in_the_source() {
        let stub = "package a\n\npublic final class Box {\n    public fun size(): Int = COMPILED_CODE\n    public fun put(p0: Int): Unit = COMPILED_CODE\n    public fun put(p0: Int, p1: Int): Unit = COMPILED_CODE\n    constructor() { /* compiled code */ }\n}\n";
        let source = "package a\n\n/** A box. */\nclass Box {\n    // How many.\n    fun size(): Int = items.size\n\n    fun put(item: Int) {\n        items += item\n    }\n\n    fun put(item: Int, at: Int) {\n        items.add(at, item)\n    }\n}\n";
        let at = |line| found(&[("a/Box.kt", source)], "a/Box.kt", stub, line).unwrap();
        assert_eq!(at(3), ("a/Box.kt".to_owned(), 5, 8));
        // The second overload.
        assert_eq!(at(5), ("a/Box.kt".to_owned(), 11, 8));
        // On the class line, and on what the source doesn't write: the class.
        assert_eq!(at(2), ("a/Box.kt".to_owned(), 3, 6));
        assert_eq!(at(6), ("a/Box.kt".to_owned(), 3, 6));
        // Outside any declaration.
        assert_eq!(at(0), ("a/Box.kt".to_owned(), 0, 0));
        assert_eq!(found(&[("a/Other.kt", "package a\n\nclass Other\n")], "a/Box.kt", stub, 3), None);
    }

    #[test]
    fn multiplatform_sources_and_facades() {
        let files = [
            ("commonMain/time/Duration.kt", "package kotlin.time\n\npublic expect class Mark {\n    public fun now(): Int\n}\n\npublic inline fun Int.twice(block: () -> Unit): Int = this\n\npublic inline fun Long.twice(crossinline block: () -> Unit): Long = this\n"),
            ("jvmMain/time/Mark.kt", "package kotlin.time\n\npublic actual class Mark {\n    public actual fun now(): Int = 1\n}\n"),
            // Another package's.
            ("commonMain/time/Other.kt", "package kotlin.time.other\n\nfun Long.twice(block: () -> Unit): Long = this\n"),
        ];
        let facade = "package kotlin.time\n\n@A inline fun Long.twice(crossinline block: () -> Unit): Long { /* compiled code */ }\n@A inline fun Int.twice(block: () -> Unit): Int { /* compiled code */ }\n";
        assert_eq!(found(&files, "kotlin/time/DurationKt.kt", facade, 2), Some(("commonMain/time/Duration.kt".to_owned(), 8, 23)));
        assert_eq!(found(&files, "kotlin/time/DurationKt.kt", facade, 3), Some(("commonMain/time/Duration.kt".to_owned(), 6, 22)));
        // The actual one, not the expected one.
        let mark = "package kotlin.time\n\nclass Mark {\n    fun now(): Int { /* compiled code */ }\n}\n";
        assert_eq!(found(&files, "kotlin/time/Mark.kt", mark, 3), Some(("jvmMain/time/Mark.kt".to_owned(), 3, 22)));
    }

    #[test]
    fn java_overloads_by_their_types() {
        let source = "package a;\n\npublic class Box {\n    public void put(java.util.Map<String, E> map, int at) {}\n    void put(long at) {}\n    public void put(int at) {}\n}\n";
        let stub = "package a;\n\npublic class Box {\n    public void put(int p0) { /* compiled code */ }\n    public void put(Map<String, E> p0, int p1) { /* compiled code */ }\n}\n";
        assert_eq!(found(&[("a/Box.java", source)], "a/Box.java", stub, 3), Some(("a/Box.java".to_owned(), 5, 16)));
        assert_eq!(java_types("(Map<K, V> map, E... rest)"), "Map<K, V>,E...,");
        assert_eq!(java_types("()"), "");
    }
}
