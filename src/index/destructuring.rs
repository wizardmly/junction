//! The types of Kotlin's destructured variables, by the text: `for ((key,
//! value) in map)`, `{ (a, b) -> … }`, `val (a, b) = …`. Each name is a
//! component of what is destructured: a map entry's key and value, a
//! pair's or triple's parts, a data class's constructor properties. Unlike
//! [`nav`]'s receivers, which need a class name only, this keeps the
//! type arguments (`Map<String, List<Topic>>`).

use super::lang::Lang;
use super::nav::{self, Brace, brace_kind, cached_regex, is_word_char, lines_mentioning, owned_by, qualifier, unmatched_before};
use super::store::ProjectIndex;

/// How far receivers are followed.
const DEPTH: usize = 6;

/// Collections whose first type argument is what iterating them gives.
fn is_container(name: &str) -> bool {
    nav::CONTAINERS.contains(&name)
}

fn is_map(name: &str) -> bool {
    matches!(name, "Map" | "MutableMap" | "HashMap" | "LinkedHashMap" | "TreeMap" | "SortedMap" | "ConcurrentHashMap" | "ConcurrentMap" | "PersistentMap" | "ImmutableMap" | "ArrayMap" | "SnapshotStateMap")
}

/// The type of the destructured variable `name` in scope at `at`, with its
/// type arguments: `Some(None)` when it is one but its type can't be told
/// (nothing else of that name is meant), `None` when it isn't one.
pub(super) fn variable_type(index: &ProjectIndex, text: &str, at: usize, name: &str, depth: usize) -> Option<Option<String>> {
    // Most files destructure nothing: no need to look around.
    let destructures = ["for ((", "for((", "val (", "var (", "{ (", ") ->"].iter().any(|d| text.contains(d));
    if !destructures || name.is_empty() || name == "it" || depth > DEPTH {
        return None;
    }
    let (_, component, of) = binding(text, at, name)?;
    if let Some(ty) = component.written {
        return Some(Some(ty));
    }
    let whole = match of {
        Destructured::Value(end) => full_type(index, text, end, depth + 1),
        Destructured::Element(end) => element(&full_type(index, text, end, depth + 1).unwrap_or_default()),
    };
    Some(whole.and_then(|ty| component_type(index, &ty, component.at)))
}

/// [`variable_type`] of the receiver of the member at `start`.
pub(super) fn receiver_type(index: &ProjectIndex, text: &str, start: usize) -> Option<String> {
    let (name, at) = qualifier(text, start)?;
    if text[at + name.len()..].trim_start().starts_with(['(', '{', '[']) {
        return None;
    }
    variable_type(index, text, at, &name, 0).flatten()
}

/// What a destructuring takes apart: the expression ending at a byte, or
/// each element of it.
enum Destructured {
    Value(usize),
    Element(usize),
}

/// A destructured name: which component, and its type when written.
struct Component {
    at: usize,
    written: Option<String>,
}

/// The innermost destructuring in scope at `at` that declares `name`.
fn binding(text: &str, at: usize, name: &str) -> Option<(usize, Component, Destructured)> {
    let lambda = lambda_binding(text, at, name);
    // A lambda's own parameter hides the destructurings around it.
    let hidden = match &lambda {
        Some(Err(brace)) => *brace,
        Some(Ok((brace, ..))) => *brace,
        None => 0,
    };
    let mut found = lambda.and_then(Result::ok);
    if text.contains("for ((") || text.contains("for((") {
        let re = cached_regex(r"\bfor\s*\(\s*\(([^()]*)\)\s*in\s+")?;
        for c in re.captures_iter(&text[..at]) {
            let whole = c.get(0)?;
            let Some(component) = component(&c[1], name) else { continue };
            let open = whole.start() + text[whole.start()..].find('(')?;
            let Some(close) = closing(text, open) else { continue };
            if whole.start() >= hidden && at > close && in_loop(text, close, at) {
                found = Some((whole.start(), component, Destructured::Element(text[..close].trim_end().len())));
            }
        }
    }
    if text.contains("val (") || text.contains("var (") {
        let re = cached_regex(r"\b(?:val|var)\s*\(([^()]*)\)\s*=\s*")?;
        for c in re.captures_iter(&text[..at]) {
            let whole = c.get(0)?;
            let Some(component) = component(&c[1], name) else { continue };
            let end = expression_end(text, whole.end());
            let inside = found.as_ref().is_none_or(|(from, ..)| whole.start() > *from);
            if inside && whole.start() >= hidden && at >= end && encloses(text, unmatched_before(text, whole.start(), '{', '}'), at) {
                found = Some((whole.start(), component, Destructured::Value(end)));
            }
        }
    }
    found
}

/// The nearest enclosing lambda that declares `name`: destructured (`Ok`),
/// or as a parameter of its own (`Err`), with its brace.
fn lambda_binding(text: &str, at: usize, name: &str) -> Option<Result<(usize, Component, Destructured), usize>> {
    let mut end = at;
    for _ in 0..16 {
        let brace = unmatched_before(text, end, '{', '}')?;
        match brace_kind(text, brace) {
            Brace::Declaration => return None,
            Brace::Other => {}
            Brace::Lambda(call) => {
                for (slot, parameter) in parameters(&text[brace + 1..]).into_iter().enumerate() {
                    let Some(names) = parameter.strip_prefix('(').and_then(|p| p.split(')').next()) else {
                        if parameter.split(':').next().is_some_and(|p| p.trim() == name) {
                            return Some(Err(brace));
                        }
                        continue;
                    };
                    let Some(component) = component(names, name) else { continue };
                    let receiver = text[..call.start].trim_end();
                    let receiver = receiver.strip_suffix("?.").or_else(|| receiver.strip_suffix("!!.")).or_else(|| receiver.strip_suffix('.')).map(|r| r.trim_end().len());
                    let call_name = call.name.as_str();
                    let element = usize::from(call_name.ends_with("Indexed") || call_name == "mapIndexedNotNull");
                    let of = match receiver {
                        Some(end) if slot == 0 && nav::IT_SCOPE.contains(&call_name) => Destructured::Value(end),
                        Some(end) if slot == element && (nav::EACH.contains(&call_name) || matches!(call_name, "mapValues" | "mapKeys" | "associate" | "sortedWith" | "flatMapIndexed" | "mapTo" | "sumBy")) => Destructured::Element(end),
                        // Another function's lambda: its type isn't known.
                        _ => return Some(Ok((brace, Component { at: usize::MAX, written: component.written }, Destructured::Value(0)))),
                    };
                    return Some(Ok((brace, component, of)));
                }
            }
        }
        end = brace;
    }
    None
}

/// The parameters written before a lambda's `->`; none without one.
fn parameters(body: &str) -> Vec<&str> {
    let Some(arrow) = body.find("->") else { return Vec::new() };
    let head = &body[..arrow];
    if !head.chars().all(|c| is_word_char(c) || c.is_whitespace() || matches!(c, ',' | ':' | '<' | '>' | '?' | '.' | '(' | ')' | '*')) {
        return Vec::new();
    }
    split(head)
}

/// `a, b: Map<K, V>` at its top-level commas.
fn split(list: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0, 0);
    for (i, c) in list.char_indices() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(list[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    let last = list[from..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// Which of the destructured `names` (`key, value: Topic`) `name` is.
fn component(names: &str, name: &str) -> Option<Component> {
    split(names).into_iter().enumerate().find_map(|(at, n)| {
        let (n, written) = n.split_once(':').map_or((n, None), |(n, t)| (n, Some(t.trim().to_owned())));
        (n.trim() == name).then_some(Component { at, written })
    })
}

/// The `)` closing the `(` at `open`.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut quoted = false;
    for (i, c) in text[open..].char_indices() {
        match c {
            '"' => quoted = !quoted,
            '\n' => quoted = false,
            _ if quoted => {}
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether `at` is in the body of the loop whose `)` is at `close`.
fn in_loop(text: &str, close: usize, at: usize) -> bool {
    let body = close + 1 + (text[close + 1..].len() - text[close + 1..].trim_start().len());
    if at <= body {
        return true;
    }
    if text[body..].starts_with('{') { encloses(text, Some(body), at) } else { !text[body..at].contains('\n') }
}

/// Whether the block opened at `brace` (None: the file) is still open at `at`.
fn encloses(text: &str, brace: Option<usize>, at: usize) -> bool {
    let Some(brace) = brace else { return true };
    let mut end = at;
    while end > brace {
        match unmatched_before(text, end, '{', '}') {
            Some(b) if b == brace => return true,
            Some(b) => end = b,
            None => return false,
        }
    }
    false
}

/// Where the expression starting at `from` ends: at its line's end, or
/// further while a bracket is open or a `.call` follows on the next line.
fn expression_end(text: &str, from: usize) -> usize {
    let mut depth = 0i32;
    let mut quoted = false;
    for (i, c) in text[from..].char_indices() {
        match c {
            '"' => quoted = !quoted,
            '\n' => {
                quoted = false;
                let next = text[from + i..].trim_start();
                if depth == 0 && !next.starts_with('.') && !next.starts_with("?.") {
                    return from + text[from..from + i].trim_end().len();
                }
            }
            _ if quoted => {}
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' if depth == 0 => return from + text[from..from + i].trim_end().len(),
            ')' | '}' | ']' => depth -= 1,
            ';' if depth == 0 => return from + text[from..from + i].trim_end().len(),
            _ => {}
        }
    }
    text.trim_end().len().max(from)
}

/// `Map<String, Topic>?` → (`Map`, [`String`, `Topic`]): the class's simple
/// name and its arguments, without their variance.
fn parts(ty: &str) -> (&str, Vec<&str>) {
    let ty = ty.trim().trim_end_matches('?');
    let (outer, args) = match ty.split_once('<') {
        Some((outer, args)) => (outer, split(args.strip_suffix('>').unwrap_or(args))),
        None => (ty, Vec::new()),
    };
    let args = args.into_iter().map(|a| a.strip_prefix("out ").or_else(|| a.strip_prefix("in ")).unwrap_or(a).trim()).collect();
    (outer.trim().rsplit('.').next().unwrap_or(outer), args)
}

/// A type argument that says something: not `*`, nor this module's `?`
/// for one it couldn't tell.
fn known(ty: Option<&&str>) -> Option<String> {
    ty.filter(|t| !matches!(**t, "*" | "?" | "")).map(|t| (*t).to_owned())
}

/// What iterating a `ty` gives: a map's entries, a collection's elements.
fn element(ty: &str) -> Option<String> {
    match parts(ty) {
        (name, args) if is_map(name) && args.len() == 2 => Some(format!("Map.Entry<{}, {}>", args[0], args[1])),
        (name, args) if is_container(name) => known(args.first()),
        _ => None,
    }
}

/// The type of a `ty`'s `at`th component.
fn component_type(index: &ProjectIndex, ty: &str, at: usize) -> Option<String> {
    let (name, args) = parts(ty);
    match name {
        "Pair" | "Triple" | "Entry" | "MutableEntry" => known(args.get(at)),
        "IndexedValue" => if at == 0 { Some("Int".to_owned()) } else { known(args.first().filter(|_| at == 1)) },
        _ => index
            .symbols_named(name)
            .filter(|(p, _, s)| s.kind.is_type() && p.ends_with(".kt"))
            .find_map(|(p, _, _)| super::types::data_class_properties(&index.read_text(p)?, name))?
            .into_iter()
            .nth(at)?
            .ty,
    }
}

/// The type of the expression ending at `end`, as its declaration writes
/// it, or as the collection functions make it; the class's name alone when
/// that is all there is.
fn full_type(index: &ProjectIndex, text: &str, end: usize, depth: usize) -> Option<String> {
    if depth > DEPTH {
        return None;
    }
    // As the receiver of a member after it.
    let probe = format!("{}.x{}", &text[..end], &text[end..]);
    let (name, at) = qualifier(&probe, end + 1)?;
    let after = text[at + name.len()..end].trim_start();
    let call = after.starts_with(['(', '{', '<']);
    let receiver = {
        let before = text[..at].trim_end();
        before.strip_suffix("?.").or_else(|| before.strip_suffix("!!.")).or_else(|| before.strip_suffix('.')).map(|r| r.trim_end().len())
    };
    if let Some(receiver) = receiver {
        let of = || full_type(index, text, receiver, depth + 1);
        let item = || of().and_then(|t| element(&t));
        let derived = match name.as_str() {
            "entries" if !call => of().and_then(|t| element(&t)).map(|e| format!("Set<{e}>")),
            "keys" | "values" if !call => of().filter(|t| is_map(parts(t).0)).and_then(|t| known(parts(&t).1.get(usize::from(name == "values")))).map(|a| format!("Collection<{a}>")),
            "filter" | "filterNot" | "filterKeys" | "filterValues" | "toMap" | "toMutableMap" | "toSortedMap" | "plus" | "minus" | "onEach" | "orEmpty" if call => {
                of().filter(|t| is_map(parts(t).0) || name == "orEmpty").or_else(|| item().map(|e| format!("List<{e}>")))
            }
            // A map's are pairs.
            "toList" if call => of().and_then(|t| if is_map(parts(&t).0) { Some(format!("List<Pair<{}>>", parts(&t).1.join(", "))) } else { element(&t).map(|e| format!("List<{e}>")) }),
            _ if call && nav::SAME_ELEMENTS.contains(&name.as_str()) => item().map(|e| format!("List<{e}>")),
            _ if call && nav::ELEMENT.contains(&name.as_str()) => item(),
            "withIndex" if call => item().map(|e| format!("Iterable<IndexedValue<{e}>>")),
            "partition" if call => item().map(|e| format!("Pair<List<{e}>, List<{e}>>")),
            "chunked" | "windowed" if call && !after.contains('{') => item().map(|e| format!("List<List<{e}>>")),
            "zipWithNext" if call && !after.contains('{') => item().map(|e| format!("List<Pair<{e}, {e}>>")),
            "groupBy" if call && !after.starts_with('(') => item().map(|e| format!("Map<?, List<{e}>>")),
            "associateBy" if call && !after.starts_with('(') => item().map(|e| format!("Map<?, {e}>")),
            "associateWith" if call => item().map(|e| format!("Map<{e}, ?>")),
            // The other list's elements, when it's a plain expression.
            "zip" if call && !after.contains('{') => item().map(|e| {
                let other = after.rfind(')').and_then(|i| full_type(index, text, at + name.len() + text[at + name.len()..end].find('(')? + i, depth + 1)).and_then(|t| element(&t));
                format!("List<Pair<{e}, {}>>", other.as_deref().unwrap_or("?"))
            }),
            _ => None,
        };
        if derived.is_some() {
            return derived;
        }
    } else {
        if !call {
            if let Some(ty) = variable_type(index, text, at, &name, depth + 1) {
                return ty;
            }
        }
        if let Some(ty) = built(text, at, &name) {
            return Some(ty);
        }
        if let Some(ty) = written_type(text, &name) {
            return Some(ty);
        }
        // `val byId = topics.associateBy { … }`: its initializer's.
        if !call
            && let Some(re) = cached_regex(&format!(r"\b(?:val|var)\s+{}\s*=\s*", regex::escape(&name)))
            && let Some(m) = re.find_iter(&text[..at]).last()
        {
            let ty = full_type(index, text, expression_end(text, m.end()), depth + 1);
            if ty.is_some() {
                return ty;
            }
        }
    }
    // A member of another receiver, or this class's own.
    if let Some(receiver) = receiver
        && let Some(owner) = full_type(index, text, receiver, depth + 1)
    {
        let owner = parts(&owner).0;
        for (p, _, s) in index.symbols_named(&name) {
            if owned_by(s.container.as_deref(), owner) {
                let line = index.read_text(p).and_then(|t| t.lines().nth(s.line as usize).map(str::to_owned));
                if let Some(ty) = line.and_then(|l| written_type(&l, &name)) {
                    return Some(ty);
                }
            }
        }
    }
    nav::member_receivers(index, Lang::Kotlin, &probe, end + 1)?.into_iter().next()
}

/// `mapOf<String, Topic>()`, `listOf(Topic())`: what the builder at `at` makes.
fn built(text: &str, at: usize, name: &str) -> Option<String> {
    let outer = match name {
        "mapOf" | "mutableMapOf" | "hashMapOf" | "linkedMapOf" | "sortedMapOf" => "Map",
        "listOf" | "mutableListOf" | "arrayListOf" | "listOfNotNull" => "List",
        "setOf" | "mutableSetOf" | "hashSetOf" | "linkedSetOf" => "Set",
        "sequenceOf" => "Sequence",
        "arrayOf" => "Array",
        "Pair" | "Triple" => name,
        _ => return None,
    };
    let after = &text[at + name.len()..];
    if after.starts_with('<') {
        return type_at(&format!("{outer}{after}"));
    }
    let re = cached_regex(r"^\(\s*([A-Z]\w*)\s*\(")?;
    re.captures(after).filter(|_| !matches!(outer, "Map" | "Pair" | "Triple")).map(|c| format!("{outer}<{}>", &c[1]))
}

/// The type written for `name`: `name: Map<K, V>`, `fun name(…): Pair<A, B>`.
fn written_type(text: &str, name: &str) -> Option<String> {
    let lines = lines_mentioning(text, name);
    let name = regex::escape(name);
    for pattern in [format!(r"\b{name}\s*:\s*"), format!(r"\bfun\b.*\b{name}\s*\(.*\)\s*:\s*")] {
        let re = cached_regex(&pattern)?;
        if let Some(ty) = lines.iter().find_map(|l| re.find_iter(l).find_map(|m| type_at(&l[m.end()..]))) {
            return Some(ty);
        }
    }
    None
}

/// The type `text` starts with: `Map<String, Topic>? = …` → `Map<String, Topic>?`.
fn type_at(text: &str) -> Option<String> {
    if !text.starts_with(|c: char| c.is_uppercase() || c.is_lowercase()) {
        return None;
    }
    let mut depth = 0;
    let mut end = text.len();
    for (i, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            _ if is_word_char(c) || matches!(c, '.' | '?') => {}
            _ => {
                end = i;
                break;
            }
        }
    }
    let ty = &text[..end];
    let class = parts(ty).0;
    (depth == 0 && class.starts_with(|c: char| c.is_uppercase())).then(|| ty.to_owned())
}

/// The class a type names, for its members: `List<Topic>?` → `List`.
pub(super) fn class_name(ty: &str) -> String {
    let ty = ty.split('<').next().unwrap_or(ty);
    ty.trim().trim_end_matches('?').to_owned()
}

/// What iterating the destructured variable `name` at `at` gives, as a
/// class's name: `Some(None)` when it is one, but not such a collection.
pub(super) fn variable_element(index: &ProjectIndex, text: &str, at: usize, name: &str, depth: usize) -> Option<Option<String>> {
    Some(variable_type(index, text, at, name, depth)?.and_then(|ty| element(&ty)).map(|e| class_name(&e)))
}

/// What iterating the expression whose member is at `start` gives, where
/// only its type arguments tell: `topicsById.values.first()`.
pub(super) fn receiver_element(index: &ProjectIndex, text: &str, start: usize, depth: usize) -> Option<String> {
    let before = text[..start].trim_end();
    let before = before.strip_suffix("?.").or_else(|| before.strip_suffix("!!.")).or_else(|| before.strip_suffix('.'))?;
    full_type(index, text, before.trim_end().len(), depth + 1).and_then(|t| element(&t)).map(|e| class_name(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::type_info;

    const MODEL: &str = "data class Topic(\n    private val key: Int,\n    val id: String,\n    val related: List<Topic>,\n)\nclass Store {\n    val byId: Map<String, Topic> = emptyMap()\n    val groups: Map<String, List<Topic>> = emptyMap()\n    fun load(): Pair<Topic, List<String>> = TODO()\n}\n";

    /// The type of the variable before the `|`.
    fn typed(body: &str) -> Option<String> {
        let (dir, index) = super::super::nav::tests::project(&[("Topic.kt", MODEL)]);
        let text = format!("fun f(store: Store, topics: List<Topic>, scores: Map<Topic, Int>?) {{\n{body}\n}}\n");
        let at = text.find('|').unwrap();
        let text = text.replacen('|', "", 1);
        let found = type_info::receiver_type(&index, Lang::Kotlin, &text, at, "");
        std::fs::remove_dir_all(&dir).ok();
        found
    }

    #[test]
    fn a_loop_destructures_what_it_iterates() {
        assert_eq!(typed("    for ((id, topic) in store.byId) {\n        topic|\n    }").as_deref(), Some("Topic"));
        assert_eq!(typed("    for ((id, topic) in store.byId) {\n        id|\n    }").as_deref(), Some("String"));
        assert_eq!(typed("    for ((topic, n) in scores.orEmpty()) topic|").as_deref(), Some("Topic"));
        assert_eq!(typed("    for ((i, topic) in topics.withIndex()) {\n        topic|\n    }").as_deref(), Some("Topic"));
        assert_eq!(typed("    for ((_, items) in store.groups) {\n        items|\n    }").as_deref(), Some("List<Topic>"));
        assert_eq!(typed("    for ((key, id, related) in topics) {\n        related|\n    }").as_deref(), Some("List<Topic>"), "a private property counts");
        assert_eq!(typed("    for ((a, b) in topics.zip(store.byId.keys)) {\n        b|\n    }").as_deref(), Some("String"));
    }

    #[test]
    fn a_lambda_destructures_its_parameter() {
        assert_eq!(typed("    store.byId.forEach { (id, topic) -> topic| }").as_deref(), Some("Topic"));
        assert_eq!(typed("    store.byId.mapValues { (_, topic) -> topic| }").as_deref(), Some("Topic"));
        assert_eq!(typed("    topics.groupBy { it.id }.map { (id, items) -> items| }").as_deref(), Some("List<Topic>"));
        assert_eq!(typed("    topics.groupBy { it.id }.map { (id, items) -> id| }"), None, "the lambda's result");
        assert_eq!(typed("    store.load().let { (topic, names) -> names| }").as_deref(), Some("List<String>"));
        assert_eq!(typed("    topics.forEachIndexed { i, (_, id) -> id| }").as_deref(), Some("String"));
        assert_eq!(typed("    other { (topic, n) -> topic| }"), None);
    }

    #[test]
    fn a_val_destructures_its_initializer() {
        assert_eq!(typed("    val (first, rest) = topics.partition { it.id != \"\" }\n    rest|").as_deref(), Some("List<Topic>"));
        assert_eq!(typed("    val (topic, names) = store.load()\n    topic|").as_deref(), Some("Topic"));
        assert_eq!(typed("    val byId = topics\n        .associateBy { it.id }\n    for ((id, topic) in byId) {\n        topic|\n    }").as_deref(), Some("Topic"));
        assert_eq!(typed("    val (a: Topic, b) = other()\n    a|").as_deref(), Some("Topic"));
        // Out of scope, and hidden by a parameter of the same name.
        assert_eq!(typed("    if (x) {\n        val (topics, n) = store.load()\n    }\n    topics|").as_deref(), Some("List"));
        assert_eq!(typed("    val (topic, n) = store.load()\n    store.byId.keys.forEach { topic: Store -> topic| }").as_deref(), Some("Store"));
    }

    #[test]
    fn quick_doc_types_a_destructured_val() {
        let (dir, index) = super::super::nav::tests::project(&[("Topic.kt", MODEL)]);
        for tail in ["\n    println(rest)\n}\n", "\n}\n"] {
            let text = format!("fun f(topics: List<Topic>) {{\n    val (first, rest) = topics.partition {{ it.id.isEmpty() }}{tail}");
            let receiver = |at: usize, name: &str| type_info::receiver_type(&index, Lang::Kotlin, &text, at, name);
            let shown = type_info::kotlin_local_definition(&text, text.find("rest").unwrap(), &|_| Vec::new(), &receiver, &|_| None);
            assert_eq!(shown.as_deref(), Some("local val rest: List<Topic>"));
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn elements_of_maps_and_destructured_lists() {
        assert_eq!(typed("    store.byId.values.forEach { it| }").as_deref(), Some("Topic"));
        assert_eq!(typed("    for ((_, items) in store.groups) {\n        for (item in items) {\n            item|\n        }\n    }").as_deref(), Some("Topic"));
        assert_eq!(typed("    store.groups.forEach { (_, items) -> items.first()| }").as_deref(), Some("Topic"));
    }

    #[test]
    fn reads_types_and_expressions() {
        assert_eq!(type_at("Map<String, List<Topic>>? = x").as_deref(), Some("Map<String, List<Topic>>?"));
        assert_eq!(type_at("Topic) {").as_deref(), Some("Topic"));
        assert_eq!(type_at("1"), None);
        assert_eq!(parts("kotlin.collections.Map<out K, Pair<A, B>>?"), ("Map", vec!["K", "Pair<A, B>"]));
        let text = "a\n    .b { x }\nc";
        assert_eq!(&text[..expression_end(text, 0)], "a\n    .b { x }");
    }
}
