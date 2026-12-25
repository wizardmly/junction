//! How IntelliJ's Structure view and File Structure popup write a Kotlin or
//! Java member: a function with its parameter types and return type
//! (`onCreate(Bundle?): Unit`, `get(int): String`), a property or field with
//! its type (`isOffline: Boolean`). Kotlin's renderer
//! (`KotlinFirStructureElementPresentation`) puts `vararg` before a
//! parameter's type and an extension's receiver before the name. Types are
//! as written: one the code leaves to inference isn't shown.

use std::collections::HashMap;

use tree_sitter::Node;

use super::extract_method::{children, descendants};
use super::functional;
use super::kotlin_signature;
use super::lang::Lang;
use super::symbols;
use crate::domain::java_in_kotlin::{Null, shown_type};

/// Each member's text, by the 0-based line of its name and the name.
pub fn member_texts(lang: Lang, text: &str) -> HashMap<(u32, String), String> {
    let mut out = HashMap::new();
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return out;
    }
    let Some(tree) = symbols::parse(lang, text) else { return out };
    // Past an error that swallowed declarations, as the symbols are.
    let recovered = if symbols::misses(lang, text, &tree) { symbols::recovered(lang, text, &tree) } else { None };
    let (text, tree) = match &recovered {
        Some((text, tree)) => (text.as_str(), tree.clone()),
        None => (text, tree),
    };
    let src = |n: Node| squash(&text[n.byte_range()]);
    let mut put = |name: Node, shown: String| {
        out.insert((name.start_position().row as u32, symbols::unquoted(&text[name.byte_range()]).to_owned()), shown);
    };
    for node in descendants(tree.root_node()) {
        match (lang, node.kind()) {
            (Lang::Kotlin, "function_declaration") => {
                let named = children(node);
                let Some(at) = named.iter().position(|c| c.kind() == "simple_identifier") else { continue };
                let Some(params_at) = named.iter().position(|c| c.kind() == "function_value_parameters") else { continue };
                let name = named[at];
                // `fun String.trimmed()`: the receiver's type before the name.
                let receiver = named[..at].iter().rev().find(|c| !matches!(c.kind(), "modifiers" | "type_parameters")).map(|r| format!("{}.", src(*r))).unwrap_or_default();
                let params = kotlin_params(named[params_at], text);
                let returns = match named[params_at + 1..].first() {
                    Some(ty) if !matches!(ty.kind(), "function_body" | "type_constraints") => Some(src(*ty)),
                    // A block body, or none, returns Unit; `= expr` is inferred.
                    Some(body) if body.kind() == "function_body" && !text[body.byte_range()].trim_start().starts_with('{') => None,
                    _ => Some("Unit".to_owned()),
                };
                put(name, format!("{receiver}{}({}){}", src(name), params.join(", "), returns.map(|r| format!(": {r}")).unwrap_or_default()));
            }
            (Lang::Kotlin, "property_declaration") => {
                let Some(var) = children(node).into_iter().find(|c| c.kind() == "variable_declaration") else { continue };
                let named = children(var);
                let Some(name) = named.iter().copied().find(|c| c.kind() == "simple_identifier") else { continue };
                put(name, typed(src(name), named.iter().find(|c| !matches!(c.kind(), "simple_identifier" | "type_modifiers")).map(|t| src(*t))));
            }
            (Lang::Kotlin, "class_parameter") => {
                let named = children(node);
                let Some(at) = named.iter().position(|c| c.kind() == "simple_identifier") else { continue };
                let name = named[at];
                put(name, typed(src(name), named.get(at + 1).filter(|t| t.kind() != "expression" && !t.kind().ends_with("_literal")).map(|t| src(*t))));
            }
            (Lang::Java, "method_declaration" | "constructor_declaration") => {
                let (Some(name), Some(params)) = (node.child_by_field_name("name"), node.child_by_field_name("parameters")) else { continue };
                let types: Vec<String> = children(params)
                    .into_iter()
                    .filter_map(|p| match p.kind() {
                        "formal_parameter" => p.child_by_field_name("type").map(src),
                        "spread_parameter" => children(p).into_iter().find(|c| c.kind() != "modifiers" && c.kind() != "variable_declarator").map(|t| format!("{}...", src(t))),
                        _ => None,
                    })
                    .collect();
                let returns = node.child_by_field_name("type").map(|t| format!(": {}", src(t))).unwrap_or_default();
                put(name, format!("{}({}){returns}", src(name), types.join(", ")));
            }
            (Lang::Java, "field_declaration" | "constant_declaration") => {
                let Some(ty) = node.child_by_field_name("type") else { continue };
                for declarator in children(node).into_iter().filter(|c| c.kind() == "variable_declarator") {
                    if let Some(name) = declarator.child_by_field_name("name") {
                        put(name, format!("{}: {}", src(name), src(ty)));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// How IntelliJ's completion list writes a member: the tail after the name
/// (a function's parameters with their names, `(topicId: String, isChecked:
/// Boolean)`, Kotlin's `vararg ` and ` = ...` for a default, as
/// `CompletionShortNamesRenderer` renders them; Java's `(int index)`) and
/// the type text at the right (the return type, Kotlin's `Unit` for a block
/// body; a property's or field's type). Types are as written, or for one
/// left to inference as its initializer (expression body) shows it: `= 1`,
/// `= Repo<Int>()` (`introduce::kotlin_type`). An extension's receiver type
/// too. By the 0-based line of the name and the name.
///
/// Not what functions declare in their bodies, but for those around `row`;
/// with one, only what is seen there by name alone: the top level and the
/// members of the types around it.
pub fn completion_texts(lang: Lang, text: &str, row: Option<u32>) -> HashMap<(u32, String), CompletionText> {
    let mut out = HashMap::new();
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return out;
    }
    let Some(tree) = symbols::parse(lang, text) else { return out };
    let recovered = if symbols::misses(lang, text, &tree) { symbols::recovered(lang, text, &tree) } else { None };
    let (text, tree) = match &recovered {
        Some((text, tree)) => (text.as_str(), tree.clone()),
        None => (text, tree),
    };
    let src = |n: Node| match lang {
        Lang::Kotlin => short_type(&squash(&text[n.byte_range()])),
        _ => squash(&text[n.byte_range()]),
    };
    let mut put = |name: Node, params: Option<String>, ty: Option<String>, receiver: Option<String>, more: CompletionText| {
        let class_params = class_params(name, text);
        let class_level = match lang {
            Lang::Kotlin => in_companion(name),
            _ => java_static(name),
        };
        let Reach { private, protected, package, internal, hidden, deprecated } = reach(name, text);
        let jvm = if lang == Lang::Kotlin && !more.is_type { Jvm::of(name, text) } else { Jvm::default() };
        out.insert((name.start_position().row as u32, symbols::unquoted(&text[name.byte_range()]).to_owned()), CompletionText { params, ty, receiver, class_level, private, protected, package, internal, hidden, deprecated, class_params, jvm, ..more });
    };
    for node in reachable(tree.root_node(), row) {
        match (lang, node.kind()) {
            (Lang::Kotlin, "function_declaration") => {
                let named = children(node);
                let Some(at) = named.iter().position(|c| c.kind() == "simple_identifier") else { continue };
                let Some(params_at) = named.iter().position(|c| c.kind() == "function_value_parameters") else { continue };
                let returns = match named[params_at + 1..].first() {
                    Some(ty) if !matches!(ty.kind(), "function_body" | "type_constraints") => Some(src(*ty)),
                    // An expression body: the type its expression shows.
                    Some(body) if body.kind() == "function_body" && !text[body.byte_range()].trim_start().starts_with('{') => {
                        body.named_child(0).and_then(|e| super::introduce::kotlin_type(e, text))
                    }
                    _ => Some("Unit".to_owned()),
                };
                let receiver = named[..at].iter().rev().find(|c| !matches!(c.kind(), "modifiers" | "type_parameters")).map(|r| src(*r));
                let params = kotlin_named_params(named[params_at], text);
                let mut more = CompletionText { type_params: type_params(node, text), ..trailing_lambda(&params) };
                if more.trailing.is_some() {
                    more.lambda_names = last_type(named[params_at]).map(|ty| kotlin_signature::parameter_names(&squash(&text[ty.byte_range()]))).unwrap_or_default();
                }
                put(named[at], Some(format!("({})", params.join(", "))), returns, receiver, more);
            }
            (Lang::Kotlin, "property_declaration") => {
                let Some(var) = children(node).into_iter().find(|c| c.kind() == "variable_declaration") else { continue };
                let named = children(var);
                let Some(name) = named.iter().copied().find(|c| c.kind() == "simple_identifier") else { continue };
                // `val String.size: Int`: the receiver comes before the name.
                let receiver = children(node).into_iter().take_while(|c| c.kind() != "variable_declaration").filter(|c| !matches!(c.kind(), "modifiers" | "binding_pattern_kind" | "type_parameters")).last().map(src);
                let written = named.iter().find(|c| !matches!(c.kind(), "simple_identifier" | "type_modifiers")).map(|t| src(*t));
                // Left to inference: the type the initializer shows (a
                // literal's, a constructor call's), as the completion list
                // renders the inferred type; not through a delegate.
                let inferred = || {
                    let mut cursor = node.walk();
                    let eq = node.children(&mut cursor).find(|c| c.kind() == "=")?;
                    super::introduce::kotlin_type(eq.next_named_sibling()?, text)
                };
                put(name, None, written.or_else(inferred), receiver, CompletionText { type_params: type_params(node, text), ..Default::default() });
            }
            (Lang::Kotlin, "class_parameter") => {
                let named = children(node);
                let Some(at) = named.iter().position(|c| c.kind() == "simple_identifier") else { continue };
                put(named[at], None, named.get(at + 1).filter(|t| t.kind() != "expression" && !t.kind().ends_with("_literal")).map(|t| src(*t)), None, Default::default());
            }
            (Lang::Java, "method_declaration") => {
                let (Some(name), Some(params)) = (node.child_by_field_name("name"), node.child_by_field_name("parameters")) else { continue };
                let list: Vec<String> = children(params)
                    .into_iter()
                    .filter_map(|p| match p.kind() {
                        "formal_parameter" => Some(format!("{} {}", p.child_by_field_name("type").map(src)?, p.child_by_field_name("name").map(src)?)),
                        "spread_parameter" => {
                            let named = children(p);
                            let ty = named.iter().find(|c| c.kind() != "modifiers" && c.kind() != "variable_declarator").map(|t| src(*t))?;
                            let name = named.iter().find(|c| c.kind() == "variable_declarator").and_then(|d| d.child_by_field_name("name")).map(src)?;
                            Some(format!("{ty}... {name}"))
                        }
                        _ => None,
                    })
                    .collect();
                let in_kotlin = java_in_kotlin(node, params, text);
                let functional = match &children(params).into_iter().filter(|p| p.kind().ends_with("_parameter") && p.kind() != "receiver_parameter").collect::<Vec<_>>()[..] {
                    [one] if one.kind() == "formal_parameter" => one.child_by_field_name("name").map(src).zip(one.child_by_field_name("type").map(src)).filter(|(_, ty)| functional::may_be(ty)),
                    _ => None,
                };
                put(name, Some(format!("({})", list.join(", "))), node.child_by_field_name("type").map(src), None, CompletionText { type_params: type_params(node, text), in_kotlin, functional, ..Default::default() });
            }
            (Lang::Java, "field_declaration" | "constant_declaration") => {
                let Some(ty) = node.child_by_field_name("type") else { continue };
                for declarator in children(node).into_iter().filter(|c| c.kind() == "variable_declarator") {
                    if let Some(name) = declarator.child_by_field_name("name") {
                        let in_kotlin = Some((None, shown_type(&src(ty), null_of(node, text))));
                        put(name, None, Some(src(ty)), None, CompletionText { in_kotlin, ..Default::default() });
                    }
                }
            }
            // A type: only who can use it.
            (Lang::Kotlin, "class_declaration" | "object_declaration" | "companion_object" | "type_alias") => {
                if let Some(name) = children(node).into_iter().find(|c| c.kind() == "type_identifier") {
                    put(name, None, None, None, CompletionText { is_type: true, ..Default::default() });
                }
            }
            (Lang::Java, "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration") => {
                if let Some(name) = node.child_by_field_name("name") {
                    put(name, None, None, None, CompletionText { is_type: true, ..Default::default() });
                }
            }
            _ => {}
        }
    }
    out
}

/// The nodes of a file that can declare what [`completion_texts`] tells
/// about. Kotlin's lambdas are among them: the parser takes the body of a
/// class it doesn't understand for one.
fn reachable(root: Node, row: Option<u32>) -> Vec<Node> {
    let closed = |node: &Node| {
        let skipped = match node.kind() {
            "function_body" | "anonymous_initializer" | "block" | "constructor_body" | "lambda_expression" => true,
            "class_declaration" | "object_declaration" | "object_literal" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration" => row.is_some(),
            _ => false,
        };
        skipped && !row.is_some_and(|row| (node.start_position().row..=node.end_position().row).contains(&(row as usize)))
    };
    let mut out = Vec::new();
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.is_named() {
            out.push(node);
            if !closed(&node) && cursor.goto_first_child() {
                continue;
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return out;
            }
        }
    }
}

/// A declaration as the completion list shows it (see [completion_texts]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompletionText {
    /// A type, of which the rest says only who can use it.
    pub is_type: bool,
    /// A function's parameters, `(name: Type)`.
    pub params: Option<String>,
    /// Its return type, or a property's type.
    pub ty: Option<String>,
    /// An extension's receiver type.
    pub receiver: Option<String>,
    /// Reached through the type's name (`Repo.MAX`), not an instance: a
    /// Kotlin companion object's member, a Java `static` member (an
    /// interface's fields are).
    pub class_level: bool,
    /// Declared `private`: out of reach outside its class.
    pub private: bool,
    /// Declared `protected`: for the classes below its own, and Java's
    /// package.
    pub protected: bool,
    /// A Java one declared nothing of the kind: for its package.
    pub package: bool,
    /// Declared Kotlin's `internal`: out of reach outside its module.
    pub internal: bool,
    /// `@Deprecated` at the level that leaves it to binaries only.
    pub hidden: bool,
    /// `@Deprecated`, shown crossed out.
    pub deprecated: bool,
    /// A declaration's type parameters, by name, and those of the
    /// class it is in.
    pub type_params: Vec<String>,
    pub class_params: Vec<String>,
    /// A Kotlin function to call with a lambda alone, the parameters before
    /// it having defaults: ` { predicate: (T) -> Boolean }`.
    pub trailing: Option<String>,
    /// The names of that lambda's parameters, where they have some.
    pub lambda_names: Vec<Option<String>>,
    /// The name and type of the parameter that would take the lambda, were
    /// it a functional interface's: `l`, `OnClickListener`
    /// ([`super::functional`] tells).
    pub functional: Option<(String, String)>,
    /// The receiver its last parameter gives the lambda: `RowScope` for
    /// `content: @Composable RowScope.() -> Unit`.
    pub scope: Option<String>,
    /// A Java member's parameters and type as Kotlin code sees them:
    /// `(intent: Intent!)`, `Unit`.
    pub in_kotlin: Option<(Option<String>, String)>,
    /// What a Kotlin member's modifiers say of how Java sees it.
    pub jvm: Jvm,
}

/// What the modifiers of a Kotlin declaration say of what it is for Java
/// (see [`super::light_members`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jvm {
    /// `const`, `@JvmField`: a field without accessors.
    pub field: bool,
    /// `lateinit`: a field too.
    pub lateinit: bool,
    /// `@JvmStatic`.
    pub is_static: bool,
    /// `@JvmOverloads`: once more without each default.
    pub overloads: bool,
    /// `@JvmSynthetic`, or with `reified` type parameters: not for Java.
    pub hidden: bool,
    /// `private set`, `protected set`.
    pub private_set: bool,
    pub protected_set: bool,
    /// What `@JvmName` calls it, and what `@get:JvmName` / `@set:JvmName`
    /// call a property's accessors.
    pub name: Option<String>,
    pub getter: Option<String>,
    pub setter: Option<String>,
}

impl Jvm {
    fn of(name: Node, text: &str) -> Jvm {
        let mut out = Jvm::default();
        let is_declaration = |n: &Node| matches!(n.kind(), "function_declaration" | "property_declaration" | "class_parameter");
        let Some(decl) = std::iter::successors(name.parent(), |n| n.parent()).take(3).find(is_declaration) else { return out };
        let parts = children(decl);
        out.hidden = parts.iter().filter(|c| c.kind() == "type_parameters").any(|c| text[c.byte_range()].contains("reified "));
        for modifier in parts.iter().filter(|c| c.kind() == "modifiers").flat_map(|m| children(*m)) {
            let written = &text[modifier.byte_range()];
            if !modifier.kind().ends_with("annotation") {
                out.field |= written == "const";
                out.lateinit |= written == "lateinit";
                continue;
            }
            let called = || written.split('"').nth(1).map(str::to_owned);
            let annotation = written.trim_start_matches('@').split('(').next().unwrap_or_default().trim();
            let (site, class) = annotation.split_once(':').map_or(("", annotation), |(site, class)| (site.trim(), class.trim()));
            match (site, class.rsplit('.').next().unwrap_or(class)) {
                ("" | "field", "JvmField") => out.field = true,
                ("", "JvmStatic") => out.is_static = true,
                ("", "JvmOverloads") => out.overloads = true,
                ("", "JvmSynthetic") => out.hidden = true,
                ("", "JvmName") => out.name = called(),
                ("get", "JvmName") => out.getter = called(),
                ("set", "JvmName") => out.setter = called(),
                _ => {}
            }
        }
        // The parser puts the accessors after the property.
        if decl.kind() == "property_declaration" {
            let after = std::iter::successors(decl.next_named_sibling(), |n| n.next_named_sibling()).take_while(|n| matches!(n.kind(), "getter" | "setter"));
            for accessor in parts.into_iter().chain(after) {
                let written = children(accessor).into_iter().filter(|c| c.kind() == "modifiers").map(|c| &text[c.byte_range()]).collect::<String>();
                let called = || written.split_once("JvmName").and_then(|(_, rest)| rest.split('"').nth(1)).map(str::to_owned);
                match accessor.kind() {
                    "getter" => out.getter = called().or(out.getter),
                    "setter" => {
                        out.private_set = written.split_whitespace().any(|w| w == "private");
                        out.protected_set = written.split_whitespace().any(|w| w == "protected");
                        out.setter = called().or(out.setter);
                    }
                    _ => {}
                }
            }
        }
        out
    }
}

impl CompletionText {
    /// As a `lang` file's list shows it.
    pub fn seen_from(&self, lang: Lang) -> std::borrow::Cow<'_, CompletionText> {
        match &self.in_kotlin {
            Some((params, ty)) if lang == Lang::Kotlin => std::borrow::Cow::Owned(CompletionText { params: params.clone(), ty: Some(ty.clone()), ..self.clone() }),
            _ => std::borrow::Cow::Borrowed(self),
        }
    }
}

/// What a Java declaration's annotations say of null.
fn null_of(declaration: Node, text: &str) -> Null {
    let modifiers = children(declaration).into_iter().filter(|c| c.kind() == "modifiers");
    modifiers.flat_map(children).map(|a| Null::of(&text[a.byte_range()])).find(|n| *n != Null::Unsaid).unwrap_or_default()
}

/// A Java method's parameters and return type as Kotlin's.
fn java_in_kotlin(method: Node, params: Node, text: &str) -> Option<(Option<String>, String)> {
    let mut list = Vec::new();
    for p in children(params) {
        match p.kind() {
            "formal_parameter" => {
                let (name, ty) = (p.child_by_field_name("name")?, p.child_by_field_name("type")?);
                list.push(format!("{}: {}", &text[name.byte_range()], shown_type(&text[ty.byte_range()], null_of(p, text))));
            }
            "spread_parameter" => {
                let named = children(p);
                let ty = named.iter().find(|c| c.kind() != "modifiers" && c.kind() != "variable_declarator")?;
                let name = named.iter().find(|c| c.kind() == "variable_declarator")?.child_by_field_name("name")?;
                list.push(format!("vararg {}: {}", &text[name.byte_range()], shown_type(&text[ty.byte_range()], null_of(p, text))));
            }
            _ => {}
        }
    }
    let returns = method.child_by_field_name("type")?;
    Some((Some(format!("({})", list.join(", "))), shown_type(&text[returns.byte_range()], null_of(method, text))))
}

/// The names of a declaration's type parameters.
fn type_params(node: Node, text: &str) -> Vec<String> {
    let lists = children(node).into_iter().filter(|c| c.kind() == "type_parameters");
    let params = lists.flat_map(children).filter_map(|p| children(p).into_iter().find(|c| c.kind() == "type_identifier"));
    params.map(|n| text[n.byte_range()].to_owned()).collect()
}

/// The type parameters of the class a member is in.
fn class_params(name: Node, text: &str) -> Vec<String> {
    let mut up = name.parent();
    while let Some(n) = up {
        match n.kind() {
            "class_declaration" | "interface_declaration" | "record_declaration" => return type_params(n, text),
            "object_declaration" | "companion_object" | "object_literal" | "function_body" | "object_creation_expression" => break,
            _ => up = n.parent(),
        }
    }
    Vec::new()
}

/// A Kotlin type as completion writes it (`KaRenderer.withShortNames`,
/// `withoutFunctionTypeParameterNames`): classes without their packages, a
/// function type's parameters without their names.
pub fn short_type(ty: &str) -> String {
    let ty = ty.replace("@UnsafeVariance ", "").replace("@kotlin.internal.NoInfer ", "");
    let mut out = String::with_capacity(ty.len());
    let mut rest = ty.as_str();
    while let Some(c) = rest.chars().next() {
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        if end == 0 {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let (word, after) = rest.split_at(end);
        rest = after;
        if let Some(ty) = after.strip_prefix(": ") {
            rest = ty;
        } else if word.starts_with(char::is_lowercase) && after.strip_prefix('.').is_some_and(|a| a.starts_with(char::is_alphabetic)) {
            // A package: up to its class.
            rest = &after[1..];
        } else {
            out.push_str(word);
        }
    }
    out
}

/// The type of the last of a Kotlin function's parameters.
fn last_type(params: Node) -> Option<Node> {
    let last = children(params).into_iter().rfind(|c| c.kind() == "parameter")?;
    children(last).into_iter().skip_while(|c| c.kind() != "simple_identifier").skip(1).find(|c| c.kind() != "type_modifiers")
}

/// What a function's parameters, as [`kotlin_named_params`] writes them,
/// say of a call with a trailing lambda (`getTrailingFunctionSignature`).
fn trailing_lambda(params: &[String]) -> CompletionText {
    let Some((last, before)) = params.split_last() else { return Default::default() };
    let last = last.strip_suffix(" = ...").unwrap_or(last);
    let Some((name, ty)) = last.split_once(": ").filter(|(name, _)| !name.starts_with("vararg ")) else { return Default::default() };
    if kotlin_signature::function_type(ty).is_none() {
        let functional = functional::may_be(ty) && before.iter().all(|p| p.ends_with(" = ..."));
        return CompletionText { functional: functional.then(|| (name.to_owned(), ty.to_owned())), ..Default::default() };
    }
    // Past its annotations and `suspend`.
    let ty = ty.trim_start_matches('(').split_once("->").map_or("", |(params, _)| params);
    let scope = ty.rfind(".(").map(|dot| ty[..dot].rsplit([' ', '(']).next().unwrap_or_default().split('<').next().unwrap_or_default().to_owned());
    CompletionText { trailing: before.iter().all(|p| p.ends_with(" = ...")).then(|| format!(" {{ {last} }}")), scope: scope.filter(|s| !s.is_empty()), ..Default::default() }
}

/// Whether a Kotlin declaration's nearest enclosing class-like declaration
/// is a companion object.
fn in_companion(name: Node) -> bool {
    let mut up = name.parent().and_then(|decl| decl.parent());
    while let Some(n) = up {
        match n.kind() {
            "companion_object" => return true,
            "class_declaration" | "object_declaration" | "object_literal" | "function_declaration" | "anonymous_function" | "lambda_literal" | "source_file" => return false,
            _ => up = n.parent(),
        }
    }
    false
}

/// What a declaration's modifiers say of who can use it.
#[derive(Default)]
struct Reach {
    private: bool,
    protected: bool,
    package: bool,
    internal: bool,
    hidden: bool,
    deprecated: bool,
}

/// The modifiers of the declaration naming `name` (a function, property,
/// class parameter, method or field).
fn reach(name: Node, text: &str) -> Reach {
    let mut out = Reach::default();
    let mut decl = name.parent();
    while let Some(d) = decl.filter(|d| {
        !matches!(
            d.kind(),
            "function_declaration" | "property_declaration" | "class_parameter" | "method_declaration" | "field_declaration" | "constant_declaration" | "class_declaration" | "object_declaration" | "type_alias" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration"
        )
    }) {
        if matches!(d.kind(), "class_body" | "source_file" | "program") {
            return out;
        }
        decl = d.parent();
    }
    let modifiers = decl.map(children).unwrap_or_default().into_iter().filter(|c| c.kind() == "modifiers");
    // An interface's members are public.
    out.package = decl.is_some_and(|d| {
        matches!(d.kind(), "method_declaration" | "field_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration") || d.kind() == "class_declaration" && d.child_by_field_name("name").is_some()
    }) && !decl.and_then(|d| d.parent()).is_some_and(|b| matches!(b.kind(), "interface_body" | "annotation_type_body"));
    // Java's `private` is a bare token.
    for modifier in modifiers.flat_map(|m| (0..m.child_count()).filter_map(move |i| m.child(i as _))) {
        let word = &text[modifier.byte_range()];
        match word {
            "private" => (out.private, out.package) = (true, false),
            "protected" => (out.protected, out.package) = (true, false),
            "public" => out.package = false,
            "internal" => out.internal = true,
            _ if modifier.kind().ends_with("annotation") => match symbols::deprecation(word) {
                Some(true) => out.hidden = true,
                Some(false) => out.deprecated = true,
                None => {}
            },
            _ => {}
        }
    }
    out
}

/// Whether the Java member whose name this is is static: declared so, or
/// a field of an interface or annotation (implicitly static).
fn java_static(name: Node) -> bool {
    let mut decl = name.parent();
    while let Some(d) = decl.filter(|d| !matches!(d.kind(), "method_declaration" | "field_declaration" | "constant_declaration")) {
        decl = d.parent();
        if matches!(d.kind(), "class_body" | "program") {
            return false;
        }
    }
    let Some(decl) = decl else { return false };
    let fields_of_interface = matches!(decl.kind(), "field_declaration" | "constant_declaration")
        && decl.parent().is_some_and(|b| matches!(b.kind(), "interface_body" | "annotation_type_body"));
    let declared = children(decl).iter().any(|c| c.kind() == "modifiers" && {
        let mut cursor = c.walk();
        let found = c.children(&mut cursor).any(|m| m.kind() == "static");
        found
    });
    fields_of_interface || declared
}

/// A Kotlin function's parameters as completion writes them: `name: Type`,
/// `vararg ` before a vararg, ` = ...` after one with a default.
fn kotlin_named_params(list: Node, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut vararg = false;
    for child in children(list) {
        match child.kind() {
            "parameter_modifiers" => vararg = text[child.byte_range()].split_whitespace().any(|w| w == "vararg"),
            "parameter" => {
                let named = children(child);
                let Some(at) = named.iter().position(|c| c.kind() == "simple_identifier") else { continue };
                let ty = named[at + 1..].iter().find(|c| c.kind() != "type_modifiers").map(|t| short_type(&squash(&text[t.byte_range()]))).unwrap_or_default();
                let name = &text[named[at].byte_range()];
                // The default value follows the parameter node: `= expr`.
                let default = child.next_sibling().is_some_and(|n| n.kind() == "=");
                out.push(format!("{}{name}: {ty}{}", if vararg { "vararg " } else { "" }, if default { " = ..." } else { "" }));
                vararg = false;
            }
            _ => {}
        }
    }
    out
}

/// A Kotlin function's parameter types, `vararg` before a vararg's.
fn kotlin_params(list: Node, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut vararg = false;
    for child in children(list) {
        match child.kind() {
            "parameter_modifiers" => vararg = text[child.byte_range()].split_whitespace().any(|w| w == "vararg"),
            "parameter" => {
                let named = children(child);
                // IntelliJ shows the type element, without its annotations.
                let ty = named.iter().skip_while(|c| c.kind() != "simple_identifier").skip(1).find(|c| c.kind() != "type_modifiers").map(|t| squash(&text[t.byte_range()])).unwrap_or_default();
                out.push(if vararg { format!("vararg {ty}") } else { ty });
                vararg = false;
            }
            _ => {}
        }
    }
    out
}

fn typed(name: String, ty: Option<String>) -> String {
    match ty {
        Some(ty) => format!("{name}: {ty}"),
        None => name,
    }
}

/// A type written over several lines, on one.
pub(super) fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").replace("< ", "<").replace(" >", ">").replace("( ", "(").replace(" )", ")")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(texts: &HashMap<(u32, String), String>, line: u32, name: &str) -> Option<String> {
        texts.get(&(line, name.to_owned())).cloned()
    }

    #[test]
    fn completion_writes_parameters_with_names_and_the_type_at_the_right() {
        let kt = "class Vm {\n    val feed: StateFlow<Feed> = flow\n    val inferred = 1\n    fun update(topicId: String, isChecked: Boolean) {}\n    fun load(vararg ids: Int, force: Boolean = false): List<Int> = ids.toList()\n    fun short() = 1\n}\nfun String.twice(): String = this + this\nval String.size: Int get() = length\n";
        let texts = completion_texts(Lang::Kotlin, kt, None);
        let get = |line: u32, name: &str| {
            let t = texts.get(&(line, name.to_owned())).cloned().unwrap();
            (t.params, t.ty, t.receiver)
        };
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(get(1, "feed"), (None, some("StateFlow<Feed>"), None));
        assert_eq!(get(2, "inferred"), (None, some("Int"), None));
        assert_eq!(get(3, "update"), (some("(topicId: String, isChecked: Boolean)"), some("Unit"), None));
        assert_eq!(get(4, "load"), (some("(vararg ids: Int, force: Boolean = ...)"), some("List<Int>"), None));
        assert_eq!(get(5, "short"), (some("()"), some("Int"), None));
        assert_eq!(get(7, "twice"), (some("()"), some("String"), some("String")));
        assert_eq!(get(8, "size"), (None, some("Int"), some("String")));
        // Inferred from what the initializer shows; nothing where it doesn't.
        let kt = "class Vm {\n    val repo = Repo<Int>(1)\n    var name = \"a\" + 1\n    val lazyOne by lazy { 1 }\n    val other = load()\n    private val big = 1L * 2\n    fun make() = Repo()\n}\n";
        let texts = completion_texts(Lang::Kotlin, kt, None);
        let ty = |line: u32, name: &str| texts[&(line, name.to_owned())].ty.clone();
        assert_eq!(ty(1, "repo"), some("Repo<Int>"));
        assert_eq!(ty(2, "name"), some("String"));
        assert_eq!(ty(3, "lazyOne"), None);
        assert_eq!(ty(4, "other"), None);
        assert_eq!(ty(5, "big"), some("Long"));
        assert_eq!(ty(6, "make"), some("Repo"));
        let java = "class A {\n    int count;\n    String get(int index, String... rest) { return null; }\n}\n";
        let texts = completion_texts(Lang::Java, java, None);
        assert_eq!(texts[&(1, "count".to_owned())], CompletionText { ty: some("int"), package: true, in_kotlin: Some((None, "Int".to_owned())), ..Default::default() });
        assert_eq!(texts[&(2, "get".to_owned())], CompletionText { params: some("(int index, String... rest)"), ty: some("String"), package: true, in_kotlin: Some((some("(index: Int, vararg rest: String!)"), "String!".to_owned())), ..Default::default() });
    }

    #[test]
    fn kotlin_members() {
        let src = "class A(val repo: Repo, other: Int) {\n    val offline: Boolean = false\n    val inferred = 1\n    override fun onCreate(state: Bundle?) {}\n    fun sum(vararg xs: Int, f: (Int) -> String): Map<String,\n        Int> = TODO()\n    fun guess(x: Int) = x\n    fun String.trimmed(): String = trim()\n}\n";
        let texts = member_texts(Lang::Kotlin, src);
        assert_eq!(at(&texts, 0, "repo").as_deref(), Some("repo: Repo"));
        assert_eq!(at(&texts, 1, "offline").as_deref(), Some("offline: Boolean"));
        assert_eq!(at(&texts, 2, "inferred").as_deref(), Some("inferred"));
        assert_eq!(at(&texts, 3, "onCreate").as_deref(), Some("onCreate(Bundle?): Unit"));
        assert_eq!(at(&texts, 4, "sum").as_deref(), Some("sum(vararg Int, (Int) -> String): Map<String, Int>"));
        assert_eq!(at(&texts, 6, "guess").as_deref(), Some("guess(Int)"));
        assert_eq!(at(&texts, 7, "trimmed").as_deref(), Some("String.trimmed(): String"));
    }

    #[test]
    fn kotlin_composable_parameters_show_their_function_types() {
        let src = "@Composable\nfun Bar(\n    icon: @Composable () -> Unit,\n    label: @Composable (() -> Unit)? = null,\n    content: @Composable RowScope.() -> Unit,\n) {}\n";
        let texts = member_texts(Lang::Kotlin, src);
        assert_eq!(at(&texts, 1, "Bar").as_deref(), Some("Bar(() -> Unit, (() -> Unit)?, RowScope.() -> Unit): Unit"));
    }

    #[test]
    fn java_members() {
        let src = "class A {\n    private int count, total;\n    A(String name) {}\n    String get(int i, String... rest) { return null; }\n}\n";
        let texts = member_texts(Lang::Java, src);
        assert_eq!(at(&texts, 1, "count").as_deref(), Some("count: int"));
        assert_eq!(at(&texts, 1, "total").as_deref(), Some("total: int"));
        assert_eq!(at(&texts, 2, "A").as_deref(), Some("A(String)"));
        assert_eq!(at(&texts, 3, "get").as_deref(), Some("get(int, String...): String"));
    }
}
