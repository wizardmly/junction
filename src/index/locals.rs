//! Local names: parameters, local variables, lambda and loop variables,
//! Kotlin / Swift constructor properties. The symbol index only knows
//! declarations a file exports; these resolve from the file's own syntax
//! tree, as IntelliJ does: Ctrl+click on a use goes to its declaration, on
//! the declaration it lists the uses in its scope.

use super::symbols::NodeAt;
use tree_sitter::Node;

use super::lang::Lang;
use super::{context_parameters, pattern_variables, symbols};

/// What the identifier at an offset is, locally.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    /// Byte offset of the declaring identifier.
    pub decl: usize,
    /// The identifier at the offset is the declaration itself.
    pub on_decl: bool,
    /// Byte offsets of every use in the declaration's scope (not the
    /// declaration).
    pub uses: Vec<usize>,
    /// A class member (Kotlin `class A(val x: Int)`, not a parameter
    /// without `val` or `var`): used outside the class too, so Find Usages
    /// searches the project.
    pub member: bool,
    /// Java's or Kotlin's `T` (see [`super::type_parameters`]).
    pub type_parameter: bool,
}

impl Local {
    /// Its uses, and where doc comments name it.
    pub fn uses_and_docs(&self, lang: Lang, text: &str) -> Vec<usize> {
        let docs = super::nav::name_at(lang, text, self.decl).map(|(word, _)| super::doc_references::uses_of_local(lang, text, &word, self.decl));
        self.uses.iter().copied().chain(docs.unwrap_or_default()).collect()
    }
}

/// Identifier node kinds that can name a local.
fn is_ident(kind: &str) -> bool {
    // Kotlin's `"$x"`: a use in a string template.
    matches!(kind, "identifier" | "simple_identifier" | "shorthand_property_identifier_pattern" | "interpolated_identifier")
}

/// Nodes wrapping a declared name on its way up to the declaration
/// (`*p`, `a[]`, `&r`, `(x, y)`, Swift's `let x` pattern).
fn is_wrapper(kind: &str) -> bool {
    matches!(
        kind,
        "pointer_declarator" | "array_declarator" | "reference_declarator" | "init_declarator" | "tuple_pattern" | "pattern"
            | "value_binding_pattern" | "mut_pattern" | "reference_pattern" | "expression_list" | "pattern_list" | "tuple_pattern_list"
            | "list_splat_pattern" | "typed_parameter" | "default_parameter" | "typed_default_parameter" | "object_pattern"
            | "array_pattern" | "assignment_pattern" | "variable_declarator" | "multi_variable_declaration" | "inferred_parameters"
            | "lambda_parameters" | "binding_pattern"
    )
}

/// Nodes whose (first) identifier declares a local.
fn is_binding(kind: &str) -> bool {
    matches!(
        kind,
        "parameter" | "class_parameter" | "formal_parameter" | "variable_declaration" | "variable_declarator" | "init_declarator"
            | "parameter_declaration" | "optional_parameter_declaration" | "variadic_parameter_declaration" | "catch_formal_parameter"
            | "enhanced_for_statement" | "let_declaration" | "closure_parameters" | "short_var_declaration" | "range_clause"
            | "var_spec" | "required_parameter" | "optional_parameter" | "lambda_parameter" | "formal_parameters" | "parameters"
            | "initialized_variable_definition" | "initialized_identifier" | "catch_block" | "catch_clause" | "catch_parameter"
            | "for_statement" | "for_in_statement" | "for_expression" | "if_let_expression" | "let_condition" | "property_declaration"
            | "lambda_function_type_parameters" | "method_parameter" | "self_parameter" | "local_variable_declaration"
            | "lexical_declaration" | "variable_declaration_list" | "assignment" | "arrow_function" | "resource" | "match_pattern"
            | "inferred_parameters" | "lambda_parameters" | "typed_parameter" | "default_parameter" | "for_in_clause"
            | "var_declaration" | "simple_parameter" | "constructor_param"
    )
}

/// Where a local's name is visible: the nearest of these around its declaration.
fn is_scope(kind: &str) -> bool {
    matches!(
        kind,
        "function_declaration" | "function_definition" | "method_declaration" | "constructor_declaration" | "function_item"
            | "closure_expression" | "lambda_literal" | "lambda_expression" | "arrow_function" | "function_expression"
            | "method_definition" | "func_literal" | "function_signature_item" | "init_declaration" | "secondary_constructor"
            | "anonymous_function" | "lambda" | "block" | "compound_statement" | "statements" | "function_body" | "statement_block"
            | "for_statement" | "enhanced_for_statement" | "for_expression" | "for_in_statement" | "catch_block" | "catch_clause"
            | "match_arm" | "if_expression" | "if_statement" | "while_statement" | "class_declaration" | "class_body"
            | "method_definition_body" | "local_function_statement" | "getter" | "setter" | "subscript_declaration"
            | "list_comprehension" | "generator_expression" | "dictionary_comprehension" | "set_comprehension"
            | "function_literal" | "method_signature"
    )
}

/// A function's parameters are visible in its whole body, not only after
/// them: they bind at the function, whatever their order in the text.
fn binds_whole_scope(binding: &str) -> bool {
    matches!(
        binding,
        "parameter" | "class_parameter" | "formal_parameter" | "parameter_declaration" | "optional_parameter_declaration"
            | "variadic_parameter_declaration" | "required_parameter" | "optional_parameter" | "formal_parameters" | "parameters"
            | "closure_parameters" | "lambda_parameter" | "method_parameter" | "simple_parameter" | "constructor_param"
            | "typed_parameter" | "default_parameter" | "inferred_parameters" | "lambda_parameters"
    )
}

/// A node kind that declares a function's (or lambda's) parameter.
pub fn is_parameter(kind: &str) -> bool {
    binds_whole_scope(kind) && !matches!(kind, "formal_parameters" | "parameters" | "closure_parameters" | "lambda_parameters" | "inferred_parameters")
}

/// The declaration node an identifier names, when it declares a local.
fn binding_of(node: Node) -> Option<Node> {
    if let Some(pattern) = pattern_variables::pattern(node) {
        return Some(pattern);
    }
    if is_bare_parameter(node) {
        return Some(node);
    }
    let mut cur = node;
    let mut parent = node.parent()?;
    while is_wrapper(parent.kind()) && !is_binding(parent.kind()) {
        cur = parent;
        parent = parent.parent()?;
    }
    if !is_binding(parent.kind()) {
        // `int x = …` reaches its declaration through init_declarator /
        // variable_declarator, which are bindings themselves.
        return None;
    }
    // The value side of `x = y`, `let a = b`: only the name side binds.
    for field in ["value", "right", "default_value", "type", "body", "condition", "initializer"] {
        if parent.child_by_field_name(field).is_some_and(|v| v.id() == cur.id() || v.start_byte() <= cur.start_byte() && cur.end_byte() <= v.end_byte()) {
            return None;
        }
    }
    match parent.kind() {
        // Only the first name is the declared one: `x: T = y`, `for (x in y)`.
        "variable_declaration" | "parameter" | "class_parameter" | "formal_parameter" | "catch_block" | "lambda_parameter"
        | "for_statement" | "for_in_statement" | "for_expression" | "enhanced_for_statement" | "simple_parameter" | "property_declaration"
        | "initialized_variable_definition" | "catch_clause" | "method_parameter" | "for_in_clause" => {
            (first_ident(parent)?.id() == node.id()).then_some(parent)
        }
        // `a = 1` binds in Python only, and only the left side.
        "assignment" => parent.child_by_field_name("left").filter(|l| l.start_byte() <= node.start_byte() && node.end_byte() <= l.end_byte()).map(|_| parent),
        _ => Some(parent),
    }
}

/// Java's `x -> …`, JavaScript's `x => …`, and Kotlin's `fun(x) { … }`,
/// which the grammar wants a type in: the name is all there is.
fn is_bare_parameter(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        "lambda_expression" => parent.child_by_field_name("parameters") == Some(node),
        "arrow_function" => parent.child_by_field_name("parameter") == Some(node),
        "ERROR" => node.kind() == "simple_identifier" && parent.parent().is_some_and(|p| p.kind() == "function_value_parameters" && p.parent().is_some_and(|f| f.kind() == "anonymous_function")),
        _ => false,
    }
}

/// Whether `node` is in the value a declaration starts with (`let x =
/// x(1)`: the outer `x`), where the name isn't bound yet.
fn in_own_value(binding: Node, node: Node) -> bool {
    ["value", "initializer", "right", "default_value"]
        .iter()
        .any(|f| binding.child_by_field_name(f).is_some_and(|v| v.start_byte() <= node.start_byte() && node.end_byte() <= v.end_byte()))
}

/// How wide the scope is in which `at` sees a declaration (its name, the
/// declaration, its scope), None when it doesn't: the narrowest one counts.
fn width_at((ident, binding, scope): &(Node, Node, Node), at: Node, text: &str) -> Option<usize> {
    if pattern_variables::is_pattern(*binding) {
        if ident.id() == at.id() {
            return Some(0);
        }
        let seen = pattern_variables::seen_in(*binding);
        return seen.iter().filter(|r| r.start <= at.start_byte() && at.end_byte() <= r.end).map(|r| r.len()).min();
    }
    let holds = |outer: Node| outer.start_byte() <= at.start_byte() && at.end_byte() <= outer.end_byte();
    if !holds(*scope) || in_own_value(*binding, at) {
        return None;
    }
    let width = scope.end_byte() - scope.start_byte();
    if binding.kind() == "variable_declaration" && scope.kind() != "class_body" {
        // Kotlin's `val a = a(1)`.
        let property = binding.parent().filter(|p| p.kind() == "property_declaration" && holds(*p) && at.start_byte() >= binding.end_byte());
        return property.is_none().then_some(width);
    }
    // Kotlin's `class A(b: C) { val b = b.d() }`: what isn't a property is
    // seen where the class is initialized only, over the members.
    if binding.kind() != "class_parameter" || symbols::binding_keyword(*binding, text).is_some() {
        return Some(width);
    }
    let around: Vec<Node> = std::iter::successors(Some(at), |n| n.parent()).take_while(|n| n.id() != scope.id()).collect();
    let Some(body) = around.last().filter(|n| n.kind().ends_with("class_body")) else { return Some(width) };
    let initializes = around.iter().rev().nth(1).is_some_and(|member| match member.kind() {
        "anonymous_initializer" => true,
        "property_declaration" => !around.iter().rev().nth(2).is_some_and(|n| matches!(n.kind(), "getter" | "setter")),
        _ => false,
    });
    initializes.then(|| body.end_byte() - body.start_byte() - 1)
}

/// The first identifier under a node, skipping modifiers and annotations.
fn first_ident(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(
            child.kind(),
            "modifiers" | "annotation" | "parameter_modifiers" | "parameter_modifier" | "type_annotation" | "user_type" | "attribute"
                | "binding_pattern_kind" | "mutable_specifier" | "value_binding_pattern" | "final_builtin" | "const_builtin" | "inferred_type"
        ) {
            continue;
        }
        if is_ident(child.kind()) {
            return Some(child);
        }
        if is_wrapper(child.kind()) || matches!(child.kind(), "variable_declaration" | "simple_identifier") {
            if let Some(found) = first_ident(child) {
                return Some(found);
            }
        }
        // A type or expression comes before the name only in C-like
        // declarations, which name through `declarator` fields.
        if !matches!(child.kind(), "type_identifier" | "scoped_type_identifier" | "primitive_type" | "type") && !child.kind().ends_with("_type") {
            return None;
        }
    }
    None
}

fn scope_of(binding: Node) -> Option<Node> {
    let mut cur = binding.parent()?;
    loop {
        if is_scope(cur.kind()) {
            return Some(cur);
        }
        cur = cur.parent()?;
    }
}

/// A member access (`x.name`, C's `x->name`), not a local.
fn is_member_access(lang: Lang, text: &str, start: usize) -> bool {
    let before = &text[..super::nav::code_before(text, start)];
    (before.ends_with('.') && !before.ends_with("..")) || before.ends_with("->") && matches!(lang, Lang::C | Lang::Cpp | Lang::ObjC) || before.ends_with("::")
}

/// The `x` of Kotlin's `x::member`, which the grammar reads as a type: it
/// can be a parameter or local.
fn is_reference_receiver(node: Node) -> bool {
    node.kind() == "type_identifier" && node.parent().is_some_and(|p| p.kind() == "callable_reference") && node.next_sibling().is_some_and(|s| s.kind() == "::")
}

fn collect<'t>(node: Node<'t>, word: &str, text: &str, out: &mut Vec<Node<'t>>) {
    if is_ident(node.kind()) || is_reference_receiver(node) {
        if node.utf8_text(text.as_bytes()).is_ok_and(|t| t == word) {
            out.push(node);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect(child, word, text, out);
    }
}

/// A local completion lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visible {
    pub name: String,
    pub param: bool,
    /// Kotlin: `Some(true)` for a `val` (or a loop variable), `Some(false)`
    /// for a `var`; IntelliJ draws the two differently.
    pub read_only: Option<bool>,
    /// Its type as written, or as its initializer shows it plainly (a
    /// literal, a constructor call); None when that takes inference.
    pub ty: Option<String>,
}

/// The locals visible at `offset`, nearest scope first. For completion.
pub fn visible(lang: Lang, text: &str, offset: usize) -> Vec<Visible> {
    symbols::parse(lang, text).map(|tree| visible_in(lang, &tree, text, offset)).unwrap_or_default()
}

/// [`visible`] in `text`, parsed as `tree`.
pub fn visible_in(lang: Lang, tree: &tree_sitter::Tree, text: &str, offset: usize) -> Vec<Visible> {
    // Only locals whose scope holds `offset` count, so only the outermost
    // such scopes need walking, not the whole file.
    let mut scopes: Vec<Node> = Vec::new();
    outer_scopes(tree.root_node(), offset, &mut scopes);
    let mut idents: Vec<Node> = Vec::new();
    for scope in scopes {
        collect_all(scope, &mut idents);
    }
    // A class's constructor is in no scope walked so far.
    let at = if lang == Lang::Kotlin { tree.root_node().node_at(offset.saturating_sub(1), offset) } else { None };
    for class in std::iter::successors(at, |n| n.parent()).filter(|n| n.kind() == "class_declaration") {
        let mut cursor = class.walk();
        if let Some(constructor) = class.named_children(&mut cursor).find(|c| c.kind() == "primary_constructor") {
            collect_all(constructor, &mut idents);
        }
    }
    // (scope size, local): smaller scopes are nearer.
    let mut found: Vec<(usize, Visible)> = Vec::new();
    for ident in idents {
        if ident.start_byte() <= offset && offset <= ident.end_byte() {
            continue;
        }
        let Some(binding) = binding_of(ident) else { continue };
        let Some(scope) = scope_of(binding) else { continue };
        let is_pattern = pattern_variables::is_pattern(binding);
        if is_pattern && !pattern_variables::seen_in(binding).iter().any(|r| r.start <= offset && offset <= r.end) {
            continue;
        }
        if !is_pattern && !(scope.start_byte() <= offset && offset <= scope.end_byte()) {
            continue;
        }
        // A class's members are its symbols, not locals, but for the
        // constructor's plain parameters where the class is initialized.
        let initializing = |at| binding.kind() == "class_parameter" && symbols::binding_keyword(binding, text).is_none() && width_at(&(ident, binding, scope), at, text).is_some();
        if matches!(scope.kind(), "class_declaration" | "class_body") && !at.is_some_and(initializing) {
            continue;
        }
        if ident.start_byte() > offset && !binds_whole_scope(binding.kind()) {
            continue;
        }
        let Ok(name) = ident.utf8_text(text.as_bytes()) else { continue };
        let read_only = if lang == Lang::Kotlin { kotlin_read_only(binding, text) } else { None };
        let ty = if matches!(lang, Lang::Kotlin | Lang::Java) {
            declared_type(binding, text).or_else(|| initializer(binding).and_then(|v| plain_type(lang, v, text)))
        } else {
            None
        };
        found.push((scope.end_byte() - scope.start_byte(), Visible { name: name.to_owned(), param: binding == ident || is_parameter(binding.kind()), read_only, ty }));
    }
    if lang == Lang::Kotlin && context_parameters::mentioned(text) {
        let seen = context_parameters::declared(tree, text).into_iter().filter(|(_, on)| on.start_byte() <= offset && offset <= on.end_byte());
        found.extend(seen.map(|(p, on)| (on.end_byte() - on.start_byte(), Visible { name: text[p.name].to_owned(), param: true, read_only: None, ty: Some(p.ty) })));
    }
    if lang == Lang::Kotlin {
        if let Some(lambda) = implicit_it_lambda(tree.root_node(), text, offset) {
            found.push((lambda.end_byte() - lambda.start_byte(), Visible { name: "it".to_owned(), param: true, read_only: Some(true), ty: None }));
        }
    }
    found.sort_by_key(|f| f.0);
    let mut seen = std::collections::HashSet::new();
    found.into_iter().filter(|f| seen.insert(f.1.name.clone())).map(|(_, v)| v).collect()
}

/// The standard library's functions whose lambda takes one parameter, the
/// implicit `it` (Kotlin's collections, Flow's, the scope functions').
const ONE_PARAMETER_LAMBDAS: &[&str] = &[
    "let", "also", "takeIf", "takeUnless", "forEach", "onEach", "map", "mapNotNull", "flatMap", "flatMapLatest", "filter", "filterNot", "filterIsInstance", "any", "all", "none", "first", "firstOrNull", "last", "lastOrNull", "find", "findLast", "single", "singleOrNull", "count", "sortedBy", "sortedByDescending", "sortBy", "sortByDescending", "groupBy", "associateBy", "associateWith", "associate", "sumOf", "maxBy", "maxByOrNull", "minBy", "minByOrNull", "maxOf", "minOf", "distinctBy", "partition", "takeWhile", "dropWhile", "indexOfFirst", "indexOfLast", "removeAll", "retainAll", "removeIf", "collect", "collectLatest", "mapLatest", "transform", "onSuccess", "onFailure", "getOrElse", "use", "repeat", "ifEmpty", "chunked", "windowed", "zipWithNext", "mapIndexedNotNull",
];

/// The innermost lambda around `offset` whose parameter is the implicit
/// `it`: no parameters of its own, passed to one of
/// [`ONE_PARAMETER_LAMBDAS`] (IntelliJ knows the function's type; this
/// knows the usual ones).
fn implicit_it_lambda<'t>(root: Node<'t>, text: &str, offset: usize) -> Option<Node<'t>> {
    let mut node = root.node_at(offset, offset)?;
    loop {
        if node.kind() == "lambda_literal" && node.start_byte() < offset && offset < node.end_byte() {
            let mut cursor = node.walk();
            let explicit = node.children(&mut cursor).any(|c| matches!(c.kind(), "lambda_parameters" | "->"));
            if !explicit {
                return one_parameter_call(node, text).then_some(node);
            }
        }
        node = node.parent()?;
    }
}

/// Whether `lambda` is passed to a function taking a one-parameter lambda.
fn one_parameter_call(lambda: Node, text: &str) -> bool {
    let call = std::iter::successors(lambda.parent(), |n| n.parent()).take(4).find(|n| n.kind() == "call_expression");
    let Some(callee) = call.and_then(|c| c.named_child(0)) else { return false };
    let name_node = match callee.kind() {
        "simple_identifier" => Some(callee),
        "navigation_expression" => callee.named_child((callee.named_child_count() as u32).saturating_sub(1)).and_then(|suffix| {
            let mut cursor = suffix.walk();
            let found = suffix.named_children(&mut cursor).find(|c| c.kind() == "simple_identifier");
            found
        }),
        _ => None,
    };
    name_node.is_some_and(|n| ONE_PARAMETER_LAMBDAS.contains(&&text[n.byte_range()]))
}

/// The type a Kotlin / Java local or parameter declares: `x: Foo`,
/// `Foo x`. Java's `var` declares none.
fn declared_type(binding: Node, text: &str) -> Option<String> {
    let is_type = |k: &str| k.ends_with("_type") && k != "inferred_type" || matches!(k, "type_identifier" | "generic_type" | "scoped_type_identifier");
    if pattern_variables::is_pattern(binding) {
        return pattern_variables::written_type(binding).map(|ty| squeeze(&text[ty.byte_range()])).filter(|ty| ty != "var");
    }
    let mut cursor = binding.walk();
    let own = binding.named_children(&mut cursor).find(|c| matches!(c.kind(), "user_type" | "nullable_type" | "function_type" | "parenthesized_type" | "non_nullable_type"));
    let java = binding
        .child_by_field_name("type")
        .or_else(|| if matches!(binding.kind(), "variable_declarator") { binding.parent()?.child_by_field_name("type") } else { None })
        .filter(|t| is_type(t.kind()));
    let ty = squeeze(own.or(java)?.utf8_text(text.as_bytes()).ok()?);
    (ty != "var").then_some(ty)
}

/// The value a local starts with: Kotlin's `val x = value` (not a
/// delegate's `by`), Java's `x = value`.
fn initializer(binding: Node) -> Option<Node> {
    if let Some(value) = binding.child_by_field_name("value") {
        return Some(value);
    }
    let property = binding.parent().filter(|p| binding.kind() == "variable_declaration" && p.kind() == "property_declaration")?;
    let mut cursor = property.walk();
    let mut after_eq = false;
    for child in property.children(&mut cursor) {
        if after_eq && child.is_named() {
            return Some(child);
        }
        after_eq |= child.kind() == "=";
    }
    None
}

/// The type an initializer shows without inference: a literal's, a
/// constructor call's (Kotlin `Foo(…)`, Java `new Foo<>(…)`), a cast's.
fn plain_type(lang: Lang, value: Node, text: &str) -> Option<String> {
    let src = |n: Node| n.utf8_text(text.as_bytes()).ok();
    let literal = src(value)?;
    let ty = match (lang, value.kind()) {
        (_, "string_literal" | "line_string_literal" | "multi_line_string_literal" | "text_block") => "String".to_owned(),
        (Lang::Kotlin, "integer_literal" | "hex_literal" | "bin_literal") => "Int".to_owned(),
        (Lang::Kotlin, "long_literal") => "Long".to_owned(),
        (Lang::Kotlin, "real_literal") => if literal.ends_with(['f', 'F']) { "Float" } else { "Double" }.to_owned(),
        (Lang::Kotlin, "boolean_literal") => "Boolean".to_owned(),
        (Lang::Kotlin, "character_literal") => "Char".to_owned(),
        (Lang::Kotlin, "as_expression") => squeeze(src(value.named_child(value.named_child_count().checked_sub(1)? as u32)?)?),
        (Lang::Kotlin, "call_expression") => {
            let callee = value.named_child(0)?;
            let name = match callee.kind() {
                "simple_identifier" => src(callee)?,
                "navigation_expression" => src(callee)?.rsplit('.').next()?.trim(),
                _ => return None,
            };
            if !name.starts_with(|c: char| c.is_uppercase()) {
                return None;
            }
            let suffix = value.named_child(1)?;
            let mut cursor = suffix.walk();
            let args = suffix.named_children(&mut cursor).find(|c| c.kind() == "type_arguments").and_then(src).map(squeeze).unwrap_or_default();
            format!("{name}{args}")
        }
        (Lang::Java, "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal") => {
            if literal.ends_with(['l', 'L']) { "long" } else { "int" }.to_owned()
        }
        (Lang::Java, "decimal_floating_point_literal" | "hex_floating_point_literal") => if literal.ends_with(['f', 'F']) { "float" } else { "double" }.to_owned(),
        (Lang::Java, "true" | "false") => "boolean".to_owned(),
        (Lang::Java, "character_literal") => "char".to_owned(),
        (Lang::Java, "object_creation_expression" | "cast_expression") => squeeze(src(value.child_by_field_name("type")?)?).replace("<>", ""),
        _ => return None,
    };
    Some(ty)
}

/// A type's text on one line: `Map<String,\n Int>` is `Map<String, Int>`.
fn squeeze(ty: &str) -> String {
    ty.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A Kotlin local's `val` / `var`: its property declaration's keyword
/// (through a destructuring's parentheses); a `for` loop's variable is a
/// `val`.
fn kotlin_read_only(binding: Node, text: &str) -> Option<bool> {
    let mut node = Some(binding);
    for _ in 0..3 {
        let n = node?;
        match n.kind() {
            "property_declaration" | "class_parameter" => return symbols::binding_keyword(n, text).map(|k| k == "val"),
            "for_statement" => return Some(true),
            _ => node = n.parent(),
        }
    }
    None
}

/// The outermost scopes (not a class's) holding `offset`, ends included.
fn outer_scopes<'t>(node: Node<'t>, offset: usize, out: &mut Vec<Node<'t>>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.start_byte() > offset || child.end_byte() < offset {
            continue;
        }
        if is_scope(child.kind()) && !matches!(child.kind(), "class_declaration" | "class_body") {
            out.push(child);
        } else {
            outer_scopes(child, offset, out);
        }
    }
}

fn collect_all<'t>(node: Node<'t>, out: &mut Vec<Node<'t>>) {
    if is_ident(node.kind()) {
        out.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_all(child, out);
    }
}

/// The name of a named argument (`f(key = 1)`, Swift's and Dart's
/// `f(key: 1)`): the callee's parameter, not a local in scope.
fn is_argument_label(lang: Lang, node: Node, text: &str) -> bool {
    let after = text[node.end_byte()..].trim_start();
    let named = match lang {
        Lang::Kotlin | Lang::Python => after.starts_with('=') && !after.starts_with("=="),
        Lang::Swift | Lang::Dart => after.starts_with(':') && !after.starts_with("::"),
        _ => false,
    };
    named && std::iter::successors(node.parent(), |n| n.parent()).take(2).any(|n| matches!(n.kind(), "value_argument" | "keyword_argument" | "named_argument"))
}

/// Resolves the identifier at `offset` to a local declaration.
pub fn resolve(lang: Lang, text: &str, offset: usize) -> Option<Local> {
    let (mut word, mut range) = super::nav::name_at(lang, text, offset)?;
    // Kotlin's `"$x"`: x.
    if lang == Lang::Kotlin && word.len() > 1 && word.starts_with('$') {
        word.remove(0);
        range.start += 1;
    }
    if is_member_access(lang, text, range.start) {
        return None;
    }
    let tree = symbols::parse(lang, text)?;
    let root = tree.root_node();
    let at = root.node_at(range.start, range.end)?;
    if at.kind().ends_with("_comment") {
        // `@param key`, `[key]`: the parameter of what the comment is about.
        let name = super::doc_references::at(lang, text, &[at.byte_range()], range.start)?;
        let decl = super::doc_references::local(lang, &tree, text, &at.byte_range(), &name)?;
        return resolve(lang, text, decl).map(|local| Local { on_decl: false, ..local });
    }
    if let Some(parameter) = super::type_parameters::resolve(lang, text, at) {
        return Some(parameter);
    }
    // Kotlin's `context(word: T)`: not in the tree.
    let contexts = if lang == Lang::Kotlin && context_parameters::mentioned(text) { context_parameters::declared(&tree, text) } else { Vec::new() };
    let of_context = contexts.iter().find(|(p, _)| p.name == range);
    if of_context.is_none() && (!is_ident(at.kind()) && !is_reference_receiver(at) || is_argument_label(lang, at, text)) {
        return None;
    }
    let mut same: Vec<Node> = Vec::new();
    collect(root, &word, text, &mut same);
    // Declarations visible here, innermost scope first, then the nearest
    // one before the use.
    let bound: Vec<(Node, Node, Node)> = same.iter().filter_map(|ident| binding_of(*ident).and_then(|binding| Some((*ident, binding, scope_of(binding)?)))).collect();
    let mut best: Option<(&(Node, Node, Node), usize)> = None;
    for one in &bound {
        let (ident, binding, _) = one;
        let Some(width) = width_at(one, at, text) else { continue };
        if ident.start_byte() > at.start_byte() && !binds_whole_scope(binding.kind()) {
            continue;
        }
        let better = match best {
            None => true,
            // The declaration itself.
            Some((b, _)) if b.0.id() == at.id() => false,
            _ if ident.id() == at.id() => true,
            Some((b, narrowest)) => width < narrowest || width == narrowest && ident.start_byte() > b.0.start_byte() && ident.start_byte() <= at.start_byte(),
        };
        if better {
            best = Some((one, width));
        }
    }
    let holds = |on: &Node| on.start_byte() <= range.start && range.end <= on.end_byte() && best.is_none_or(|(_, width)| on.end_byte() - on.start_byte() < width);
    if let Some(of) = of_context.or_else(|| contexts.iter().filter(|(p, on)| text[p.name.clone()] == word && holds(on)).min_by_key(|(_, on)| on.end_byte() - on.start_byte())) {
        let hidden = |n: Node, width: usize| is_member_access(lang, text, n.start_byte()) || is_argument_label(lang, n, text) || bound.iter().any(|one| one.0.id() == n.id() || width_at(one, n, text).is_some_and(|w| w < width));
        return Some(Local { decl: of.0.name.start, on_decl: of.0.name == range, uses: context_parameters::uses(of, &same, hidden), member: false, type_parameter: false });
    }
    let own = best?.0;
    let (decl, binding, scope) = *own;
    let uses = same
        .iter()
        .filter(|n| n.id() != decl.id())
        .filter(|n| !is_member_access(lang, text, n.start_byte()))
        // `f(key = key)`: the left one names the callee's parameter.
        .filter(|n| !is_argument_label(lang, **n, text))
        // A nearer declaration of the same name shadows this one.
        .filter(|n| binding_of(**n).is_none())
        .filter(|n| {
            let nearer = |one: &&(Node, Node, Node), width: usize| one.0.id() != decl.id() && (one.0.start_byte() < n.start_byte() || binds_whole_scope(one.1.kind())) && width_at(one, **n, text).is_some_and(|w| w < width);
            width_at(own, **n, text).is_some_and(|width| !bound.iter().any(|one| nearer(&one, width)))
        })
        .map(|n| n.start_byte())
        .collect();
    // `class A(b: C)`: only a parameter.
    let is_property = binding.kind() != "class_parameter" || symbols::binding_keyword(binding, text).is_some();
    let member = is_property && !pattern_variables::is_pattern(binding) && matches!(scope.kind(), "class_declaration" | "class_body");
    Some(Local { decl: decl.start_byte(), on_decl: decl.id() == at.id(), uses, member, type_parameter: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `data`, `value`, `open` are keywords only where one can be written.
    #[test]
    fn soft_keywords_name_locals() {
        for word in ["data", "value", "open", "set", "field", "where", "init", "operator"] {
            for kt in [
                format!("fun f() {{\n    g().map {{ {word} ->\n        {word}.x\n    }}\n}}\n"),
                format!("fun f({word}: A) {{\n    g({word}.x)\n    h({word})\n}}\n"),
                format!("fun f() {{\n    val {word} = 1\n    h({word} + 1)\n}}\n"),
            ] {
                for (at, _) in kt.match_indices(word) {
                    let local = resolve(Lang::Kotlin, &kt, at).unwrap_or_else(|| panic!("{at} {kt}"));
                    assert_eq!((local.decl, local.on_decl), (kt.find(word).unwrap(), at == kt.find(word).unwrap()), "{kt}");
                    assert_eq!(local.uses.len() + 1, kt.matches(word).count(), "{kt}");
                }
            }
        }
    }

    #[test]
    fn a_callable_reference_s_receiver_is_a_local() {
        let kt = "fun f(viewModel: VM) {\n    Effect(\n        x,\n        viewModel::onOpen,\n    )\n    viewModel.load()\n    g(viewModel::class)\n    h(String::length)\n}\n";
        for (at, _) in kt.match_indices("viewModel") {
            let local = resolve(Lang::Kotlin, kt, at).unwrap_or_else(|| panic!("{at}"));
            assert_eq!((local.decl, local.uses.len()), (kt.find("viewModel").unwrap(), 3), "{at}");
        }
        assert!(resolve(Lang::Kotlin, kt, kt.find("String").unwrap()).is_none());
    }

    #[test]
    fn first_after_an_arrow() {
        for (lang, text) in [(Lang::Java, "class A { F f = one -> one.g(one); }\n"), (Lang::Kotlin, "val f = { one: Int -> one.g(one) }\n")] {
            let local = resolve(lang, text, text.find("one.g").unwrap()).unwrap();
            assert_eq!((local.decl, local.uses.len()), (text.find("one").unwrap(), 2));
        }
        for (lang, text) in [(Lang::JavaScript, "const f = one => one.g(one);\n"), (Lang::Kotlin, "val f = v(fun(one) { one.g(one) })\n"), (Lang::Java, "class A { void m() { a(one -> { b(one); return one; }); a(one -> 1); } }\n")] {
            let local = resolve(lang, text, text.rfind("one)").unwrap()).unwrap();
            assert_eq!((local.decl, local.uses.len()), (text.find("one").unwrap(), 2), "{text}");
            let seen = visible(lang, text, text.rfind("one)").unwrap());
            assert!(seen.iter().any(|v| v.name == "one" && v.param), "{seen:?}");
        }
        let text = "int f(struct s *one) { int g = 1; return one->g; }\n";
        assert!(resolve(Lang::C, text, text.find("g; }").unwrap()).is_none());
    }

    #[test]
    fn named_in_a_doc_comment() {
        let text = "/**\n * Adds [a] to [b], not [c] or a.\n * @param a one\n */\nfun <T> add(a: Int, b: T) = a\n";
        let found = resolve(Lang::Kotlin, text, text.find("a one").unwrap()).unwrap();
        assert_eq!((found.decl, found.on_decl), (text.find("a: Int").unwrap(), false));
        let mut all = found.uses_and_docs(Lang::Kotlin, text);
        all.sort();
        assert_eq!(all, [text.find("a] to").unwrap(), text.find("a one").unwrap(), text.len() - 2]);
        assert!(resolve(Lang::Kotlin, text, text.find("c]").unwrap()).is_none());
        assert!(resolve(Lang::Kotlin, text, text.find("a.\n").unwrap()).is_none(), "a word");
        let java = "class Box {\n    /** @param <T> what\n     *  @param all them */\n    <T> void add(T... all) { all[0] = null; }\n}\n";
        let at = |word: &str| java.find(word).unwrap();
        assert_eq!(resolve(Lang::Java, java, at("T> what")).unwrap().decl, at("T> void"));
        assert_eq!(resolve(Lang::Java, java, at("all them")).unwrap().decl, at("all)"));
    }

    #[test]
    fn named_argument_labels_are_not_uses() {
        let text = "fun f(key: Int) {\n    g(key = key, other = key == 1)\n}\n";
        let decl = text.find("key:").unwrap();
        let label = text.find("key =").unwrap();
        let value = text.find("= key,").unwrap() + 2;
        let local = resolve(Lang::Kotlin, text, decl).unwrap();
        assert_eq!(local.uses, vec![value, text.find("key ==").unwrap()]);
        assert!(resolve(Lang::Kotlin, text, label).is_none());
        assert_eq!(resolve(Lang::Kotlin, text, value).unwrap().decl, decl);
        let py = "def f(key):\n    g(key=key)\n";
        let local = resolve(Lang::Python, py, py.find("key)").unwrap()).unwrap();
        assert_eq!(local.uses, vec![py.find("=key").unwrap() + 1]);
    }

    #[test]
    fn not_bound_in_its_own_value() {
        let text = "fn main() {\n    let area = area(3);\n    println!(\"{}\", area);\n}\n";
        // The call is the function's, not the variable's.
        assert!(resolve(Lang::Rust, text, text.find("area(").unwrap()).is_none());
        let local = resolve(Lang::Rust, text, text.find("area =").unwrap()).unwrap();
        assert_eq!(local.uses, [text.find("area);").unwrap()]);
    }

    #[test]
    fn constructor_parameters_hide_members_where_the_class_is_made() {
        let text = "class A(b: C, val d: C) : E(b) {\n    val b = b.x()\n    val f by lazy { b }\n    val g get() = b\n    init { b }\n    fun h() = b\n    fun i(b: C) = b\n}\nclass J(b: C) : E() {\n    fun k() = b\n}\n";
        let on = |n| at(Lang::Kotlin, text, "b", n).map(|(line, _, _)| line);
        assert_eq!(at(Lang::Kotlin, text, "b", 0), Some((0, true, vec![0, 1, 2, 4])));
        assert_eq!(at(Lang::Kotlin, text, "b", 2), Some((1, true, vec![3, 5])));
        assert_eq!([3, 4, 5, 6, 7, 9].map(on), [Some(0), Some(0), Some(1), Some(0), Some(1), Some(6)]);
        // Inherited, not the parameter.
        assert_eq!(on(11), None);
        let text = "fun a() = 1\nfun f() {\n    val a = a()\n    a\n}\n";
        assert_eq!(at(Lang::Kotlin, text, "a", 2), None);
        assert_eq!(at(Lang::Kotlin, text, "a", 1), Some((2, true, vec![3])));
    }

    #[test]
    fn string_template_uses() {
        let text = "fun f() {\n    val n = 1\n    log(\"$n and ${n}\")\n}\n";
        let local = resolve(Lang::Kotlin, text, text.find("n =").unwrap()).unwrap();
        let uses: Vec<usize> = local.uses.clone();
        assert_eq!(uses, [text.find("$n").unwrap() + 1, text.find("{n}").unwrap() + 1]);
        // And back from the template.
        assert_eq!(resolve(Lang::Kotlin, text, text.find("$n").unwrap() + 1).unwrap().decl, text.find("n =").unwrap());
    }

    #[test]
    fn visible_locals() {
        let text = "fun f(size: Int) {\n    val label = 1\n    run { x -> \n    }\n    \n    val later = 2\n}\nfun g(other: Int) {}\n";
        let at = text.find("    \n    val later").unwrap() + 4;
        let names: Vec<String> = visible(Lang::Kotlin, text, at).into_iter().map(|v| v.name).collect();
        assert!(names.contains(&"size".to_owned()) && names.contains(&"label".to_owned()), "{names:?}");
        assert!(!names.contains(&"later".to_owned()) && !names.contains(&"other".to_owned()) && !names.contains(&"x".to_owned()), "{names:?}");
    }

    #[test]
    fn a_one_parameter_lambda_has_it() {
        let text = "fun f(user: User?, items: List<Int>) {\n    user?.let { A }\n    items.forEach { n -> B }\n    Button(onClick = { C })\n    items.filter { it > 0 }.map { D }\n}\n";
        let names = |mark: &str| {
            let at = text.find(mark).unwrap();
            visible(Lang::Kotlin, text, at).into_iter().map(|v| v.name).collect::<Vec<_>>()
        };
        assert_eq!(names("A")[0], "it");
        assert!(!names("B").contains(&"it".to_owned()), "explicit parameter");
        assert!(!names("C").contains(&"it".to_owned()), "a lambda of no parameters");
        assert_eq!(names("D")[0], "it");
    }

    #[test]
    fn kotlin_locals_keep_val_or_var() {
        let text = "fun f(size: Int) {\n    val label = 1\n    var count = 0\n    val (a, b) = pair\n    for (item in items) {\n        \n    }\n}\n";
        let at = text.find("        \n").unwrap() + 8;
        let mut got: Vec<String> = visible(Lang::Kotlin, text, at).into_iter().map(|v| format!("{}:{}:{:?}", v.name, v.param, v.read_only)).collect();
        got.sort();
        assert_eq!(got, ["a:false:Some(true)", "b:false:Some(true)", "count:false:Some(false)", "item:false:Some(true)", "label:false:Some(true)", "size:true:None"]);
    }

    /// (declaration line, on it, use lines) for the `n`th occurrence of `word`.
    fn at(lang: Lang, text: &str, word: &str, n: usize) -> Option<(usize, bool, Vec<usize>)> {
        let offset = text.match_indices(word).filter(|(i, _)| {
            let before = text[..*i].chars().next_back();
            let after = text[i + word.len()..].chars().next();
            !before.is_some_and(super::super::nav::is_word_char) && !after.is_some_and(super::super::nav::is_word_char)
        }).nth(n)?.0;
        let line = |o: usize| text[..o].matches('\n').count();
        let local = resolve(lang, text, offset + 1)?;
        Some((line(local.decl), local.on_decl, local.uses.iter().map(|o| line(*o)).collect()))
    }

    #[test]
    fn kotlin_locals() {
        let src = "class Square(val side: Double) : Base() {\n    fun area(k: Int): Double {\n        val twice = side * k\n        list.forEach { item -> println(item + twice) }\n        return twice\n    }\n}\n";
        assert_eq!(at(Lang::Kotlin, src, "side", 1), Some((0, false, vec![2])));
        assert_eq!(at(Lang::Kotlin, src, "side", 0), Some((0, true, vec![2])));
        assert_eq!(at(Lang::Kotlin, src, "k", 1), Some((1, false, vec![2])));
        assert_eq!(at(Lang::Kotlin, src, "twice", 2), Some((2, false, vec![3, 4])));
        assert_eq!(at(Lang::Kotlin, src, "item", 1), Some((3, false, vec![3])));
        assert_eq!(at(Lang::Kotlin, src, "area", 0), None);
        assert_eq!(at(Lang::Kotlin, src, "list", 0), None);
    }

    #[test]
    fn java_c_rust_locals() {
        let java = "class A {\n  int f(int a, String s) {\n    int b = a + 1;\n    for (String x : list) { use(x, b); }\n    try { } catch (Exception e) { log(e); }\n    return b;\n  }\n}\n";
        assert_eq!(at(Lang::Java, java, "a", 1), Some((1, false, vec![2])));
        assert_eq!(at(Lang::Java, java, "b", 2), Some((2, false, vec![3, 5])));
        assert_eq!(at(Lang::Java, java, "x", 1), Some((3, false, vec![3])));
        assert_eq!(at(Lang::Java, java, "e", 1), Some((4, false, vec![4])));
        let c = "int f(int *p, int n) {\n  int sum = 0;\n  for (int i = 0; i < n; i++) sum += p[i];\n  return sum;\n}\n";
        assert_eq!(at(Lang::C, c, "p", 1), Some((0, false, vec![2])));
        assert_eq!(at(Lang::C, c, "sum", 1), Some((1, false, vec![2, 3])));
        assert_eq!(at(Lang::C, c, "i", 2), Some((2, false, vec![2, 2, 2])));
        let rust = "fn f(v: &[i32], mut n: usize) -> i32 {\n    let (a, b) = (1, 2);\n    let total = v.iter().map(|x| x + a).sum::<i32>();\n    n += 1;\n    total + b\n}\n";
        assert_eq!(at(Lang::Rust, rust, "v", 1), Some((0, false, vec![2])));
        assert_eq!(at(Lang::Rust, rust, "n", 1), Some((0, false, vec![3])));
        assert_eq!(at(Lang::Rust, rust, "b", 1), Some((1, false, vec![4])));
        assert_eq!(at(Lang::Rust, rust, "x", 1), Some((2, false, vec![2])));
        assert_eq!(at(Lang::Rust, rust, "total", 1), Some((2, false, vec![4])));
    }

    #[test]
    fn swift_dart_go_ts_python_locals() {
        let swift = "func f(count: Int) -> Int {\n    let twice = count * 2\n    return twice\n}\n";
        assert_eq!(at(Lang::Swift, swift, "count", 1), Some((0, false, vec![1])));
        assert_eq!(at(Lang::Swift, swift, "twice", 1), Some((1, false, vec![2])));
        let dart = "int f(int a) {\n  var b = a + 1;\n  return b;\n}\n";
        assert_eq!(at(Lang::Dart, dart, "a", 1), Some((0, false, vec![1])));
        assert_eq!(at(Lang::Dart, dart, "b", 1), Some((1, false, vec![2])));
        let go = "func f(a int) int {\n\tb := a + 1\n\tfor i, v := range xs { b += i + v }\n\treturn b\n}\n";
        assert_eq!(at(Lang::Go, go, "a", 1), Some((0, false, vec![1])));
        assert_eq!(at(Lang::Go, go, "b", 1), Some((1, false, vec![2, 3])));
        assert_eq!(at(Lang::Go, go, "v", 1), Some((2, false, vec![2])));
        let ts = "function f(a: number) {\n  const b = a + 1;\n  return [1].map(x => x + b);\n}\n";
        assert_eq!(at(Lang::TypeScript, ts, "a", 1), Some((0, false, vec![1])));
        assert_eq!(at(Lang::TypeScript, ts, "x", 1), Some((2, false, vec![2])));
        assert_eq!(at(Lang::TypeScript, ts, "b", 1), Some((1, false, vec![2])));
        let py = "def f(a, b=1):\n    c = a + b\n    for x in c:\n        print(x)\n    return c\n";
        assert_eq!(at(Lang::Python, py, "a", 1), Some((0, false, vec![1])));
        assert_eq!(at(Lang::Python, py, "c", 1), Some((1, false, vec![2, 4])));
        assert_eq!(at(Lang::Python, py, "x", 1), Some((2, false, vec![3])));
    }
}

#[cfg(test)]
mod initializer_tests {
    use super::*;

    /// The names completion offers as locals at `|`.
    fn at(text: &str) -> Vec<String> {
        let offset = text.find('|').unwrap();
        let mut names: Vec<String> = visible(Lang::Kotlin, &text.replacen('|', "", 1), offset).into_iter().map(|v| v.name).collect();
        names.sort();
        names
    }

    #[test]
    fn a_constructor_parameter_shows_in_initializers_only() {
        let class = |body: &str| format!("class A(store: Store, val kept: Int, n: Int = 1) : Base(n) {{\n{body}\n}}\n");
        for body in ["val a = st|", "val a = st|.load()", "init {\n    st|\n}", "val a = run { st| }", "val o = object : B { fun f() = st| }"] {
            assert!(at(&class(body)).contains(&"store".to_owned()) && !at(&class(body)).contains(&"kept".to_owned()), "{body}: {:?}", at(&class(body)));
        }
        for body in ["fun f() = st|", "fun f() {\n    st|\n}", "val a: Int\n    get() = st|", "class Inner { val a = st| }", "companion object { val a = st| }"] {
            assert!(!at(&class(body)).contains(&"store".to_owned()), "{body}");
        }
    }
}
