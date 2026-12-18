//! Copy Reference's element: the Java / Kotlin declaration whose name is at
//! an offset, with the classes it is in, for `domain::copy_reference`.

use std::path::Path;

use tree_sitter::Node;

use super::lang::Lang;
use crate::domain::copy_reference::{self, Decl, Scope};

/// The qualified name of the declaration named at `offset` in `text` (the
/// file at `path`), or `None` for anything else: a usage, a local, a
/// member of an anonymous class, another language.
pub fn qualified_name_at(path: &str, lang: Lang, text: &str, offset: usize) -> Option<String> {
    if !matches!(lang, Lang::Java | Lang::Kotlin) {
        return None;
    }
    let (_, range) = super::nav::word_at(text, offset)?;
    let tree = super::symbols::parse(lang, text)?;
    let name = tree.root_node().named_descendant_for_byte_range(range.start, range.end)?;
    if !matches!(name.kind(), "identifier" | "simple_identifier" | "type_identifier") || name.byte_range() != range {
        return None;
    }
    let word = &text[range];
    let (decl, node) = if lang == Lang::Kotlin { kotlin_decl(name, word, text)? } else { java_decl(name, word)? };
    let scopes = scopes(lang, node, text)?;
    let package = crate::domain::debugger::package_of(text);
    let facade = (lang == Lang::Kotlin).then(|| copy_reference::kotlin_facade(path, text));
    copy_reference::qualified_name(&package, facade.as_deref(), &scopes, &decl)
}

/// The qualified name of a Go to Declaration target: its file read from
/// disk, or `current` (path, text) when it is the file being edited.
pub fn qualified_name_of(root: Option<&Path>, target: &super::nav::Target, current: (&str, &str)) -> Option<String> {
    let text = if target.path == current.0 {
        current.1.to_owned()
    } else {
        let full = root.map(|r| r.join(&target.path)).unwrap_or_else(|| Path::new(&target.path).to_path_buf());
        std::fs::read_to_string(full).ok()?
    };
    let lang = super::service::CodeIndex::lang_of(&target.path, &text)?;
    let offset = super::call_hierarchy::offset_of(&text, target.line, target.col);
    qualified_name_at(&target.path, lang, &text, offset)
}

/// The Kotlin declaration `name` names, and its node.
fn kotlin_decl<'a>(name: Node<'a>, word: &str, text: &str) -> Option<(Decl, Node<'a>)> {
    let parent = name.parent()?;
    let names_it = |node: Node<'a>| {
        let mut cursor = node.walk();
        let found = node.named_children(&mut cursor).find(|c| matches!(c.kind(), "type_identifier" | "simple_identifier"));
        found == Some(name)
    };
    match parent.kind() {
        "class_declaration" | "object_declaration" | "companion_object" | "type_alias" | "enum_entry" if names_it(parent) => Some((Decl::Type(word.into()), parent)),
        "function_declaration" if names_it(parent) => Some((Decl::Member(word.into()), parent)),
        "variable_declaration" => {
            let property = parent.parent().filter(|p| p.kind() == "property_declaration")?;
            Some((Decl::Property { name: word.into(), field: kotlin_field(property, text) }, property))
        }
        // `class A(val x: Int)`: a property; a plain parameter isn't one.
        "class_parameter" if names_it(parent) => {
            let mut cursor = parent.walk();
            let property = parent.children(&mut cursor).any(|c| c.kind() == "binding_pattern_kind");
            if !property {
                return None;
            }
            // An annotation class's parameters are its methods.
            let class = ancestor(parent, "class_declaration")?;
            if modifiers(class, text).split_whitespace().any(|m| m == "annotation") {
                return Some((Decl::Member(word.into()), parent));
            }
            Some((Decl::Property { name: word.into(), field: kotlin_field(parent, text) }, parent))
        }
        _ => None,
    }
}

/// A Kotlin property without a getter: private, `const` or `@JvmField`.
fn kotlin_field(property: Node, text: &str) -> bool {
    let modifiers = modifiers(property, text);
    modifiers.split_whitespace().any(|m| matches!(m, "private" | "const" | "@JvmField"))
}

fn modifiers<'a>(node: Node, text: &'a str) -> &'a str {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).find(|c| c.kind() == "modifiers");
    found.map(|m| &text[m.byte_range()]).unwrap_or_default()
}

fn ancestor<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut at = node.parent();
    while let Some(node) = at {
        if node.kind() == kind {
            return Some(node);
        }
        at = node.parent();
    }
    None
}

/// The Java declaration `name` names, and its node.
fn java_decl<'a>(name: Node<'a>, word: &str) -> Option<(Decl, Node<'a>)> {
    let parent = name.parent()?;
    if parent.child_by_field_name("name") != Some(name) {
        return None;
    }
    match parent.kind() {
        "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration" => Some((Decl::Type(word.into()), parent)),
        "method_declaration" | "constructor_declaration" | "annotation_type_element_declaration" | "enum_constant" => Some((Decl::Member(word.into()), parent)),
        "variable_declarator" => {
            let field = parent.parent().filter(|p| matches!(p.kind(), "field_declaration" | "constant_declaration"))?;
            Some((Decl::Member(word.into()), field))
        }
        _ => None,
    }
}

/// The classes `decl` is in, outermost first; `None` when something else
/// holds it (a function body, an anonymous class, an enum entry's body).
fn scopes(lang: Lang, decl: Node, text: &str) -> Option<Vec<Scope>> {
    let mut out = Vec::new();
    let mut at = decl.parent();
    while let Some(node) = at {
        let kind = node.kind();
        let scope = match (lang, kind) {
            (Lang::Kotlin, "class_declaration" | "object_declaration") => {
                let mut cursor = node.walk();
                let name = node.named_children(&mut cursor).find(|c| c.kind() == "type_identifier")?;
                Some(Scope { name: text[name.byte_range()].to_owned(), companion: false })
            }
            (Lang::Kotlin, "companion_object") => {
                let mut cursor = node.walk();
                let name = node.named_children(&mut cursor).find(|c| c.kind() == "type_identifier").map(|n| text[n.byte_range()].to_owned());
                Some(Scope { name: name.unwrap_or_else(|| "Companion".into()), companion: true })
            }
            (Lang::Kotlin, "class_body" | "enum_class_body" | "primary_constructor" | "source_file" | "ERROR") => None,
            (Lang::Java, "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration") => {
                let name = node.child_by_field_name("name")?;
                Some(Scope { name: text[name.byte_range()].to_owned(), companion: false })
            }
            (Lang::Java, "class_body" | "interface_body" | "enum_body" | "enum_body_declarations" | "annotation_type_body" | "program" | "ERROR") => None,
            _ => return None,
        };
        out.extend(scope);
        at = node.parent();
    }
    out.reverse();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(path: &str, lang: Lang, text: &str, marker: &str) -> Option<String> {
        let offset = text.find(marker).unwrap_or_else(|| panic!("no {marker}"));
        qualified_name_at(path, lang, text, offset)
    }

    #[test]
    fn names_kotlin_declarations() {
        let kt = "package a.b\n\nclass Repo(val id: Int, private val key: Int, count: Int) {\n    companion object {\n        const val MAX = 1\n        val shared = 2\n        fun create() {}\n    }\n    object Cache { fun clear() {} }\n    private val secret = 1\n    var isOpen = true\n    fun load(x: Int) {\n        fun helper() {}\n        val local = 1\n    }\n    class Nested\n}\nfun topLevel() {}\nval version = 1\nenum class Kind { FIRST, SECOND }\ntypealias Alias = Repo\n";
        let q = |marker| at("app/src/main/java/a/b/Repo.kt", Lang::Kotlin, kt, marker);
        assert_eq!(q("Repo(").as_deref(), Some("a.b.Repo"));
        assert_eq!(q("id:").as_deref(), Some("a.b.Repo#getId"));
        assert_eq!(q("key:").as_deref(), Some("a.b.Repo#key"));
        assert_eq!(q("count:"), None);
        assert_eq!(q("MAX").as_deref(), Some("a.b.Repo#MAX"));
        assert_eq!(q("shared").as_deref(), Some("a.b.Repo.Companion#getShared"));
        assert_eq!(q("create").as_deref(), Some("a.b.Repo.Companion#create"));
        assert_eq!(q("Cache").as_deref(), Some("a.b.Repo.Cache"));
        assert_eq!(q("clear").as_deref(), Some("a.b.Repo.Cache#clear"));
        assert_eq!(q("secret").as_deref(), Some("a.b.Repo#secret"));
        assert_eq!(q("isOpen").as_deref(), Some("a.b.Repo#isOpen"));
        assert_eq!(q("load").as_deref(), Some("a.b.Repo#load"));
        assert_eq!(q("helper"), None);
        assert_eq!(q("local"), None);
        assert_eq!(q("Nested").as_deref(), Some("a.b.Repo.Nested"));
        assert_eq!(q("topLevel").as_deref(), Some("a.b.RepoKt#topLevel"));
        assert_eq!(q("version").as_deref(), Some("a.b.RepoKt#getVersion"));
        assert_eq!(q("SECOND").as_deref(), Some("a.b.Kind.SECOND"));
        assert_eq!(q("Alias").as_deref(), Some("a.b.Alias"));
        // A usage isn't a declaration.
        assert_eq!(q("Repo\n"), None);
    }

    #[test]
    fn names_java_declarations() {
        let java = "package a.b;\n\nclass Main {\n  int first, second;\n  static final int LIMIT = 1;\n  Main() {}\n  void run(int x) { class Local {} int y = 0; }\n  static class Inner { void go() {} }\n  enum Mode { ON, OFF; void flip() {} }\n  interface Api { void call(); }\n  @interface Ann { int value(); }\n}\n";
        let q = |marker| at("Main.java", Lang::Java, java, marker);
        assert_eq!(q("Main {").as_deref(), Some("a.b.Main"));
        assert_eq!(q("second").as_deref(), Some("a.b.Main#second"));
        assert_eq!(q("LIMIT").as_deref(), Some("a.b.Main#LIMIT"));
        assert_eq!(q("Main()").as_deref(), Some("a.b.Main#Main"));
        assert_eq!(q("run").as_deref(), Some("a.b.Main#run"));
        assert_eq!(q("x)"), None);
        assert_eq!(q("Local"), None);
        assert_eq!(q("y ="), None);
        assert_eq!(q("go").as_deref(), Some("a.b.Main.Inner#go"));
        assert_eq!(q("OFF").as_deref(), Some("a.b.Main.Mode#OFF"));
        assert_eq!(q("flip").as_deref(), Some("a.b.Main.Mode#flip"));
        assert_eq!(q("call").as_deref(), Some("a.b.Main.Api#call"));
        assert_eq!(q("value").as_deref(), Some("a.b.Main.Ann#value"));
        assert_eq!(qualified_name_at("x.rs", Lang::Rust, "fn main() {}", 3), None);
    }
}
