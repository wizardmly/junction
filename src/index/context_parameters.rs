//! What Kotlin has and the grammar doesn't: context parameters
//! (`context(session: Session) fun f()`), context receivers in a function
//! type (`context(S) () -> Unit`) and explicit backing fields (`field =
//! MutableStateFlow(0)`). They are blanked out before a file is parsed;
//! the context parameters are found again here, as parameters.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::kotlin_signature::closing;
use super::lang::Lang;
use super::nav::is_word_char;
use super::symbols;

/// `name: Type` in a `context(…)`.
pub(super) struct ContextParameter {
    pub name: Range<usize>,
    pub ty: String,
    /// After the `)`.
    end: usize,
}

/// What can come between a `context(…)` and the name of what it is on.
const DECLARES: &[&str] = &[
    "fun", "val", "var", "class", "interface", "object", "constructor", "typealias", "private", "public", "internal", "protected", "override", "open", "abstract", "final", "suspend", "inline", "operator", "infix", "tailrec", "external", "actual",
    "expect", "const", "lateinit", "data", "sealed", "enum", "annotation", "value", "inner", "context",
];

fn word_at(text: &str, at: usize) -> &str {
    &text[at..at + text[at..].find(|c| !is_word_char(c)).unwrap_or(text.len() - at)]
}

/// Past the space, comments and annotations at `at`.
fn after_annotations(text: &str, mut at: usize) -> usize {
    loop {
        at += text[at..].len() - text[at..].trim_start().len();
        let rest = &text[at..];
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            at += rest.find("*/").map_or(rest.len(), |i| i + 2);
        } else if rest.starts_with('@') {
            at += 1 + rest[1..].find(|c| !is_word_char(c) && !matches!(c, '.' | ':')).unwrap_or(rest.len() - 1);
            if text[at..].starts_with('(') {
                at = closing(text, at).map_or(text.len(), |i| i + 1);
            }
        } else {
            return at;
        }
    }
}

/// The `(` at `at`, after any blanks.
fn open_after(text: &str, at: usize) -> Option<usize> {
    let rest = text[at..].trim_start_matches([' ', '\t']);
    rest.starts_with('(').then_some(text.len() - rest.len())
}

/// The `context(…)`s of `text`: on declarations, else in types.
fn lists(text: &str, on_declarations: bool) -> impl Iterator<Item = Range<usize>> + '_ {
    text.match_indices("context").filter_map(move |(at, word)| {
        let before = &text[..at];
        let open = open_after(text, at + word.len()).filter(|_| !before.ends_with(is_word_char))?;
        let end = closing(text, open)? + 1;
        let is_type = before.trim_end().ends_with([':', ',', '<', '(', '=']) || before.trim_end().ends_with("->");
        let found = if on_declarations {
            !is_type && !text[open + 1..end - 1].trim().is_empty() && DECLARES.contains(&word_at(text, after_annotations(text, end)))
        } else {
            // `context(A) (B) -> C`, `context(A) B.() -> C`; not a call's arguments.
            let after = after_annotations(text, end);
            let receiver = after + text[after..].find(|c| !is_word_char(c) && !matches!(c, '.' | '<' | '>' | '?')).unwrap_or(0);
            is_type && text[receiver..].starts_with('(') && closing(text, receiver).is_some_and(|close| text[close + 1..].trim_start().starts_with("->"))
        };
        found.then_some(at..end)
    })
}

/// Explicit backing fields' names, with their types: `val state:
/// StateFlow<Int>` and on the next line `field = MutableStateFlow(0)`,
/// which reads as the property's value without them.
fn fields(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    text.match_indices("field").filter_map(|(at, word)| {
        let after = &text[at + word.len()..];
        let equals = match after.trim_start_matches([' ', '\t']) {
            rest if rest.starts_with('=') && !rest.starts_with("==") => text.len() - rest.len(),
            rest if rest.starts_with(':') && !rest.starts_with("::") => {
                let line = rest.find('\n').unwrap_or(rest.len());
                text.len() - rest.len() + rest[..line].find(" =")? + 1
            }
            _ => return None,
        };
        // Not in a setter: what is before it is a property with its type.
        let before = text[..at].trim_end();
        let line = &before[before.rfind('\n').map_or(0, |i| i + 1)..];
        let declared = line.split(|c| !is_word_char(c)).any(|w| matches!(w, "val" | "var"));
        let typed = line.contains(':') && !line.contains('=') && line.ends_with(|c| is_word_char(c) || matches!(c, '>' | '?' | ')'));
        (declared && typed && text[before.len()..at].contains(char::is_whitespace)).then_some(at..equals)
    })
}

/// What the grammar can't read in `text`.
pub(super) fn unread(text: &str) -> Vec<Range<usize>> {
    lists(text, true).chain(lists(text, false)).chain(fields(text)).collect()
}

fn parameters(text: &str) -> Vec<ContextParameter> {
    let mut out = Vec::new();
    for list in lists(text, true) {
        let Some(open) = open_after(text, list.start + "context".len()) else { continue };
        let inner = open + 1..list.end - 1;
        let (mut from, mut depth) = (inner.start, 0);
        for (i, c) in text[inner.clone()].char_indices().chain([(inner.len(), ',')]) {
            match c {
                '(' | '<' => depth += 1,
                ')' => depth -= 1,
                '>' if !text[..inner.start + i].ends_with('-') => depth -= 1,
                ',' if depth == 0 || i == inner.len() => {
                    let one = from..inner.start + i;
                    from = one.end + 1;
                    let start = after_annotations(&text[..one.end], one.start);
                    let name = start..start + word_at(text, start).len();
                    let Some(ty) = text[name.end..one.end].trim_start().strip_prefix(':') else { continue };
                    if !name.is_empty() && &text[name.clone()] != "_" {
                        out.push(ContextParameter { name, ty: ty.split_whitespace().collect::<Vec<_>>().join(" "), end: list.end });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Whether `text` can have any.
pub(super) fn mentioned(text: &str) -> bool {
    text.match_indices("context").any(|(at, word)| open_after(text, at + word.len()).is_some())
}

/// The context parameters of `text`, parsed as `tree`, each with the
/// declaration that sees it.
pub(super) fn declared<'t>(tree: &'t Tree, text: &str) -> Vec<(ContextParameter, Node<'t>)> {
    let on = |parameter: &ContextParameter| {
        let at = skip_lists(text, parameter.end);
        let first = tree.root_node().node_at(at, at + 1)?;
        std::iter::successors(Some(first), |n| n.parent()).find(|n| n.start_byte() <= at && (n.kind().ends_with("_declaration") || n.kind() == "secondary_constructor") && n.kind() != "variable_declaration")
    };
    parameters(text).into_iter().filter_map(|p| on(&p).map(|node| (p, node))).collect()
}

/// Whether `at` sees the context parameter declared at `name`.
pub(super) fn sees(text: &str, name: usize, at: usize) -> bool {
    let Some(tree) = symbols::parse(Lang::Kotlin, text) else { return false };
    declared(&tree, text).iter().any(|(p, on)| p.name.start == name && on.start_byte() <= at && at <= on.end_byte())
}

/// Where the name `field` ends that is a line of its own at `at`, after the
/// property declared at `property` and its type.
pub(super) fn backing_field(text: &str, property: usize, at: usize) -> Option<usize> {
    let start = at + text[at..].len() - text[at..].trim_start().len();
    text[start..].starts_with("field").then(|| {
        let line = text[..property].rfind('\n').map_or(0, |i| i + 1);
        let found = fields(&text[line..]).next().filter(|f| line + f.start == start);
        found.map(|_| start + "field".len())
    })?
}

/// Past the annotations and further lists at `at`.
fn skip_lists(text: &str, at: usize) -> usize {
    let at = after_annotations(text, at);
    match text[at..].strip_prefix("context").and_then(|rest| open_after(text, text.len() - rest.len())).and_then(|open| closing(text, open)) {
        Some(close) => skip_lists(text, close + 1),
        None => at,
    }
}

/// Where `of` is used in its declaration: `idents` are the names spelled
/// like it, and `hidden` tells those that mean something nearer.
pub(super) fn uses(of: &(ContextParameter, Node), idents: &[Node], hidden: impl Fn(Node, usize) -> bool) -> Vec<usize> {
    let (_, on) = of;
    let seen = |n: &&Node| on.start_byte() <= n.start_byte() && n.end_byte() <= on.end_byte() && !hidden(**n, on.end_byte() - on.start_byte());
    idents.iter().filter(seen).map(|n| n.start_byte()).collect()
}

#[cfg(test)]
mod tests {
    use super::super::locals;
    use super::*;

    fn names(text: &str) -> Vec<String> {
        symbols::extract(Lang::Kotlin, text).into_iter().map(|s| format!("{}:{}", s.name, s.line)).collect()
    }

    #[test]
    fn declarations_with_contexts_are_read() {
        let text = "/** x */\ncontext(_: S, t: T) fun f() {}\n\n@A(\")\")\ncontext(s: S)\n@B\nprivate val T.p: Int get() = s.h\n\nfun g(action: context(S) () -> Int, b: context(S, T) R.(Int) -> Int) {}\nfun h() { context(1); context(a) (b) }\n";
        assert_eq!(names(text), ["f:1", "p:6", "g:8", "h:9"]);
        assert!(!symbols::parse(Lang::Kotlin, text).unwrap().root_node().has_error());
        assert_eq!(unread(text).len(), 4);
    }

    #[test]
    fn backing_fields_are_values() {
        let text = "class M {\n    val a: StateFlow<Int>\n        field = MutableStateFlow(0)\n    val b: List<Int>\n        field: MutableList<Int> = mutableListOf()\n    var c: Int = 0\n        set(value) {\n            field = value\n        }\n    val field = 1\n    fun f() { field = 2 }\n}\n";
        assert_eq!(names(text), ["M:0", "a:1", "b:3", "c:5", "field:9", "f:10"]);
        assert_eq!(unread(text).iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), ["field ", "field: MutableList<Int> "]);
        assert!(!symbols::parse(Lang::Kotlin, text).unwrap().root_node().has_error());
    }

    #[test]
    fn context_parameters_are_parameters() {
        let text = "context(session: Session, _: Log)\ncontext (other: Map<A, B>)\nprivate fun f(x: Int) = session.g(x) + run { \"$session\" } + a.session + g(session = other)\n\nfun g(session: Int) = session\n\ncontext(s: S)\nfun h(list: List<S>) = s + list.map { s -> s }\n";
        let at = |word: &str| text.find(word).unwrap();
        let session = locals::resolve(Lang::Kotlin, text, at("session.g")).unwrap();
        assert_eq!((session.decl, session.on_decl, session.member), (at("session: S"), false, false));
        assert_eq!(session.uses, [at("session.g"), at("$session") + 1]);
        assert!(locals::resolve(Lang::Kotlin, text, at("session: S")).unwrap().on_decl);
        assert_eq!(locals::resolve(Lang::Kotlin, text, at("other)")).unwrap().decl, at("other: Map"));
        assert_eq!(locals::resolve(Lang::Kotlin, text, at("s + ")).unwrap().uses, [at("s + ")]);
        assert_eq!(locals::resolve(Lang::Kotlin, text, at("s }")).unwrap().decl, at("s -> s"));
        let seen = locals::visible(Lang::Kotlin, text, at("g(x)"));
        assert_eq!(seen.iter().map(|v| (v.name.as_str(), v.param, v.ty.as_deref())).collect::<Vec<_>>(), [("x", true, Some("Int")), ("session", true, Some("Session")), ("other", true, Some("Map<A, B>"))]);
    }
}
