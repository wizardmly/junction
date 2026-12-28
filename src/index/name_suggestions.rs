//! The names an in-place rename offers (see
//! [`crate::domain::name_suggestions`]): finds the declaration among the
//! name's places in the file and the type it is declared with, or for a
//! Kotlin property or variable without one, its initializer's type.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::catches::Classes;
use super::lang::Lang;
use super::symbols;

/// The names to offer when renaming the name at `places` of `text` (one
/// of them its declaration), best first; empty when no declaration is
/// among them.
pub fn suggestions(lang: Lang, text: &str, places: &[Range<usize>], classes: Classes) -> Vec<String> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return Vec::new();
    }
    let Some(tree) = symbols::parse(lang, text) else { return Vec::new() };
    let root = tree.root_node();
    for place in places {
        let Some(name) = text.get(place.clone()) else { continue };
        let Some(leaf) = root.node_at(place.start, place.end) else { continue };
        let found = match lang {
            Lang::Kotlin => kotlin_declared(leaf, text, place.end, classes),
            _ => java_declared(leaf, text),
        };
        if let Some(ty) = found {
            return crate::domain::name_suggestions::suggest(name, ty.as_deref(), lang == Lang::Kotlin);
        }
    }
    Vec::new()
}

/// The type written after `: ` at `at` (a Kotlin declaration's name or
/// parameter list's end), up to where the declaration goes on.
fn written_type(text: &str, at: usize) -> Option<String> {
    let rest = text.get(at..)?;
    let rest = rest.trim_start_matches([' ', '\t']);
    let rest = rest.strip_prefix(':')?;
    let mut depth = 0i32;
    let mut end = rest.len();
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'-' if bytes.get(i + 1) == Some(&b'>') => i += 1,
            b'(' | b'<' => depth += 1,
            b')' | b'>' if depth > 0 => depth -= 1,
            b')' | b'=' | b',' | b'{' | b'\n' if depth == 0 => {
                end = i;
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let ty = rest[..end].trim();
    let ty = ty.strip_suffix(" by").unwrap_or(ty).split(" by ").next().unwrap_or(ty).trim();
    (!ty.is_empty()).then(|| ty.to_owned())
}

/// Some(type) when `leaf` names a Kotlin declaration: a property or
/// variable, a parameter, a function.
fn kotlin_declared(leaf: Node, text: &str, end: usize, classes: Classes) -> Option<Option<String>> {
    let identifier = if leaf.kind() == "simple_identifier" { leaf } else { leaf.parent().filter(|p| p.kind() == "simple_identifier")? };
    let parent = identifier.parent()?;
    match parent.kind() {
        "variable_declaration" => {
            if let Some(ty) = written_type(text, end) {
                return Some(Some(ty));
            }
            // `val a = …`: the initializer's type, when it shows.
            let property = parent.parent().filter(|p| p.kind() == "property_declaration");
            let init = property.and_then(|p| {
                let mut cursor = p.walk();
                let eq = p.children(&mut cursor).find(|c| c.kind() == "=")?;
                eq.next_named_sibling()
            });
            let ty = init.and_then(|init| super::introduce::kotlin_type(init, text).filter(|t| !t.is_empty()).or_else(|| super::types::type_of(Lang::Kotlin, text, init.byte_range(), classes).map(|t| t.ty)));
            Some(ty)
        }
        "parameter" | "class_parameter" | "lambda_parameter" => Some(written_type(text, end)),
        "function_declaration" => {
            let mut cursor = parent.walk();
            let parameters = parent.children(&mut cursor).find(|c| c.kind() == "function_value_parameters");
            Some(parameters.and_then(|p| written_type(text, p.end_byte())))
        }
        _ => None,
    }
}

/// Some(type) when `leaf` names a Java variable, field, parameter or
/// method.
fn java_declared(leaf: Node, text: &str) -> Option<Option<String>> {
    if leaf.kind() != "identifier" {
        return None;
    }
    let parent = leaf.parent()?;
    let typed = match parent.kind() {
        "variable_declarator" if parent.child_by_field_name("name") == Some(leaf) => parent.parent()?,
        "formal_parameter" | "method_declaration" if parent.child_by_field_name("name") == Some(leaf) => parent,
        _ => return None,
    };
    Some(typed.child_by_field_name("type").map(|t| text[t.byte_range()].to_owned()).filter(|t| t != "var"))
}

/// What to call the parameters of the lambda that a call shown with the tail
/// ` { operation: (R, Topic) -> R } for …` takes: as declared (`names`), else
/// by their types (`TrailingLambdaInsertionHandler`). None are alike.
pub fn lambda_parameters(tail: &str, names: &[Option<String>]) -> Vec<String> {
    let ty = tail.trim_start().strip_prefix('{').and_then(|t| t.split(" }").next()).and_then(|t| t.split_once(": "));
    let Some(function) = ty.and_then(|(_, ty)| super::kotlin_signature::function_type(ty)) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for (i, ty) in function.params.iter().enumerate() {
        let name = names.get(i).cloned().flatten().or_else(|| type_names(ty).into_iter().next()).unwrap_or_else(|| "value".to_owned());
        out.push(unlike(&name, &out));
    }
    out
}

/// `name`, numbered when it is among `taken` (`suggestNameByName`).
pub(super) fn unlike(name: &str, taken: &[String]) -> String {
    let numbered = (1..).map(|n| format!("{name}{n}"));
    std::iter::once(name.to_owned()).chain(numbered).find(|n| !taken.contains(n)).unwrap_or_default()
}

/// `KotlinNameSuggester.suggestTypeNames`, those of the primitives too.
pub(super) fn type_names(ty: &str) -> Vec<String> {
    let ty = ty.replace("(Mutable)", "").replace('!', "");
    let ty = ty.trim_end_matches('?');
    let names: &[&str] = match ty {
        "Boolean" => &["bool", "b"],
        "Char" => &["ch", "c"],
        "Byte" | "UByte" => &["b"],
        "Short" | "UShort" => &["sh", "s"],
        "Int" | "UInt" => &["i", "n"],
        "Long" | "ULong" => &["lng", "l"],
        "Float" => &["f"],
        "Double" => &["d"],
        _ => return crate::domain::name_suggestions::type_names(ty),
    };
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(lang: Lang, text: &str, word: &str) -> Vec<String> {
        let places: Vec<Range<usize>> = text.match_indices(word).map(|(i, w)| i..i + w.len()).collect();
        suggestions(lang, text, &places, &|_| Vec::new())
    }

    #[test]
    fn names_a_lambdas_parameters() {
        let of = |tail: &str, names: &[Option<&str>]| lambda_parameters(tail, &names.iter().map(|n| n.map(str::to_owned)).collect::<Vec<_>>());
        assert_eq!(of(" { operation: (R, Topic) -> R } for Iterable<T> in kotlin.collections", &[Some("acc"), None]), ["acc", "topic"]);
        assert_eq!(of(" { l: (View!, Int, KeyEvent!) -> Boolean }", &[Some("v"), Some("keyCode"), Some("event")]), ["v", "keyCode", "event"]);
        assert_eq!(of(" { comparator: (Topic, Topic) -> Int } for Iterable<T>", &[None, None]), ["topic", "topic1"]);
        assert_eq!(of(" { transform: (Int, String, (Mutable)List<Topic!>!) -> R }", &[]), ["i", "string", "topics"]);
        assert!(of("(block: () -> Unit)", &[]).is_empty());
    }

    #[test]
    fn finds_the_declared_type() {
        let kotlin = "class A(val repo: UserDataRepository) {\n    val someProp: String = \"42\"\n    val items = listOf<Topic>()\n    fun load(onClick: () -> Unit): List<NewsResource> = emptyList()\n    fun use() { println(someProp + repo + items) }\n}\n";
        assert_eq!(names(Lang::Kotlin, kotlin, "someProp"), ["someProp", "prop", "string", "str", "s", "text"]);
        assert_eq!(names(Lang::Kotlin, kotlin, "repo"), ["repo", "repository", "dataRepository", "userDataRepository"]);
        assert_eq!(names(Lang::Kotlin, kotlin, "onClick"), ["onClick", "click", "function", "fn", "f"]);
        assert_eq!(names(Lang::Kotlin, kotlin, "load"), ["load", "resources", "newsResources"]);
        let java = "class B {\n    private final UserRepository userRepo;\n    String getTitle(int count) { return userRepo.title(count); }\n}\n";
        assert_eq!(names(Lang::Java, java, "userRepo"), ["userRepo", "repo", "repository", "userRepository"]);
        assert_eq!(names(Lang::Java, java, "getTitle"), ["title", "string", "str", "s", "text"]);
        assert_eq!(names(Lang::Java, java, "count"), ["count"]);
    }
}
