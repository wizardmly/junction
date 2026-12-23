//! The types right above a class with the type arguments they are written
//! with: `class TopicDao : BaseDao<Topic>()`. The index has their names
//! only; the rest is read from the declaration.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::kotlin_signature::{closing, parts, split, type_params};
use super::kotlin_types;
use super::lang::Lang;
use super::nav::is_word_char;
use super::store::ProjectIndex;
use super::symbols::Symbol;

/// How far a declaration's header is read.
const HEADER: usize = 8192;

#[derive(Debug, Default, PartialEq)]
struct Header {
    /// `T`, `VH` of `Adapter<T, VH : Holder>`.
    params: Vec<String>,
    supers: Vec<String>,
}

/// The types right above `ty`, whose class is `symbol` of the file `path`:
/// `BaseDao<Topic>` for a `Dao<Topic>` where `class Dao<T> : BaseDao<T>`.
/// An argument that isn't told is `?`.
pub(super) fn of(index: &ProjectIndex, path: &str, lang: Lang, symbol: &Symbol, ty: &str) -> Vec<String> {
    let names = || symbol.supers.clone();
    if symbol.supers.is_empty() || !matches!(lang, Lang::Kotlin | Lang::Java) {
        return names();
    }
    let Some(header) = read(index, path, lang, symbol) else { return names() };
    with_arguments(&header, symbol, ty)
}

/// [`of`], of a class declared in `text`.
pub(super) fn in_text(lang: Lang, text: &str, symbol: &Symbol, ty: &str) -> Vec<String> {
    match crate::domain::rename::offset_of(text, symbol.line, symbol.col) {
        Some(at) if !symbol.supers.is_empty() => with_arguments(&header(lang, text, at), symbol, ty),
        _ => symbol.supers.clone(),
    }
}

fn with_arguments(header: &Header, symbol: &Symbol, ty: &str) -> Vec<String> {
    let args = parts(ty).1;
    let bound: HashMap<String, String> = if args.len() == header.params.len() { header.params.iter().cloned().zip(args.into_iter().map(str::to_owned)).collect() } else { HashMap::new() };
    let written = |name: &String| header.supers.iter().find(|s| parts(s).0 == name && s.contains('<'));
    symbol.supers.iter().map(|name| written(name).and_then(|s| kotlin_types::substitute(s, &header.params, &bound)).unwrap_or_else(|| name.clone())).collect()
}

/// The declaration's header, read again only when its file changed.
fn read(index: &ProjectIndex, path: &str, lang: Lang, symbol: &Symbol) -> Option<Arc<Header>> {
    type Cache = HashMap<(std::path::PathBuf, String, u32, u32), (u64, Arc<Header>)>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    const KEEP: usize = 4096;
    let version = index.edited_hash(path).or_else(|| index.file(path).map(|e| e.mtime))?;
    let key = (index.root.clone(), path.to_owned(), symbol.line, symbol.col);
    let cache = CACHE.get_or_init(Default::default);
    if let Some((_, header)) = cache.lock().ok().and_then(|c| c.get(&key).filter(|(v, _)| *v == version).cloned()) {
        return Some(header);
    }
    let text = index.read_text(path)?;
    let header = Arc::new(header(lang, &text, crate::domain::rename::offset_of(&text, symbol.line, symbol.col)?));
    if let Ok(mut cache) = cache.lock() {
        if cache.len() >= KEEP {
            cache.clear();
        }
        cache.insert(key, (version, header.clone()));
    }
    Some(header)
}

/// The header of the class named at `at`.
fn header(lang: Lang, text: &str, at: usize) -> Header {
    let mut to = text.len().min(at + HEADER);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    let text = &text[at..to];
    let after = text.trim_start_matches(is_word_char).trim_start();
    let (mut params, end) = type_params(after);
    if lang == Lang::Java {
        // `T extends A`: the name comes first.
        params = split(after[..end].trim_start_matches('<').strip_suffix('>').unwrap_or_default()).into_iter().filter_map(|p| p.split_whitespace().find(|w| !w.starts_with('@')).map(str::to_owned)).collect();
    }
    let rest = &after[end..];
    let supers = match lang {
        Lang::Java => java(rest),
        _ => kotlin(rest),
    };
    Header { params, supers }
}

/// ` @Inject constructor(a: A) : Base<T>(a), Other by a {`.
fn kotlin(text: &str) -> Vec<String> {
    let mut at = 0;
    // To the colon, past the primary constructor.
    loop {
        at += text[at..].len() - text[at..].trim_start().len();
        let rest = &text[at..];
        if rest.starts_with(':') {
            at += 1;
            break;
        }
        if rest.starts_with('(') {
            let Some(close) = closing(text, at) else { return Vec::new() };
            at = close + 1;
        } else if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else {
            let word = rest.strip_prefix('@').unwrap_or(rest);
            let len = word.find(|c: char| !is_word_char(c) && c != '.').unwrap_or(word.len());
            let known = rest.starts_with('@') || matches!(&word[..len], "constructor" | "private" | "internal" | "protected" | "public");
            if !known || len == 0 {
                return Vec::new();
            }
            at += rest.len() - word.len() + len;
        }
    }
    let list = clause(&text[at..]);
    split(&list)
        .into_iter()
        .filter_map(|s| {
            let s = s.split(" by ").next()?.trim();
            let s = s.strip_suffix("()").unwrap_or(s).trim();
            // `@Suppress("a") Base`.
            name(if s.starts_with('@') { s.split_once(' ')?.1.trim_start() } else { s })
        })
        .collect()
}

/// ` extends Base<T> implements A<T>, B {`.
fn java(text: &str) -> Vec<String> {
    let mut rest = text.trim_start();
    // A record's components.
    if rest.starts_with('(') {
        let Some(close) = closing(rest, 0) else { return Vec::new() };
        rest = &rest[close + 1..];
    }
    let end = rest.find(['{', ';']).unwrap_or(rest.len());
    let mut head = rest[..end].split_whitespace().collect::<Vec<_>>().join(" ");
    head.insert(0, ' ');
    let head = head.split(" permits ").next().unwrap_or_default().to_owned();
    // `class A<T extends B>` has its own before.
    let mut lists: Vec<&str> = Vec::new();
    for part in head.split(" implements ") {
        lists.push(part.strip_prefix(" extends ").unwrap_or(part));
    }
    lists.into_iter().flat_map(split).filter_map(name).collect()
}

fn name(written: &str) -> Option<String> {
    let written = written.split_whitespace().collect::<Vec<_>>().join(" ");
    written.starts_with(is_word_char).then_some(written)
}

/// The supertypes `text` starts with: to the body, or to the end of the
/// line that goes on with none.
fn clause(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    let mut before = ' ';
    let mut skip = 0;
    for (i, c) in text.char_indices() {
        if i < skip {
            continue;
        }
        match c {
            '/' if text[i..].starts_with("//") => {
                skip = i + text[i..].find('\n').unwrap_or(text.len() - i);
                continue;
            }
            '(' if depth <= 0 => {
                // The constructor's arguments aren't needed.
                let Some(close) = closing(text, i) else { break };
                skip = close + 1;
                out.push_str("()");
                before = ')';
                continue;
            }
            '<' => depth += 1,
            '>' if before != '-' => depth -= 1,
            '{' | ';' | '}' | '=' if depth <= 0 => break,
            '\n' if depth <= 0 => {
                let next = text[i..].trim_start();
                if !matches!(before, ' ' | ',') && !next.starts_with([',', '(']) && !next.starts_with("by ") {
                    break;
                }
            }
            _ => {}
        }
        out.push(if c.is_whitespace() { ' ' } else { c });
        if !c.is_whitespace() {
            before = c;
        }
    }
    let end = out.find(" where ").unwrap_or(out.len());
    out.truncate(end);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::extensions;
    use crate::index::nav::tests::project;

    fn read(lang: Lang, text: &str) -> (String, Vec<String>) {
        let header = header(lang, text, text.find("Dao").unwrap());
        (header.params.join(","), header.supers)
    }

    #[test]
    fn a_kotlin_header() {
        let supers = |text: &str| read(Lang::Kotlin, text).1;
        assert_eq!(read(Lang::Kotlin, "class Dao<T : Any, out K>(val a: Int) : Base<Map<K, T>>(a, { 1 }), Other {\n    val x: Int\n}"), ("T,K".to_owned(), vec!["Base<Map<K, T>>".to_owned(), "Other".to_owned()]));
        assert_eq!(supers("class Dao @Inject internal constructor(\n    a: A, // it: B\n) : Base<Topic>(\n    a,\n),\n    Other<Int> by a,\n    a.b.Third<String> {"), ["Base<Topic>", "Other<Int>", "a.b.Third<String>"]);
        assert_eq!(supers("interface Dao<T> : Base<T> where T : Any {"), ["Base<T>"]);
        assert_eq!(supers("interface Dao :\n    Base<(Int) -> String>,\n    // more\n    Other<Int>\n\nclass B : C<Int>"), ["Base<(Int) -> String>", "Other<Int>"]);
        assert_eq!(supers("object Dao : @Suppress(\"a\") Base<Int>()\nval a = 1"), ["Base<Int>"]);
        assert_eq!(supers("class Dao(val a: List<Int>)\n\nclass B : C<Int>"), Vec::<String>::new());
        assert_eq!(supers("class Dao\nfun f(): List<Int> = a"), Vec::<String>::new());
    }

    #[test]
    fn a_java_header() {
        assert_eq!(read(Lang::Java, "class Dao<T extends A, VH> extends Base<T,\n        VH> implements Other<Map<T, Integer>>, Third {"), ("T,VH".to_owned(), vec!["Base<T, VH>".to_owned(), "Other<Map<T, Integer>>".to_owned(), "Third".to_owned()]));
        assert_eq!(read(Lang::Java, "interface Dao extends A<Integer>, B {").1, ["A<Integer>", "B"]);
        assert_eq!(read(Lang::Java, "record Dao(List<String> a) implements A<Integer> {").1, ["A<Integer>"]);
        assert_eq!(read(Lang::Java, "class Dao {").1, Vec::<String>::new());
    }

    #[test]
    fn the_types_above_have_their_arguments() {
        let dao = "package a\n\ninterface Read<T>\nopen class Base<K, V> : Read<List<V>>\nabstract class Named<T> : Base<String, T>()\nclass TopicDao : Named<Topic>()\nclass Topic\n";
        let (dir, index) = project(&[("Dao.kt", dao)]);
        assert_eq!(extensions::above(&index, "TopicDao"), ["TopicDao", "Named<Topic>", "Base<String, Topic>", "Read<List<Topic>>"]);
        assert_eq!(extensions::above(&index, "Named<Int?>"), ["Named<Int?>", "Base<String, Int?>", "Read<List<Int?>>"]);
        assert_eq!(extensions::above(&index, "Named"), ["Named", "Base<String, ?>", "Read<List<?>>"]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
