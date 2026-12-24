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
    let (_, range) = super::nav::name_at(lang, text, offset)?;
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
    let name = copy_reference::qualified_name(&package, facade.as_deref(), &scopes, &decl)?;
    // IntelliJ's JavaQualifiedNameProvider: an overloaded method gets its
    // parameter types (`#run(int, java.lang.String)`).
    if lang == Lang::Java && matches!(node.kind(), "method_declaration" | "constructor_declaration") && java_overloaded(node, word, text) {
        let types = JavaTypes::new(tree.root_node(), &package, text);
        return Some(format!("{name}{}", types.parameter_string(node)));
    }
    Some(name)
}

/// `MethodSignatureUtil.hasOverloads`: another method or constructor of
/// the same class has the name.
fn java_overloaded(method: Node, word: &str, text: &str) -> bool {
    let Some(body) = method.parent() else { return false };
    let mut cursor = body.walk();
    let same = body
        .named_children(&mut cursor)
        .filter(|c| matches!(c.kind(), "method_declaration" | "constructor_declaration"))
        .filter(|c| c.child_by_field_name("name").is_some_and(|n| &text[n.byte_range()] == word))
        .count();
    same > 1
}

/// `java.lang` classes a simple name means without an import.
const JAVA_LANG: &[&str] = &[
    "AutoCloseable", "Boolean", "Byte", "CharSequence", "Character", "Class", "ClassLoader", "Cloneable", "Comparable", "Deprecated",
    "Double", "Enum", "Error", "Exception", "Float", "FunctionalInterface", "IllegalArgumentException", "IllegalStateException",
    "IndexOutOfBoundsException", "Integer", "InterruptedException", "Iterable", "Long", "Math", "NullPointerException", "Number",
    "Object", "Override", "Process", "Record", "Runnable", "RuntimeException", "SafeVarargs", "Short", "StackTraceElement", "String",
    "StringBuffer", "StringBuilder", "SuppressWarnings", "System", "Thread", "ThreadLocal", "Throwable", "UnsupportedOperationException", "Void",
];

/// Writes Java types the way `PsiType.getCanonicalText` does: classes by
/// their qualified names, from the file's imports, its own classes,
/// `java.lang` and its package.
struct JavaTypes<'a> {
    text: &'a str,
    package: &'a str,
    /// `import a.b.Foo;`: `Foo` → `a.b.Foo`.
    imports: std::collections::HashMap<&'a str, &'a str>,
    /// `import a.b.*;` (not `java.lang.*`): a name may come from one, so
    /// an unknown name isn't taken to be in the file's package.
    on_demand: bool,
    /// The file's classes, nested ones too: simple name → qualified name.
    classes: std::collections::HashMap<&'a str, String>,
}

impl<'a> JavaTypes<'a> {
    fn new(root: Node<'a>, package: &'a str, text: &'a str) -> Self {
        let mut imports = std::collections::HashMap::new();
        let mut on_demand = false;
        let mut cursor = root.walk();
        for import in root.named_children(&mut cursor).filter(|c| c.kind() == "import_declaration") {
            let source = &text[import.byte_range()];
            if source.contains("static") {
                continue;
            }
            let mut c = import.walk();
            let Some(path) = import.named_children(&mut c).find(|n| matches!(n.kind(), "scoped_identifier" | "identifier")) else { continue };
            let path = &text[path.byte_range()];
            if source.contains('*') {
                on_demand |= path != "java.lang";
            } else if let Some(simple) = path.rsplit('.').next() {
                imports.insert(simple, path);
            }
        }
        let mut classes = std::collections::HashMap::new();
        Self::collect_classes(root, package, text, &mut classes);
        Self { text, package, imports, on_demand, classes }
    }

    fn collect_classes(node: Node<'a>, prefix: &str, text: &'a str, out: &mut std::collections::HashMap<&'a str, String>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            let class = matches!(child.kind(), "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration");
            if class {
                let Some(name) = child.child_by_field_name("name") else { continue };
                let name = &text[name.byte_range()];
                let qualified = if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") };
                out.entry(name).or_insert_with(|| qualified.clone());
                if let Some(body) = child.child_by_field_name("body") {
                    Self::collect_classes(body, &qualified, text, out);
                }
            } else if matches!(child.kind(), "class_body" | "interface_body" | "enum_body" | "enum_body_declarations" | "annotation_type_body") {
                Self::collect_classes(child, prefix, text, out);
            }
        }
    }

    /// `(int, java.lang.String)`, as `JavaQualifiedNameProvider.getParameterString`.
    fn parameter_string(&self, method: Node<'a>) -> String {
        let type_params = Self::type_parameters(method, self.text);
        let mut types = Vec::new();
        if let Some(params) = method.child_by_field_name("parameters") {
            let mut cursor = params.walk();
            for param in params.named_children(&mut cursor) {
                match param.kind() {
                    "formal_parameter" => {
                        let Some(ty) = param.child_by_field_name("type") else { continue };
                        let mut text = self.canonical(ty, &type_params);
                        // `String names[]`: the dimensions after the name.
                        if let Some(dims) = param.child_by_field_name("dimensions") {
                            text.push_str(&self.dimensions(dims));
                        }
                        types.push(text);
                    }
                    "spread_parameter" => {
                        let mut c = param.walk();
                        let ty = param.named_children(&mut c).find(|n| !matches!(n.kind(), "modifiers" | "variable_declarator"));
                        if let Some(ty) = ty {
                            types.push(format!("{}...", self.canonical(ty, &type_params)));
                        }
                    }
                    _ => {}
                }
            }
        }
        format!("({})", types.join(", "))
    }

    /// The type parameters in scope at `method`: its own and its classes'.
    fn type_parameters(method: Node<'a>, text: &'a str) -> Vec<&'a str> {
        let mut out = Vec::new();
        let mut at = Some(method);
        while let Some(node) = at {
            if let Some(params) = node.child_by_field_name("type_parameters") {
                let mut cursor = params.walk();
                for param in params.named_children(&mut cursor) {
                    let mut c = param.walk();
                    if let Some(name) = param.named_children(&mut c).find(|n| matches!(n.kind(), "type_identifier" | "identifier")) {
                        out.push(&text[name.byte_range()]);
                    }
                }
            }
            at = node.parent();
        }
        out
    }

    fn dimensions(&self, dims: Node) -> String {
        "[]".repeat(self.text[dims.byte_range()].matches('[').count())
    }

    fn canonical(&self, ty: Node<'a>, type_params: &[&str]) -> String {
        let text = &self.text[ty.byte_range()];
        match ty.kind() {
            "type_identifier" => self.resolve(text, type_params),
            "scoped_type_identifier" => {
                // `java.io.File`: a package first, written as it is.
                let written: String = text.split_whitespace().collect();
                let first = written.split('.').next().unwrap_or_default();
                if first.starts_with(|c: char| c.is_ascii_lowercase()) && !self.classes.contains_key(first) && !self.imports.contains_key(first) {
                    return written;
                }
                let mut cursor = ty.walk();
                let parts: Vec<Node> = ty.named_children(&mut cursor).collect();
                match parts.as_slice() {
                    [scope, name] => format!("{}.{}", self.canonical(*scope, type_params), &self.text[name.byte_range()]),
                    _ => text.split_whitespace().collect(),
                }
            }
            "generic_type" => {
                let mut cursor = ty.walk();
                let mut out = String::new();
                for part in ty.named_children(&mut cursor) {
                    if part.kind() == "type_arguments" {
                        let mut c = part.walk();
                        let args: Vec<String> = part.named_children(&mut c).map(|a| self.canonical(a, type_params)).collect();
                        out.push_str(&format!("<{}>", args.join(",")));
                    } else {
                        out.push_str(&self.canonical(part, type_params));
                    }
                }
                out
            }
            "array_type" => {
                let element = ty.child_by_field_name("element").map(|e| self.canonical(e, type_params)).unwrap_or_default();
                let dims = ty.child_by_field_name("dimensions").map(|d| self.dimensions(d)).unwrap_or_default();
                format!("{element}{dims}")
            }
            "wildcard" => {
                let mut cursor = ty.walk();
                let bound = ty.named_children(&mut cursor).find(|n| !matches!(n.kind(), "super" | "annotation" | "marker_annotation"));
                match bound {
                    None => "?".into(),
                    Some(bound) if text.contains("super") => format!("? super {}", self.canonical(bound, type_params)),
                    Some(bound) => format!("? extends {}", self.canonical(bound, type_params)),
                }
            }
            "annotated_type" => {
                let mut cursor = ty.walk();
                let inner = ty.named_children(&mut cursor).filter(|n| !matches!(n.kind(), "annotation" | "marker_annotation")).last();
                inner.map(|n| self.canonical(n, type_params)).unwrap_or_default()
            }
            // Primitives and anything else as written.
            _ => text.split_whitespace().collect::<Vec<_>>().join(" "),
        }
    }

    /// A simple class name's qualified name, or the name when it can't be told.
    fn resolve(&self, name: &str, type_params: &[&str]) -> String {
        if type_params.contains(&name) {
            return name.to_owned();
        }
        if let Some(qualified) = self.classes.get(name) {
            return qualified.clone();
        }
        if let Some(path) = self.imports.get(name) {
            return (*path).to_owned();
        }
        if JAVA_LANG.contains(&name) {
            return format!("java.lang.{name}");
        }
        if self.on_demand || self.package.is_empty() {
            return name.to_owned();
        }
        format!("{}.{name}", self.package)
    }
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

    #[test]
    fn an_overloaded_java_method_gets_its_canonical_parameter_types() {
        let java = "package a.b;\n\nimport java.util.List;\nimport java.util.Map;\nimport c.d.Remote;\n\nclass Main<T> {\n  Main() {}\n  Main(int size) {}\n  void run() {}\n  void run(int x, String name) {}\n  <K> void run(List<String> xs, Map.Entry<? extends Number, ? super K> e, T item) {}\n  void run(int[] a, String names[], Object... rest) {}\n  void run(Remote r, Inner i, Helper h, java.io.File f) {}\n  void single(String s) {}\n  static class Inner {}\n}\n";
        let q = |marker| at("Main.java", Lang::Java, java, marker);
        assert_eq!(q("Main() {}").as_deref(), Some("a.b.Main#Main()"));
        assert_eq!(q("Main(int").as_deref(), Some("a.b.Main#Main(int)"));
        assert_eq!(q("run() {}").as_deref(), Some("a.b.Main#run()"));
        assert_eq!(q("run(int x").as_deref(), Some("a.b.Main#run(int, java.lang.String)"));
        assert_eq!(
            q("run(List").as_deref(),
            Some("a.b.Main#run(java.util.List<java.lang.String>, java.util.Map.Entry<? extends java.lang.Number,? super K>, T)")
        );
        assert_eq!(q("run(int[]").as_deref(), Some("a.b.Main#run(int[], java.lang.String[], java.lang.Object...)"));
        // An imported class, the file's own nested one, one of its package,
        // a qualified one.
        assert_eq!(q("run(Remote").as_deref(), Some("a.b.Main#run(c.d.Remote, a.b.Main.Inner, a.b.Helper, java.io.File)"));
        // Not overloaded: no parameters, as before.
        assert_eq!(q("single").as_deref(), Some("a.b.Main#single"));
        // With an on-demand import a name may come from there: it stays simple.
        let star = "package a;\nimport x.*;\nclass C { void f(Thing t) {} void f() {} }\n";
        assert_eq!(at("C.java", Lang::Java, star, "f(Thing").as_deref(), Some("a.C#f(Thing)"));
    }
}
