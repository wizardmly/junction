//! The types of Kotlin's destructured variables, by the text: `for ((key,
//! value) in map)`, `{ (a, b) -> … }`, `val (a, b) = …`. Each name is a
//! component of what is destructured: a map entry's key and value, a
//! pair's or triple's parts, a data class's constructor properties. Unlike
//! [`nav`]'s receivers, which need a class name only, this keeps the
//! type arguments (`Map<String, List<Topic>>`).

use super::kotlin_signature::{closing, expression_end, parts, split};
use super::kotlin_types::{DEPTH, class_name, element, full_type, known, substitute};
use super::nav::{self, Brace, brace_kind, cached_regex, is_word_char, unmatched_before};
use super::store::ProjectIndex;
use super::{data_class, file_facts, nested_types};

/// The type of the destructured variable `name` in scope at `at`, with its
/// type arguments: `Some(None)` when it is one but its type can't be told
/// (nothing else of that name is meant), `None` when it isn't one.
pub(super) fn variable_type(index: &ProjectIndex, text: &str, at: usize, name: &str, depth: usize) -> Option<Option<String>> {
    // Most files destructure nothing: no need to look around.
    let destructures = ["for ((", "for((", "val (", "var (", "{ (", ") ->"].iter().any(|d| file_facts::contains(text, d));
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
    if file_facts::contains(text, "for ((") || file_facts::contains(text, "for((") {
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
    if file_facts::contains(text, "val (") || file_facts::contains(text, "var (") {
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
                    let receiver = &text[..nav::code_before(text, call.start)];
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
pub(super) fn parameters(body: &str) -> Vec<&str> {
    let Some(arrow) = body.find("->") else { return Vec::new() };
    let head = &body[..arrow];
    if !head.chars().all(|c| is_word_char(c) || c.is_whitespace() || matches!(c, ',' | ':' | '<' | '>' | '?' | '.' | '(' | ')' | '*')) {
        return Vec::new();
    }
    split(head)
}

/// Which of the destructured `names` (`key, value: Topic`) `name` is.
fn component(names: &str, name: &str) -> Option<Component> {
    split(names).into_iter().enumerate().find_map(|(at, n)| {
        let (n, written) = n.split_once(':').map_or((n, None), |(n, t)| (n, Some(t.trim().to_owned())));
        (n.trim() == name).then_some(Component { at, written })
    })
}

/// Whether `at` is in the body of the loop whose `)` is at `close`.
pub(super) fn in_loop(text: &str, close: usize, at: usize) -> bool {
    let body = close + 1 + (text[close + 1..].len() - text[close + 1..].trim_start().len());
    if at <= body {
        return true;
    }
    if text[body..].starts_with('{') { encloses(text, Some(body), at) } else { !text[body..at].contains('\n') }
}

/// Whether the block opened at `brace` (None: the file) is still open at `at`.
pub(super) fn encloses(text: &str, brace: Option<usize>, at: usize) -> bool {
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

/// The type of a `ty`'s `at`th component.
fn component_type(index: &ProjectIndex, ty: &str, at: usize) -> Option<String> {
    let args = parts(ty).1;
    match nested_types::well_known(ty) {
        "Pair" | "Triple" | "Entry" | "MutableEntry" => known(args.get(at)),
        "IndexedValue" => if at == 0 { Some("Int".to_owned()) } else { known(args.first().filter(|_| at == 1)) },
        _ => {
            let class = data_class::of(index, &class_name(ty))?;
            let bound = class.type_params.iter().cloned().zip(args.into_iter().map(str::to_owned)).collect();
            substitute(&class.params.into_iter().nth(at)?.1, &class.type_params, &bound)
        }
    }
}

/// What iterating the destructured variable `name` at `at` gives, as a
/// class's name: `Some(None)` when it is one, but not such a collection.
pub(super) fn variable_element(index: &ProjectIndex, text: &str, at: usize, name: &str, depth: usize) -> Option<Option<String>> {
    Some(variable_type(index, text, at, name, depth)?.and_then(|ty| element(&ty)).map(|e| class_name(&e)))
}

/// What iterating the expression whose member is at `start` gives, where
/// only its type arguments tell: `topicsById.values.first()`.
pub(super) fn receiver_element(index: &ProjectIndex, text: &str, start: usize, depth: usize) -> Option<String> {
    let before = &text[..nav::code_before(text, start)];
    let before = before.strip_suffix("?.").or_else(|| before.strip_suffix("!!.")).or_else(|| before.strip_suffix('.'))?;
    full_type(index, text, nav::code_before(text, before.len()), depth + 1).and_then(|t| element(&t)).map(|e| class_name(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::lang::Lang;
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
        assert_eq!(typed("    topics.groupBy { it.id }.map { (id, items) -> id| }").as_deref(), Some("String"), "the lambda's result");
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
        assert_eq!(typed("    if (x) {\n        val (topics, n) = store.load()\n    }\n    topics|").as_deref(), Some("List<Topic>"));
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
}
