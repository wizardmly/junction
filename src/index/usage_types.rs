//! IntelliJ's usage types, the groups of the Find tool window under its
//! default Group by Usage Type (`UsageTypeGroupingRule`): what each use of
//! a Kotlin or Java symbol is, read off the syntax around it as the Kotlin
//! plugin's `KotlinUsageTypeProvider` / `KotlinK2UsageTypeProvider` and
//! `JavaUsageTypeProvider` read their PSI. The names are IntelliJ's
//! (`KotlinBundle` / `UsageViewBundle`); a use none of them fits is
//! "Unclassified".

use super::symbols::NodeAt;
use tree_sitter::{Node, Tree};

use super::lang::Lang;
use super::symbols::SymbolKind;

pub const UNCLASSIFIED: &str = "Unclassified";
/// Where a doc comment refers to it.
pub const COMMENT: &str = "Usage in comments";

/// What the searched symbol is, which decides the questions asked of a
/// use (the providers branch on the resolved symbol).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Class,
    /// A Kotlin `object`, which the K2 provider asks the questions of a
    /// variable (`getVariableUsageType`): `Obj.f()` is a Receiver.
    Object,
    Function,
    Variable,
    /// Not known: guessed from the syntax of each use.
    Unknown,
}

impl Target {
    pub fn of(kind: SymbolKind) -> Self {
        use SymbolKind::*;
        match kind {
            Class | Struct | Interface | Protocol | Trait | Enum | TypeAlias | Extension => Target::Class,
            Function | Method | Constructor | Macro => Target::Function,
            Field | Property | Constant | Variable | EnumMember => Target::Variable,
            Module | Namespace => Target::Unknown,
        }
    }
}

/// The usage type of the name at byte `at` of `text`, parsed as `tree`.
/// `declarations` are the byte offsets of the searched symbol's
/// declarations in this file (a call inside one is a Java Recursion).
pub fn usage_type(lang: Lang, tree: &Tree, text: &str, at: usize, target: Target, declarations: &[usize]) -> &'static str {
    let Some(node) = tree.root_node().node_at(at, at + 1) else { return UNCLASSIFIED };
    // `UsageTypeGroupingRule`: before the languages are asked.
    if node.kind().ends_with("comment") {
        return COMMENT;
    }
    // `class A : I by b {`: the delegate is blanked in the tree, so that the
    // grammar finds the class body (`symbols::delegations_before_bodies`).
    if lang == Lang::Kotlin && matches!(node.kind(), "class_declaration" | "object_declaration" | "object_literal") {
        let line = text[..at].rsplit('\n').next().unwrap_or_default();
        if line.rsplit_once(" by ").is_some_and(|(_, after)| !after.contains('{')) {
            return "Delegate";
        }
    }
    match lang {
        Lang::Kotlin => kotlin(node, text, target),
        Lang::Java => java(node, text, target, declarations),
        _ => None,
    }
    .unwrap_or(UNCLASSIFIED)
}

fn ancestors(node: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(node.parent(), |n| n.parent())
}

fn has_ancestor(node: Node, kind: &str) -> bool {
    ancestors(node).any(|n| n.kind() == kind)
}

/// `node`'s parent's first named child is `node`.
fn first_of_parent(node: Node) -> bool {
    node.parent().and_then(|p| p.named_child(0)) == Some(node)
}

fn kotlin(node: Node, text: &str, target: Target) -> Option<&'static str> {
    if has_ancestor(node, "import_header") {
        return Some("Usage in import");
    }
    if has_ancestor(node, "package_header") {
        return Some("Package directive");
    }
    let parent = node.parent()?;
    if parent.kind() == "callable_reference" && parent.named_child(parent.named_child_count().saturating_sub(1) as u32) == Some(node) {
        return Some("Callable reference");
    }
    let in_type = parent.kind() == "user_type";
    let callee = kotlin_callee(node);
    let target = match target {
        Target::Unknown if in_type => Target::Class,
        Target::Unknown if callee.is_some() => Target::Function,
        Target::Unknown => Target::Variable,
        t => t,
    };
    match target {
        Target::Class => kotlin_class(node, in_type, callee.is_some()),
        Target::Object => kotlin_variable(node, text),
        Target::Function => {
            if has_ancestor(node, "delegation_specifier") {
                return Some("Supertype");
            }
            let call = callee?;
            // `super.f()`: a navigation whose receiver is `super`.
            let receiver = call.named_child(0).filter(|c| c.kind() == "navigation_expression").and_then(|n| n.named_child(0));
            Some(if receiver.is_some_and(|r| r.kind() == "super_expression") { "Delegate to super method" } else { "Function call" })
        }
        Target::Variable | Target::Unknown => kotlin_variable(node, text),
    }
}

/// The call whose callee `node` names: `f()`, `a.f()`, `a?.f()`.
fn kotlin_callee(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    let callee = match parent.kind() {
        "call_expression" => node,
        "navigation_suffix" => {
            let navigation = parent.parent().filter(|n| n.kind() == "navigation_expression")?;
            (navigation.named_child(navigation.named_child_count() as u32 - 1) == Some(parent)).then_some(navigation)?
        }
        _ => return None,
    };
    let call = callee.parent().filter(|c| c.kind() == "call_expression")?;
    (call.named_child(0) == Some(callee)).then_some(call)
}

fn kotlin_class(node: Node, in_type: bool, called: bool) -> Option<&'static str> {
    if !in_type {
        if called {
            return Some(if has_ancestor(node, "delegation_specifier") { "Supertype" } else { "New instance creation" });
        }
        // `Foo.bar`, `Foo.Nested`, `a.b.Foo.bar`: the class as a qualifier.
        let parent = node.parent()?;
        if parent.kind() == "navigation_expression" && first_of_parent(node) {
            return Some("Nested class/object");
        }
        if parent.kind() == "navigation_suffix"
            && let Some(qualified) = parent.parent().filter(|n| n.kind() == "navigation_expression")
            && qualified.parent().is_some_and(|outer| outer.kind() == "navigation_expression" && outer.named_child(0) == Some(qualified))
        {
            return Some("Nested class/object");
        }
        return None;
    }
    // `super<Foo>.f()`.
    if ancestors(node).take(3).any(|n| n.kind() == "super_expression") {
        return Some("Super type qualifier");
    }
    // The outermost type the name is part of (`List<Foo>?` is Foo's type
    // projection, not the property's type).
    let mut ty = node.parent()?;
    loop {
        let parent = ty.parent()?;
        match parent.kind() {
            "type_projection" | "type_arguments" => return Some("Type parameter"),
            "user_type" | "nullable_type" | "parenthesized_type" | "type_reference" | "non_nullable_type" => ty = parent,
            _ => break,
        }
    }
    let holder = ty.parent()?;
    Some(match holder.kind() {
        "variable_declaration" => {
            let property = holder.parent().filter(|p| p.kind() == "property_declaration");
            let local = property.and_then(|p| p.parent()).is_some_and(|scope| !matches!(scope.kind(), "class_body" | "source_file" | "enum_class_body"));
            if local { "Local variable declaration" } else { "Class/object property type" }
        }
        "receiver_type" => "Extension receiver type",
        "function_declaration" | "getter" | "setter" | "anonymous_function" => "Function return types",
        "type_parameter" | "type_constraint" => "Type constraint",
        "delegation_specifier" | "explicit_delegation" => "Supertype",
        "constructor_invocation" => {
            if has_ancestor(holder, "annotation") {
                "Annotation"
            } else if has_ancestor(holder, "delegation_specifier") {
                "Supertype"
            } else {
                return None;
            }
        }
        "parameter" | "class_parameter" | "function_type_parameters" | "parameter_with_optional_type" | "lambda_parameters" => "Parameter type",
        "check_expression" | "type_test" => "Target type of 'is' operation",
        "as_expression" => "Usage in cast target type",
        "annotation" => "Annotation",
        "type_alias" => "Type alias",
        _ => return None,
    })
}

fn kotlin_variable(node: Node, text: &str) -> Option<&'static str> {
    let parent = node.parent()?;
    // `class A(b: B) : I by b`.
    if parent.kind() == "explicit_delegation" && parent.named_child(parent.named_child_count() as u32 - 1) == Some(node) {
        return Some("Delegate");
    }
    // `f(name = …)`.
    if parent.kind() == "value_argument" && first_of_parent(node) && node.next_sibling().is_some_and(|n| n.kind() == "=") {
        return Some("Named argument");
    }
    // `o.x`: the receiver of a member access (`o.x.y` too).
    if parent.kind() == "navigation_expression" && first_of_parent(node) {
        return Some("Receiver");
    }
    if parent.kind() == "directly_assignable_expression" && first_of_parent(node) && parent.named_child_count() > 1 {
        return Some("Receiver");
    }
    // The assigned name: `x = …`, `o.x = …`, `x += …`.
    let assigned = match parent.kind() {
        "directly_assignable_expression" => Some(parent),
        "navigation_suffix" => parent.parent().filter(|n| n.kind() == "directly_assignable_expression"),
        _ => None,
    };
    if assigned.is_some_and(|a| a.named_child(a.named_child_count() as u32 - 1).is_some_and(|last| last == node || last == parent)) {
        return Some("Value write");
    }
    // `x++`, `--x`.
    let operand = if parent.kind() == "navigation_suffix" { parent.parent()? } else { node };
    if let Some(unary) = operand.parent().filter(|p| matches!(p.kind(), "postfix_expression" | "prefix_expression")) {
        let op = text.get(unary.byte_range()).unwrap_or("");
        if op.starts_with("++") || op.starts_with("--") || op.ends_with("++") || op.ends_with("--") {
            return Some("Value write");
        }
    }
    Some("Value read")
}

fn java(node: Node, text: &str, target: Target, declarations: &[usize]) -> Option<&'static str> {
    if has_ancestor(node, "import_declaration") {
        return Some("Usage in import");
    }
    if has_ancestor(node, "package_declaration") {
        return None;
    }
    let parent = node.parent()?;
    let field = |name: &str| parent.child_by_field_name(name) == Some(node);
    let in_type = node.kind() == "type_identifier" || matches!(parent.kind(), "scoped_type_identifier" | "generic_type");
    let invoked = parent.kind() == "method_invocation" && field("name");
    let target = match target {
        Target::Unknown if in_type => Target::Class,
        Target::Unknown if invoked => Target::Function,
        Target::Unknown => Target::Variable,
        t => t,
    };
    match target {
        Target::Class | Target::Object => java_class(node),
        Target::Function => java_method(node, parent, text, invoked, declarations),
        Target::Variable | Target::Unknown => {
            let accessed = if parent.kind() == "field_access" && field("field") { parent } else { node };
            let holder = accessed.parent()?;
            if holder.kind() == "assignment_expression" && holder.child_by_field_name("left") == Some(accessed) {
                return Some("Value write");
            }
            if holder.kind() == "update_expression" {
                return Some("Value write");
            }
            Some("Value read")
        }
    }
}

/// `JavaUsageTypeProvider.getMethodUsageType`: a call of the method in
/// itself is a Recursion; `super.m(…)` / `other.m(…)` in a method of the
/// same name (an override of what it calls) delegates, "parameters
/// changed" unless its parameters are passed on as they are.
fn java_method(node: Node, call: Node, text: &str, invoked: bool, declarations: &[usize]) -> Option<&'static str> {
    if !invoked {
        return None;
    }
    let container = ancestors(node).find(|n| n.kind() == "method_declaration")?;
    let container_name = container.child_by_field_name("name")?;
    let object = call.child_by_field_name("object");
    if object.is_none_or(|o| o.kind() == "this") && declarations.contains(&container_name.start_byte()) {
        return Some("Recursion");
    }
    let object = object?;
    let source = |n: Node| text.get(n.byte_range()).unwrap_or("");
    if object.kind() == "this" || source(container_name) != source(node) {
        return None;
    }
    let to_super = object.kind() == "super";
    // Another instance's: only an override (IntelliJ asks for a common
    // super method, which the syntax shows as `@Override`).
    let overrides = || {
        let modifiers = (0..container.named_child_count() as u32).filter_map(|i| container.named_child(i)).find(|c| c.kind() == "modifiers");
        modifiers.is_some_and(|m| source(m).split_whitespace().any(|w| w == "@Override"))
    };
    if !to_super && !overrides() {
        return None;
    }
    let names = |list: Option<Node>, kind: &[&str]| -> Vec<Option<String>> {
        let Some(list) = list else { return Vec::new() };
        (0..list.named_child_count() as u32)
            .filter_map(|i| list.named_child(i))
            .filter(|c| !matches!(c.kind(), "line_comment" | "block_comment"))
            .map(|c| if kind.contains(&c.kind()) { c.child_by_field_name("name").map_or_else(|| Some(source(c).to_owned()), |n| Some(source(n).to_owned())) } else { None })
            .collect()
    };
    let parameters = names(container.child_by_field_name("parameters"), &["formal_parameter", "spread_parameter"]);
    let arguments = names(call.child_by_field_name("arguments"), &["identifier"]);
    let delegated = parameters.len() == arguments.len() && parameters.iter().zip(&arguments).all(|(p, a)| p.is_some() && p == a);
    Some(match (to_super, delegated) {
        (true, true) => "Delegate to super method",
        (true, false) => "Delegate to super method, parameters changed",
        (false, true) => "Delegate to another instance method",
        (false, false) => "Delegate to another instance method, parameters changed",
    })
}

fn java_class(node: Node) -> Option<&'static str> {
    let parent = node.parent()?;
    // `Foo.Inner`: the class qualifying a nested one.
    if parent.kind() == "scoped_type_identifier" && first_of_parent(node) {
        return Some("Nested class access");
    }
    if matches!(parent.kind(), "annotation" | "marker_annotation") {
        return Some("Annotation");
    }
    // `Foo.bar()`, `Foo.X`: the class as a qualifier.
    if matches!(parent.kind(), "method_invocation" | "field_access") && parent.child_by_field_name("object") == Some(node) {
        return Some("Class static member access");
    }
    let mut ty = node;
    loop {
        let parent = ty.parent()?;
        match parent.kind() {
            "type_arguments" | "wildcard" => return Some("Type parameter"),
            "scoped_type_identifier" | "generic_type" | "array_type" | "type_list" => ty = parent,
            _ => break,
        }
    }
    let holder = ty.parent()?;
    let typed = |name: &str| holder.child_by_field_name(name) == Some(ty);
    Some(match holder.kind() {
        "superclass" | "super_interfaces" | "extends_interfaces" => "Usage in extends/implements clause",
        "permits" => "Usage in permits clause",
        "throws" => "Method throws list",
        "cast_expression" => "Usage in cast target type",
        // `o instanceof Foo f`, `case Foo f ->`: a pattern's type.
        "instanceof_expression" if holder.child_by_field_name("name").is_some() => "Pattern",
        "type_pattern" | "record_pattern" => "Pattern",
        "instanceof_expression" => "Usage in instanceof",
        "class_literal" => "Usage in .class",
        "object_creation_expression" if (0..holder.named_child_count() as u32).filter_map(|i| holder.named_child(i)).any(|c| c.kind() == "class_body") => "New anonymous inheritor creation",
        "object_creation_expression" => "New instance creation",
        "array_creation_expression" => "New array creation",
        "formal_parameter" | "spread_parameter" if typed("type") || holder.kind() == "spread_parameter" => "Method parameter declaration",
        "catch_type" => "Catch clause parameter declaration",
        "enhanced_for_statement" | "local_variable_declaration" => "Local variable declaration",
        "field_declaration" | "constant_declaration" => "Field declaration",
        "method_declaration" if typed("type") => "Method return type",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(lang: Lang, text: &str, word: &str, target: Target) -> Vec<&'static str> {
        let tree = super::super::symbols::parse(lang, text).unwrap();
        text.match_indices(word)
            .filter(|(i, _)| {
                let before = text[..*i].chars().next_back();
                let after = text[i + word.len()..].chars().next();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
            })
            .map(|(i, _)| usage_type(lang, &tree, text, i, target, &[]))
            .collect()
    }

    #[test]
    fn kotlin_functions_are_calls_references_and_imports() {
        let text = "import a.load\nclass A : B() {\n    override fun run() {\n        load()\n        repo.load(1)\n        val f = ::load\n        super.load()\n    }\n}\n";
        assert_eq!(types(Lang::Kotlin, text, "load", Target::Function), ["Usage in import", "Function call", "Function call", "Callable reference", "Delegate to super method"]);
    }

    #[test]
    fn kotlin_properties_are_read_written_or_receivers() {
        let text = "class A {\n    var count = 0\n    fun f(o: A) {\n        count = 1\n        o.count = 2\n        count += 3\n        count++\n        println(count)\n        count.inc()\n        val x = o.count\n    }\n}\n";
        assert_eq!(types(Lang::Kotlin, text, "count", Target::Variable)[1..], ["Value write", "Value write", "Value write", "Value write", "Value read", "Receiver", "Value read"]);
    }

    #[test]
    fn kotlin_classes_by_where_the_type_is() {
        let text = "import a.Foo\nclass X : Foo(), Bar {\n    val p: Foo = Foo()\n    fun Foo.ext(q: Foo): Foo {\n        val l: List<Foo> = emptyList()\n        val m: Foo? = x as Foo\n        if (y is Foo) {}\n        Foo.make()\n        return q\n    }\n}\n";
        assert_eq!(
            types(Lang::Kotlin, text, "Foo", Target::Class),
            [
                "Usage in import",
                "Supertype",
                "Class/object property type",
                "New instance creation",
                "Extension receiver type",
                "Parameter type",
                "Function return types",
                "Type parameter",
                "Local variable declaration",
                "Usage in cast target type",
                "Target type of 'is' operation",
                "Nested class/object",
            ]
        );
    }

    #[test]
    fn kotlin_unknown_targets_are_guessed_from_the_syntax() {
        let text = "fun g() {\n    val a: Foo = Foo()\n    a.x\n}\n";
        assert_eq!(types(Lang::Kotlin, text, "Foo", Target::Unknown), ["Local variable declaration", "Function call"]);
    }

    #[test]
    fn java_uses_by_intellij_s_java_usage_types() {
        let text = "import a.Foo;\nclass X extends Foo {\n    Foo f;\n    Foo m(Foo p) throws Foo {\n        Foo l = (Foo) x;\n        if (y instanceof Foo) {}\n        new Foo();\n        Foo.make();\n        Object c = Foo.class;\n        return null;\n    }\n}\n";
        assert_eq!(
            types(Lang::Java, text, "Foo", Target::Class),
            [
                "Usage in import",
                "Usage in extends/implements clause",
                "Field declaration",
                "Method return type",
                "Method parameter declaration",
                "Method throws list",
                "Local variable declaration",
                "Usage in cast target type",
                "Usage in instanceof",
                "New instance creation",
                "Class static member access",
                "Usage in .class",
            ]
        );
        let text = "class X {\n    int f;\n    void m(X o) {\n        f = 1;\n        o.f = 2;\n        f++;\n        use(f);\n        run();\n        super.run();\n    }\n}\n";
        assert_eq!(types(Lang::Java, text, "f", Target::Variable)[1..], ["Value write", "Value write", "Value write", "Value read"]);
        // `super.run()` in `m`: not an override of `run`, so nothing.
        assert_eq!(types(Lang::Java, text, "run", Target::Function), [UNCLASSIFIED, UNCLASSIFIED]);
    }

    #[test]
    fn java_recursion_delegation_nesting_and_patterns() {
        let text = "class W extends B {\n    @Override\n    void run(int a, int b) {\n        run(a, b);\n        super.run(a, b);\n        super.run(b, a);\n        inner.run(a, b);\n        inner.run(1, b);\n        this.run(a, b);\n    }\n}\n";
        let tree = super::super::symbols::parse(Lang::Java, text).unwrap();
        let declaration = text.find("run(int").unwrap();
        let uses: Vec<_> = text.match_indices("run(").skip(1).map(|(i, _)| usage_type(Lang::Java, &tree, text, i, Target::Function, &[declaration])).collect();
        assert_eq!(
            uses,
            [
                "Recursion",
                "Delegate to super method",
                "Delegate to super method, parameters changed",
                "Delegate to another instance method",
                "Delegate to another instance method, parameters changed",
                "Recursion",
            ]
        );
        // Not an override: another instance's call is nothing.
        let text = "class W {\n    void run() {\n        inner.run();\n    }\n}\n";
        assert_eq!(types(Lang::Java, text, "run", Target::Function)[1..], [UNCLASSIFIED]);
        let text = "class X {\n    void m(Object o) {\n        if (o instanceof Foo f) {}\n        switch (o) { case Foo g -> {} default -> {} }\n        new Foo() { };\n        Foo.Inner i = null;\n    }\n}\n";
        assert_eq!(types(Lang::Java, text, "Foo", Target::Class), ["Pattern", "Pattern", "New anonymous inheritor creation", "Nested class access"]);
    }

    #[test]
    fn kotlin_objects_named_arguments_delegates_and_qualifiers() {
        let text = "object Obj { fun f() {} }\nfun g() {\n    Obj.f()\n    val o = Obj\n    a.b.Obj.f()\n}\n";
        assert_eq!(types(Lang::Kotlin, text, "Obj", Target::Object)[1..], ["Receiver", "Value read", "Value read"]);
        let text = "class C {\n    fun g() {\n        a.b.Foo.make()\n        super<Foo>.run()\n    }\n}\n";
        assert_eq!(types(Lang::Kotlin, text, "Foo", Target::Class), ["Nested class/object", "Super type qualifier"]);
        let text = "class A(val b: B) : I by b {\n    fun h(size: Int) {}\n    fun k() { h(size = b.n) }\n}\n";
        assert_eq!(types(Lang::Kotlin, text, "b", Target::Variable)[1..], ["Delegate", "Receiver"]);
        assert_eq!(types(Lang::Kotlin, text, "size", Target::Variable)[1..], ["Named argument"]);
    }
}
