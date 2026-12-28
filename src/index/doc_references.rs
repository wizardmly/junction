//! The names a KDoc or Javadoc comment refers to declarations by, as
//! IntelliJ's references there: KDoc's `[name]`, `[a.b]` and what a tag is
//! about (`@param name`, `@see A`), Javadoc's `@param name`, `@param <T>`,
//! `@see` and `{@link A#b}`. Go to Declaration, Find Usages, Rename and the
//! highlighting at the caret take them for uses.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::extract_method::children;
use super::lang::Lang;
use super::{file_facts, java_syntax, kotlin_syntax, symbols, type_parameters};

/// A name in a doc comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocName {
    pub range: Range<usize>,
    /// What a `@param` is about: a parameter, not anything else.
    pub param: bool,
    /// Alone or first in what it is written in: `a` of `[a.b]`.
    pub first: bool,
    /// And last: `[a]`.
    pub alone: bool,
}

/// The names in the comment at `comment` of `text`, when it is a doc comment.
pub(super) fn names(lang: Lang, text: &str, comment: &Range<usize>) -> Vec<DocName> {
    let source = &text[comment.clone()];
    if !source.starts_with("/**") || !source.contains(['@', '[']) {
        return Vec::new();
    }
    let written = match lang {
        Lang::Kotlin => kotlin_syntax::doc_names(source),
        Lang::Java => java_syntax::doc_names(source),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for (range, param, begins) in written {
        let whole = &source[range.clone()];
        let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let mut at = 0;
        let mut parts: Vec<Range<usize>> = Vec::new();
        while let Some(from) = whole[at..].find(is_name).map(|i| at + i) {
            at = whole[from..].find(|c| !is_name(c)).map_or(whole.len(), |i| from + i);
            parts.push(from..at);
            // `[text][name]`, `[a.b` and what follows it.
            if !whole[at..].starts_with('.') {
                break;
            }
        }
        let count = parts.len();
        let start = comment.start + range.start;
        out.extend(parts.into_iter().enumerate().map(|(i, part)| DocName { range: start + part.start..start + part.end, param, first: i == 0 && begins, alone: count == 1 && begins }));
    }
    out
}

/// The comment of `comments` (in order) that `at` is in.
fn comment_at(comments: &[Range<usize>], at: usize) -> Option<&Range<usize>> {
    comments.get(comments.partition_point(|c| c.end <= at)).filter(|c| c.start <= at)
}

/// The name at `at` that a doc comment refers to something by; `comments`
/// are the comments and strings of `text`.
pub fn at(lang: Lang, text: &str, comments: &[Range<usize>], at: usize) -> Option<DocName> {
    names(lang, text, comment_at(comments, at)?).into_iter().find(|n| n.range.start <= at && at <= n.range.end)
}

/// Whether the name at `at` is one.
pub fn is_at(lang: Lang, text: &str, at: usize) -> bool {
    matches!(lang, Lang::Java | Lang::Kotlin) && self::at(lang, text, file_facts::of(lang, text).prose(), at).is_some()
}

/// All of them.
#[cfg(test)]
pub fn all(lang: Lang, text: &str, comments: &[Range<usize>]) -> Vec<DocName> {
    comments.iter().flat_map(|c| names(lang, text, c)).collect()
}

/// What the comment is about: the declaration after it.
pub(super) fn documented<'t>(tree: &'t Tree, text: &str, comment: &Range<usize>) -> Option<Node<'t>> {
    let mut start = comment.end;
    loop {
        start += text[start..].find(|c: char| !c.is_whitespace())?;
        let rest = &text[start..];
        start += match rest.get(..2) {
            Some("//") => rest.find('\n')?,
            Some("/*") => rest.find("*/")? + 2,
            _ => break,
        };
    }
    let first = tree.root_node().node_at(start, start)?;
    std::iter::successors(Some(first), |n| n.parent()).take_while(|n| n.start_byte() == start && n.parent().is_some()).filter(|n| is_declaration(n.kind())).last()
}

/// Where the declaration that the comment is about is named.
pub(super) fn name_of_documented(tree: &Tree, text: &str, comment: &Range<usize>) -> Option<usize> {
    fn name(declaration: Node) -> Option<Node> {
        let parts = children(declaration);
        let named = parts.iter().find(|c| matches!(c.kind(), "simple_identifier" | "identifier"));
        // `val a: B`, `int a, b;`; Kotlin's classes.
        let within = || parts.iter().find(|c| matches!(c.kind(), "variable_declaration" | "variable_declarator")).and_then(|c| name(*c));
        named.copied().or_else(within).or_else(|| parts.iter().find(|c| c.kind() == "type_identifier").copied())
    }
    name(documented(tree, text, comment)?).map(|n| n.start_byte())
}

fn is_declaration(kind: &str) -> bool {
    kind.ends_with("_declaration") && kind != "variable_declaration" && kind != "import_declaration" || matches!(kind, "secondary_constructor" | "type_alias" | "companion_object" | "enum_entry" | "enum_constant")
}

/// The parameters of the declaration, each with where it is named.
pub(super) fn parameters<'t>(declaration: Node<'t>) -> Vec<(Node<'t>, Node<'t>)> {
    let lists = children(declaration).into_iter().filter(|c| matches!(c.kind(), "function_value_parameters" | "primary_constructor" | "formal_parameters"));
    let named = |parameter: Node<'t>| {
        let parts = children(parameter);
        // `int... all`: in a declarator.
        let name = parts.iter().rev().find(|c| matches!(c.kind(), "identifier" | "variable_declarator")).or_else(|| parts.iter().find(|c| c.kind() == "simple_identifier"))?;
        let name = children(*name).into_iter().next().unwrap_or(*name);
        Some((parameter, name))
    };
    lists.flat_map(children).filter(|p| matches!(p.kind(), "parameter" | "class_parameter" | "formal_parameter" | "spread_parameter")).filter_map(named).collect()
}

/// Where the parameter `word` of the declaration is named.
fn parameter(declaration: Node, word: &str, text: &str) -> Option<usize> {
    parameters(declaration).into_iter().find(|(_, name)| &text[name.byte_range()] == word).map(|(_, name)| name.start_byte())
}

/// Where the parameter or type parameter that the doc comment's `name`
/// means is declared. Those of what the comment is about go first; of
/// the declarations around it a link sees the type parameters.
pub(super) fn local(lang: Lang, tree: &Tree, text: &str, comment: &Range<usize>, name: &DocName) -> Option<usize> {
    if !name.alone || lang == Lang::Java && !name.param {
        return None;
    }
    let word = &text[name.range.clone()];
    let declaration = documented(tree, text, comment)?;
    let bracketed = text[..name.range.start].ends_with('<');
    if lang == Lang::Kotlin || !bracketed {
        if let Some(found) = parameter(declaration, word, text) {
            return Some(found);
        }
        if lang == Lang::Java {
            return None;
        }
    }
    let (declared, around) = type_parameters::declaration(lang, declaration, word, text)?;
    (!name.param || around.first()? == &declaration).then(|| declared.start_byte())
}

/// Where doc comments of `text` name the parameter or type parameter `word`
/// declared at `declared`.
pub fn uses_of_local(lang: Lang, text: &str, word: &str, declared: usize) -> Vec<usize> {
    let facts = file_facts::of(lang, text);
    let comments = facts.prose().iter().filter(|c| text[(*c).clone()].starts_with("/**") && text[(*c).clone()].contains(word));
    let mut out = Vec::new();
    if !matches!(lang, Lang::Java | Lang::Kotlin) || comments.clone().next().is_none() {
        return out;
    }
    let Some(tree) = symbols::parse(lang, text) else { return out };
    for comment in comments {
        let named = names(lang, text, comment).into_iter().filter(|n| &text[n.range.clone()] == word);
        out.extend(named.filter(|n| local(lang, &tree, text, comment, n) == Some(declared)).map(|n| n.range.start));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::nav;
    use super::*;

    /// The names `text`'s comments have, each with the line of the
    /// parameter it means.
    fn found(lang: Lang, text: &str) -> Vec<(&str, Option<usize>)> {
        let tree = symbols::parse(lang, text).unwrap();
        let comments = nav::comments_and_strings(text, lang);
        let line = |at: usize| text[..at].matches('\n').count();
        let all = comments.iter().flat_map(|c| names(lang, text, c).into_iter().map(move |n| (c, n)));
        all.map(|(c, n)| (&text[n.range.clone()], local(lang, &tree, text, c, &n).map(line))).collect()
    }

    #[test]
    fn kdoc() {
        let text = "/**\n * A [Box] of [Item]s, see [first] and [text][all], not `[all]`.\n *\n * @param Item what\n * @param first the first\n * @see a.Other\n */\n@Keep\nclass Box<Item>(\n    val first: Item,\n    all: Int,\n) {\n    /** [Item] of [key], [first]. @param key\n     * @param Item no */\n    fun <Key> of(key: Key) {}\n}\n// [first]\n";
        assert_eq!(
            found(Lang::Kotlin, text),
            [("Box", None), ("Item", Some(8)), ("first", Some(9)), ("all", Some(10)), ("Item", Some(8)), ("first", Some(9)), ("a", None), ("Other", None), ("Item", Some(8)), ("key", Some(14)), ("first", None), ("Item", None)]
        );
    }

    #[test]
    fn javadoc() {
        let text = "/**\n * {@link Box#of(Item) of} or {@code x}.\n * @param <T> what\n * @param T no\n */\npublic record Box<T>(T item) {\n    /** @param rest all\n     *  @param key {@link key}\n     *  @throws IOException no */\n    static void of(int key, T... rest) {}\n}\n";
        assert_eq!(found(Lang::Java, text), [("Box", None), ("of", None), ("Item", None), ("T", Some(5)), ("T", None), ("rest", Some(9)), ("key", Some(9)), ("key", None), ("IOException", None)]);
    }

    #[test]
    fn uses() {
        let text = "/** @param a one, [a] */\nfun f(a: Int) {}\n\n/** [a] */\nfun g(a: Int) {}\n";
        let of = |declared: &str| uses_of_local(Lang::Kotlin, text, "a", text.find(declared).unwrap() + 2);
        assert_eq!(of("f(a"), [11, 19]);
        assert_eq!(of("g(a"), [48]);
    }
}
