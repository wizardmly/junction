//! The postfix templates that apply before a cursor, by what the index
//! knows of the expression's type (`domain::postfix_templates`): the
//! completion popup and the editor's Tab ask alike.

use super::kotlin_types;
use super::lang::Lang;
use super::store::ProjectIndex;
use super::types;
use crate::domain::postfix_templates::{self as postfix, Code, Found, Match};

/// Those typed before `cursor` in a Kotlin or Java file.
pub fn templates(index: &ProjectIndex, lang: Lang, text: &str, cursor: usize, matching: Match) -> Option<Found> {
    // The files declaring a class of this name.
    let classes = |name: &str| -> Vec<String> {
        let mut paths: Vec<&str> = index.symbols_named(name).filter(|(p, _, s)| s.kind.is_type() && (p.ends_with(".java") || p.ends_with(".kt"))).map(|(p, _, _)| p).collect();
        paths.dedup();
        paths.into_iter().filter_map(|p| index.read_text(p)).collect()
    };
    match lang {
        Lang::Kotlin => postfix::at_kotlin(
            text,
            cursor,
            matching,
            &Code {
                type_of: &|range| kotlin_types::expression_type(index, text, range.clone()).or_else(|| types::type_of(Lang::Kotlin, text, range, &classes).map(|t| t.ty)),
                data_class: &|name| classes(name).iter().find_map(|t| types::data_class_components(t, name)),
                iterates: &|ty| kotlin_types::iterates(index, ty),
            },
        ),
        Lang::Java => postfix::at_java(text, cursor, matching, &|range| {
            // The code without the `.key`, which isn't Java yet.
            let dot = text[range.end..cursor].find('.').map_or(range.end, |i| range.end + i);
            types::type_of(Lang::Java, &postfix::java_text(text, dot, cursor), range, &classes).map(|t| t.ty)
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_the_index_for_types() {
        let model = "package data\ndata class Topic(val id: String, val name: String?)\nclass Feed(val all: List<Topic>) : Iterable<Topic>\nclass Repo {\n    fun topics(): List<Topic> = emptyList()\n    fun find(id: String): Topic? = null\n}\n";
        let (dir, index) = crate::index::nav::tests::project(&[("data/Model.kt", model)]);
        let listed = |body: &str| {
            let text = format!("class Model(val repo: Repo, val feed: Feed) {{\n    fun f(vararg ids: Int) {{\n        {body}\n    }}\n}}\n");
            let cursor = text.find('|').unwrap();
            let found = templates(&index, Lang::Kotlin, &text.replacen('|', "", 1), cursor, Match::Prefix);
            found.map(|f| f.templates.iter().map(|p| p.key).collect::<Vec<_>>().join(" ")).unwrap_or_default()
        };
        assert_eq!(listed("repo.find(\"\").n|"), "notnull nn null");
        assert_eq!(listed("repo.find(\"\")!!.n|"), "");
        assert_eq!(listed("repo.find(\"\")?.id.n|"), "notnull nn null");
        assert_eq!(listed("repo.topics().forEach { it.name.n| }"), "notnull nn null");
        assert_eq!(listed("repo.topics().forEach { it.id.n| }"), "");
        assert_eq!(listed("repo.topics().isEmpty().i|"), "if");
        assert_eq!(listed("repo.topics().fo|"), "for for forr fori");
        assert_eq!(listed("feed.i|"), "iter itor");
        assert_eq!(listed("repo.i|"), "");
        assert_eq!(listed("ids.i|"), "iter itor");
        assert_eq!(listed("ids.size.fo|"), "fori forr");
        std::fs::remove_dir_all(&dir).ok();
    }
}
