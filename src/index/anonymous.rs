//! Classes without a name: Java's `new Listener() { … }` and an enum
//! constant with a body, Kotlin's `object : Listener { … }` and a
//! `companion object : Listener` left unnamed. They extend
//! and implement types as named ones do, so the implementation markers,
//! Go to Implementation, the hierarchies and Rename count them; nothing
//! else can name them, so they aren't among a file's symbols.
//!
//! The members of one carry the container of the class around it
//! ([`Symbol::container`]), as it has none of its own to give.

use serde::{Deserialize, Serialize};
use tree_sitter::Node;

use super::lang::Lang;
use super::symbols::{Symbol, SymbolKind};

/// [`Symbol::detail`] of an anonymous class.
pub const DETAIL: &str = "anonymous";

/// How an unnamed companion object is shown, before its class's name.
const COMPANION: &str = "Companion in ";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anonymous {
    /// Where IntelliJ goes to for it (the type after `new`, the `object`
    /// keyword, the constant), what it extends, and as its name what
    /// IntelliJ's choosers show: "Anonymous in onCreate() in MainActivity".
    pub class: Symbol,
    /// Its members, by position in the file's symbols.
    pub members: Vec<u32>,
}

impl Anonymous {
    /// A Kotlin enum entry has a name, and so a place in the enum.
    fn has_name(&self) -> bool {
        !self.class.name.contains(' ')
    }

    /// Whose members its are, for a list of targets.
    pub fn member_container(&self) -> String {
        match &self.class.container {
            Some(outer) if self.has_name() => format!("{outer}.{}", self.class.name),
            _ => self.class.name.clone(),
        }
    }

    /// The container to show for the class itself: its name says where it is.
    pub fn container(&self) -> Option<String> {
        self.class.container.clone().filter(|_| self.has_name())
    }
}

/// Whether a target's name or container is an anonymous class's.
pub fn names_one(shown: &str) -> bool {
    ["Anonymous in ", "Enum constant '", "object in ", COMPANION].iter().any(|start| shown.starts_with(start))
}

/// The anonymous class `symbols[at]` is a member of.
pub fn holding(anonymous: &[Anonymous], at: usize) -> Option<&Anonymous> {
    anonymous.iter().find(|a| a.members.contains(&(at as u32)))
}

/// Node kinds that may be an anonymous class.
pub(super) fn may_be(lang: Lang, kind: &str) -> bool {
    match lang {
        Lang::Java => matches!(kind, "object_creation_expression" | "enum_constant"),
        Lang::Kotlin => matches!(kind, "object_literal" | "enum_entry" | "call_expression" | "companion_object"),
        _ => false,
    }
}

fn child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).find(|c| c.kind() == kind);
    found
}

fn text_of<'a>(node: Node, text: &'a str) -> &'a str {
    text.get(node.byte_range()).unwrap_or_default()
}

/// `object : X { fun f() {} }` on one line is read as a call of `object : X`
/// with a lambda.
fn called(node: Node) -> bool {
    child(node, "class_body").is_none() && node.next_sibling().is_some_and(|s| s.kind() == "call_suffix")
}

/// What the node declares, when it is an anonymous class.
pub(super) struct Found<'a> {
    /// The node its supertypes are in; none for an enum constant.
    pub supers: Option<Node<'a>>,
    /// Where Go to Implementation goes.
    pub at: Node<'a>,
    pub name: String,
    /// How many bodies of statements its own body is, as it was read.
    pub bodies: usize,
}

pub(super) fn found<'a>(node: Node<'a>, text: &str) -> Option<Found<'a>> {
    match node.kind() {
        "object_creation_expression" => {
            child(node, "class_body")?;
            let ty = node.child_by_field_name("type")?;
            Some(Found { supers: Some(ty), at: ty, name: java_class(node, text), bodies: 0 })
        }
        "enum_constant" => {
            node.child_by_field_name("body")?;
            Some(Found { supers: None, at: node.child_by_field_name("name")?, name: java_class(node, text), bodies: 0 })
        }
        "enum_entry" => {
            child(node, "class_body")?;
            let name = child(node, "simple_identifier")?;
            Some(Found { supers: None, at: name, name: text_of(name, text).trim_matches('`').to_owned(), bodies: 0 })
        }
        // Only one with supertypes: the others implement nothing. A named
        // one is a symbol of its own.
        "companion_object" if child(node, "type_identifier").is_none() => {
            child(node, "delegation_specifier")?;
            let at = child(node, "object")?;
            let class = std::iter::successors(node.parent(), Node::parent).find_map(|n| match n.kind() {
                "class_declaration" | "object_declaration" => child(n, "type_identifier"),
                _ => None,
            })?;
            Some(Found { supers: Some(node), at, name: format!("{COMPANION}{}", text_of(class, text).trim_matches('`')), bodies: 0 })
        }
        "object_literal" if !called(node) => {
            // Without either it's a word the grammar took for one.
            child(node, "class_body").or_else(|| child(node, "delegation_specifier"))?;
            Some(Found { supers: Some(node), at: node, name: kotlin_object(node, text), bodies: 0 })
        }
        "call_expression" => {
            let object = node.child(0).filter(|c| c.kind() == "object_literal" && called(*c))?;
            Some(Found { supers: Some(object), at: object, name: kotlin_object(object, text), bodies: 2 })
        }
        _ => None,
    }
}

/// `ClassPresentationUtil.getNameForClass` of an anonymous class.
fn java_class(node: Node, text: &str) -> String {
    let context = java_context(node, text).unwrap_or_default();
    match node.kind() {
        "enum_constant" => format!("Enum constant '{}' in '{context}'", node.child_by_field_name("name").map_or("", |n| text_of(n, text))),
        _ => format!("Anonymous in {context}"),
    }
}

/// `ClassPresentationUtil.getContextName`: the member a class or member is
/// written in, with that one's own.
fn java_context(node: Node, text: &str) -> Option<String> {
    let name = |n: Node| n.child_by_field_name("name").map_or("", |n| text_of(n, text)).to_owned();
    let mut from = node;
    let mut declarator = None;
    while let Some(up) = from.parent() {
        let inside = |what: String| Some(java_context(up, text).map_or_else(|| what.clone(), |context| format!("{what} in {context}")));
        match up.kind() {
            "variable_declarator" => declarator = Some(up),
            "field_declaration" | "constant_declaration" => return inside(declarator.map(name).unwrap_or_default()),
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => return inside(format!("{}()", name(up))),
            "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration" => return inside(name(up)),
            "object_creation_expression" | "enum_constant" if from.kind() == "class_body" => return Some(java_class(up, text)),
            "enum_constant" => return inside(name(up)),
            _ => {}
        }
        from = up;
    }
    None
}

/// `KotlinGotoTargetPresentationProvider`: "object in " and the declaration
/// around it as its presentation has it, a function with its parameter
/// types.
fn kotlin_object(node: Node, text: &str) -> String {
    let named = |n: Node, kind: &str| child(n, kind).map(|n| text_of(n, text).trim_matches('`').to_owned());
    let mut up = node.parent();
    while let Some(n) = up {
        let shown = match n.kind() {
            "function_declaration" => named(n, "simple_identifier").map(|name| {
                let types: Vec<String> = child(n, "function_value_parameters")
                    .map(|list| {
                        let mut cursor = list.walk();
                        let parameters: Vec<Node> = list.named_children(&mut cursor).filter(|p| p.kind() == "parameter").collect();
                        parameters.iter().filter_map(|p| { let mut cursor = p.walk(); let ty = p.named_children(&mut cursor).last(); ty }).map(|ty| simple_type(text_of(ty, text))).collect()
                    })
                    .unwrap_or_default();
                format!("{name}({})", types.join(", "))
            }),
            "property_declaration" => child(n, "variable_declaration").and_then(|v| named(v, "simple_identifier")),
            "class_parameter" | "enum_entry" => named(n, "simple_identifier"),
            "class_declaration" | "object_declaration" => named(n, "type_identifier"),
            "companion_object" => named(n, "type_identifier").or_else(|| Some("Companion".to_owned())),
            _ => None,
        };
        if let Some(shown) = shown {
            return format!("object in {shown}");
        }
        up = n.parent();
    }
    "object in ".to_owned()
}

/// `a.b.Map<K, V>` as `Map<K, V>`.
fn simple_type(ty: &str) -> String {
    let end = ty.find(['<', '(', '?', ' ', '&']).unwrap_or(ty.len());
    let (name, rest) = ty.split_at(end);
    format!("{}{rest}", name.rsplit('.').next().unwrap_or(name))
}

/// The [`Anonymous`] for what was [`found`] in the class `container`.
pub(super) fn anonymous(found: &Found, text: &str, end_line: u32, container: Option<String>, supers: Vec<String>) -> Anonymous {
    let pos = found.at.start_position();
    let line_start = text[..found.at.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let col = text[line_start..found.at.start_byte()].encode_utf16().count() as u32;
    let class = Symbol {
        name: found.name.clone(),
        kind: SymbolKind::Class,
        line: pos.row as u32,
        col,
        end_line,
        container,
        decl: false,
        detail: Some(DETAIL.to_owned()),
        supers,
        deprecated: false,
    };
    Anonymous { class, members: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::hierarchy::{self, MarkKind};
    use crate::index::nav::{SameSymbol, mark_other_symbols, rename_hits};
    use crate::index::store::ProjectIndex;
    use crate::index::symbols;

    const LISTENER: &str = "package a;\n\npublic interface Listener {\n    void onTopic(String topic);\n    default void onEnd() {}\n}\n";
    const MAIN: &str = "package a;\n\nclass Main {\n    Listener field = new Listener() {\n        @Override\n        public void onTopic(String topic) {}\n    };\n\n    void onTopic() {}\n\n    void run() {\n        use(new Listener() {\n            @Override\n            public void onTopic(String topic) { Main.this.onTopic(); }\n        });\n        new Runnable() { public void run() {} }.run();\n    }\n}\n";
    const KOTLIN: &str = "package a\n\nclass Screen {\n    val topics = object : Listener {\n        override fun onTopic(topic: String) {\n            fun onEnd() {}\n        }\n    }\n\n    fun show(id: kotlin.Int, names: List<String>) = use(object : Listener {\n        override fun onTopic(topic: String) = Unit\n    })\n}\n";

    /// A project on disk, as Rename and Find Usages read the files.
    fn project(name: &str, files: &[(&str, &str)]) -> ProjectIndex {
        let root = std::env::temp_dir().join(format!("junction-anonymous-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&root).output().unwrap();
        for (path, text) in files {
            std::fs::write(root.join(path), text).unwrap();
        }
        let mut index = ProjectIndex::default();
        index.root = root;
        index.all_files = files.iter().map(|(path, _)| path.to_string()).collect();
        for (path, _) in files {
            index.refresh_file(path);
        }
        index
    }

    fn down(index: &ProjectIndex, path: &str, line: u32) -> Vec<String> {
        let text = index.read_text(path).unwrap();
        let declared = symbols::declared(Lang::from_path(path).unwrap(), &text);
        let marks = hierarchy::gutter_marks(index, path, &text, &declared);
        marks.into_iter().filter(|m| m.line == line).flat_map(|m| m.targets).map(|t| format!("{}:{}:{} {} {}", t.path, t.line, t.col, t.name, t.container.unwrap_or_default())).collect()
    }

    #[test]
    fn names_them_as_intellij_does() {
        let java = "class A {\n    enum Color { RED { void go() {} }; void go() {} }\n    class In { Object o = new Object() { int x; void f() { new p.B<String>(1) {}; } }; }\n}\n";
        let found = symbols::declared(Lang::Java, java).anonymous;
        let shown: Vec<(&str, &[String], u32, u32)> = found.iter().map(|a| (a.class.name.as_str(), &a.class.supers[..], a.class.line, a.class.col)).collect();
        assert_eq!(
            shown,
            [
                ("Enum constant 'RED' in 'Color in A'", &["Color".to_owned()][..], 1, 17),
                ("Anonymous in o in In in A", &["Object".to_owned()][..], 2, 30),
                ("Anonymous in f() in Anonymous in o in In in A", &["B".to_owned()][..], 2, 63),
            ]
        );
        assert_eq!(found[1].members.len(), 2);

        let kotlin = "enum class Color { RED { override fun go() {} } }\nval top = object : A(), B<String> { val x = 1 }\nfun f(a: p.K<Int>) { g(object { val y = 2 }) }\n";
        let declared = symbols::declared(Lang::Kotlin, kotlin);
        let shown: Vec<(&str, String)> = declared.anonymous.iter().map(|a| (a.class.name.as_str(), a.class.supers.join(","))).collect();
        assert_eq!(shown, [("RED", "Color".to_owned()), ("object in top", "A,B".to_owned()), ("object in f(K<Int>)", String::new())]);
        assert_eq!(declared.anonymous[0].member_container(), "Color.RED");
    }

    #[test]
    fn an_unnamed_companion_object_implements_its_supertypes() {
        let serializer = "package a\n\ninterface Serializer<T> {\n    fun write(value: T): String\n}\n";
        let tables = "package a\n\nclass State {\n    companion object : Serializer<State> {\n        override fun write(value: State) = \"\"\n    }\n}\nclass Other {\n    companion object {\n        fun write(value: Other) = \"\"\n    }\n}\nfun save() = State.write(State())\n";
        let index = project("companion", &[("Serializer.kt", serializer), ("Tables.kt", tables)]);
        assert_eq!(down(&index, "Serializer.kt", 2), ["Tables.kt:3:14 Companion in State "]);
        assert_eq!(down(&index, "Serializer.kt", 3), ["Tables.kt:4:21 write Companion in State"]);
    }

    #[test]
    fn a_functions_own_functions_are_not_members() {
        let declared = symbols::declared(Lang::Kotlin, KOTLIN);
        let members: Vec<Vec<&str>> = declared.anonymous.iter().map(|a| a.members.iter().map(|m| declared.symbols[*m as usize].name.as_str()).collect()).collect();
        assert_eq!(members, [["onTopic"], ["onTopic"]]);
        // On one line the grammar reads a call with a lambda.
        let one = symbols::declared(Lang::Kotlin, "class M { val o = object : L { override fun onTopic() {} } }\n");
        assert_eq!((one.anonymous.len(), one.anonymous[0].members.len(), one.anonymous[0].class.supers.len()), (1, 1, 1));
    }

    #[test]
    fn implementations_and_super_methods() {
        let index = project("marks", &[("Listener.java", LISTENER), ("Main.java", MAIN), ("Screen.kt", KOTLIN)]);
        assert_eq!(
            down(&index, "Listener.java", 3),
            [
                "Main.java:5:20 onTopic Anonymous in field in Main",
                "Main.java:13:24 onTopic Anonymous in run() in Main",
                "Screen.kt:10:21 onTopic object in show(Int, List<String>)",
                "Screen.kt:4:21 onTopic object in topics",
            ]
        );
        assert_eq!(down(&index, "Listener.java", 4), Vec::<String>::new(), "a function's own onEnd");
        assert_eq!(down(&index, "Listener.java", 2).len(), 4);
        let text = index.read_text("Main.java").unwrap();
        let declared = symbols::declared(Lang::Java, &text);
        let marks: Vec<(u32, MarkKind)> = hierarchy::gutter_marks(&index, "Main.java", &text, &declared).iter().map(|m| (m.line, m.kind)).collect();
        // Not Main's own onTopic, nor its run.
        assert_eq!(marks, [(5, MarkKind::Implementing), (13, MarkKind::Implementing)]);
        assert_eq!(hierarchy::inheritors(&index, "Listener", "Listener.java").len(), 0);
        let tree = hierarchy::method_hierarchy(&index, "Listener", None, "onEnd");
        assert_eq!(tree.children.len(), 4);
        std::fs::remove_dir_all(&index.root).ok();
    }

    #[test]
    fn rename_takes_them_along() {
        let index = project("rename", &[("Listener.java", LISTENER), ("Main.java", MAIN), ("Screen.kt", KOTLIN)]);
        let renamed = |path: &str, line: u32| {
            let mut hits = rename_hits(&index, &index.root, "onTopic");
            mark_other_symbols(&index, &index.root, path, line, "onTopic", &mut hits);
            hits.into_iter().filter(|o| o.other.is_none()).map(|o| (o.path, o.line)).collect::<Vec<_>>()
        };
        let at = |path: &str, lines: &[u32]| lines.iter().map(|l| (path.to_owned(), *l)).collect::<Vec<_>>();
        assert_eq!(renamed("Listener.java", 3), [at("Listener.java", &[3]), at("Main.java", &[5, 13]), at("Screen.kt", &[4, 10])].concat());
        // Main's own, called from inside one.
        assert_eq!(renamed("Main.java", 8), at("Main.java", &[8, 13]));
        assert_eq!(renamed("Main.java", 5), [at("Listener.java", &[3]), at("Main.java", &[5])].concat());
        let overrides = |line| SameSymbol::new(&index, "Main.java", line, "onTopic").unwrap().overrides();
        assert_eq!(overrides(8), []);
        assert_eq!(overrides(5), [("Listener.java".to_owned(), 3, 9)]);
        assert_eq!(SameSymbol::new(&index, "Listener.java", 3, "onTopic").unwrap().overrides().len(), 4);
        std::fs::remove_dir_all(&index.root).ok();
    }
}
