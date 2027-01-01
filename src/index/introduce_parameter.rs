//! Introduce Parameter's view of the syntax tree (Kotlin and Java): the
//! expression and the function it's in, the function's parameters and the
//! members it uses (a local variable can't go along), its occurrences in
//! the function, and the function's calls in a file.

use crate::domain::keep_comments::{self, Comments};
use std::ops::Range;

use tree_sitter::Node;

use super::extract_method::{children, descendants, inside, is_function, is_reference, java_decls, kotlin_decls, kotlin_type};
use super::lang::Lang;
use super::symbols;
use crate::domain::introduce_parameter::{CallSite, ParameterPlan, StatementSite};
use crate::domain::introduce_variable::NameSource;

const NOT_AN_EXPRESSION: &str = "Selected block should represent an expression";
const NO_FUNCTION: &str = "Cannot introduce parameter: the expression is not in a function";

pub(super) fn params_node<'t>(lang: Lang, function: Node<'t>) -> Option<Node<'t>> {
    match lang {
        Lang::Kotlin => children(function).into_iter().find(|c| c.kind() == "function_value_parameters"),
        _ => function.child_by_field_name("parameters"),
    }
}

pub(super) fn function_name(lang: Lang, function: Node, text: &str) -> String {
    match lang {
        Lang::Kotlin => children(function).into_iter().find(|c| c.kind() == "simple_identifier").map(|c| text[c.byte_range()].to_owned()).unwrap_or_default(),
        _ => function.child_by_field_name("name").map(|c| text[c.byte_range()].to_owned()).unwrap_or_default(),
    }
}

fn normalized(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Introduce Parameter for the selection; the plan and where the name
/// comes from.
pub fn plan(lang: Lang, text: &str, selection: Range<usize>) -> Result<(ParameterPlan, NameSource), String> {
    plan_with(lang, text, selection, &|_| Vec::new())
}

/// [`plan`], with the texts of the project's classes by simple name, so a
/// Java field declared in a superclass finds its getter there.
pub fn plan_with(lang: Lang, text: &str, selection: Range<usize>, classes: super::catches::Classes) -> Result<(ParameterPlan, NameSource), String> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return Err("Introduce Parameter works in Kotlin and Java files".into());
    }
    let tree = symbols::parse(lang, text).ok_or(NOT_AN_EXPRESSION)?;
    let root = tree.root_node();
    // The selected expression, or the innermost one at the caret.
    let selected = &text[selection.clone()];
    let range = if selected.trim().is_empty() {
        super::introduce::expressions_at(lang, text, selection.clone())?.into_iter().next().ok_or(NOT_AN_EXPRESSION)?
    } else {
        let start = selection.start + (selected.len() - selected.trim_start().len());
        start..selection.start + selected.trim_end().len()
    };
    let node = super::introduce::expression_node(lang, root, text, range).ok_or(NOT_AN_EXPRESSION)?;
    let mut function = node;
    while !is_function(lang, function) {
        function = function.parent().ok_or(NO_FUNCTION)?;
    }
    let params_node = params_node(lang, function).ok_or(NO_FUNCTION)?;
    if inside(&node.byte_range(), &params_node.byte_range()) {
        return Err(NO_FUNCTION.into());
    }
    let decls = match lang {
        Lang::Kotlin => kotlin_decls(function, text),
        _ => java_decls(function, text),
    };
    // The function's own parameters, in order.
    let is_param = |d: &super::extract_method::Decl| d.scope == function.byte_range() && inside(&(d.at..d.at), &params_node.byte_range());
    let params: Vec<&super::extract_method::Decl> = decls.iter().filter(|d| is_param(d)).collect();
    let resolve = |name: &str, at: usize| decls.iter().filter(|d| d.name == name && d.at <= at && inside(&(at..at), &d.scope)).max_by_key(|d| d.at);
    let mut uses = Vec::new();
    let mut members = Vec::new();
    let base = node.start_byte();
    for n in descendants(node).into_iter().filter(|n| is_reference(lang, *n, text)) {
        let name = text[n.byte_range()].trim_start_matches('$');
        let rel = n.start_byte() - base..n.end_byte() - base;
        match resolve(name, n.start_byte()) {
            Some(d) if is_param(d) => uses.push((rel, params.iter().position(|p| p.name == d.name).unwrap_or(0))),
            Some(d) if !inside(&(d.at..d.at), &node.byte_range()) => return Err(format!("Cannot introduce parameter: the expression uses local variable '{}'", d.name)),
            Some(_) => {}
            // A member (a field, a method of the class); classes and constants are left alone.
            None if name.starts_with(|c: char| c.is_lowercase()) => members.push(rel),
            None => {}
        }
    }
    // The function's `this`, not a nested lambda's, object's or class's.
    let nested = |n: Node| {
        let mut p = n.parent();
        while let Some(x) = p {
            if x.id() == node.id() || x.id() == function.id() {
                return false;
            }
            if matches!(x.kind(), "lambda_literal" | "anonymous_function" | "object_literal" | "class_declaration" | "class_body") {
                return true;
            }
            p = x.parent();
        }
        false
    };
    let this_refs: Vec<Range<usize>> = descendants(node)
        .into_iter()
        .filter(|n| match lang {
            Lang::Kotlin => n.kind() == "this_expression" && &text[n.byte_range()] == "this",
            _ => n.kind() == "this",
        })
        .filter(|n| n.id() == node.id() || !nested(*n))
        .map(|n| n.start_byte() - base..n.end_byte() - base)
        .collect();
    // Its occurrences in the function body.
    let wanted = (node.kind(), normalized(&text[node.byte_range()]));
    let mut occurrences: Vec<Range<usize>> = descendants(function)
        .into_iter()
        .filter(|n| !inside(&n.byte_range(), &params_node.byte_range()) && n.kind() == wanted.0 && normalized(&text[n.byte_range()]) == wanted.1)
        .map(|n| n.byte_range())
        .collect();
    occurrences.sort_by_key(|r| r.start);
    occurrences.dedup_by(|a, b| inside(a, b));
    let selected_ix = occurrences.iter().position(|r| *r == node.byte_range()).unwrap_or(0);
    let ty = match lang {
        Lang::Kotlin => kotlin_type(node, text, &|name| params.iter().find(|p| p.name == name).map(|p| p.ty.clone()).unwrap_or_default()),
        _ => super::introduce::java_type(node, text).or_else(|| (uses.len() == 1 && node.kind() == "identifier").then(|| params[uses[0].1].ty.clone())).unwrap_or_default(),
    };
    let plan = ParameterPlan {
        function: function_name(lang, function, text),
        expression: text[node.byte_range()].to_owned(),
        occurrences,
        selected: selected_ix,
        params_close: params_node.end_byte() - 1,
        params: params.iter().map(|p| p.name.clone()).collect(),
        uses,
        members,
        this_refs,
        ty,
        taken: decls.iter().map(|d| d.name.clone()).collect(),
        block: None,
        delegate: (lang == Lang::Java).then(|| delegate_site(function, text)).flatten(),
        fields: if lang == Lang::Java { java_fields(node, function, text, classes) } else { Vec::new() },
        class_range: std::iter::successors(Some(function), |n| n.parent()).filter(|n| n.parent().is_some_and(|p| p.kind() == "program")).map(|n| n.byte_range()).next().unwrap_or(0..text.len()),
        package: crate::domain::debugger::package_of(text),
    };
    Ok((plan, super::introduce::name_source(lang, node, text)))
}

/// A Java class body's fields that have a getter in it: (name, getter,
/// access); `inherited` leaves out private ones (a subclass can't use
/// them) and counts protected as package access.
fn class_fields(class: Node, text: &str, inherited: bool) -> Vec<(String, String, crate::domain::introduce_parameter::Access)> {
    use crate::domain::introduce_parameter::Access;
    let members = children(class);
    let getter_of = |field: &str, ty: &str| {
        let cap: String = field.chars().take(1).flat_map(char::to_uppercase).chain(field.chars().skip(1)).collect();
        let names = if ty == "boolean" { vec![format!("is{cap}"), format!("get{cap}")] } else { vec![format!("get{cap}")] };
        names.into_iter().find(|n| {
            members.iter().any(|m| {
                m.kind() == "method_declaration"
                    && m.child_by_field_name("name").is_some_and(|x| &text[x.byte_range()] == n)
                    && m.child_by_field_name("parameters").is_some_and(|ps| ps.named_child_count() == 0)
            })
        })
    };
    let mut fields = Vec::new();
    for m in members.iter().filter(|m| m.kind() == "field_declaration") {
        let modifiers = children(*m).into_iter().find(|c| c.kind() == "modifiers").map(|c| &text[c.byte_range()]).unwrap_or("");
        let words: Vec<&str> = modifiers.split_whitespace().collect();
        let access = if words.contains(&"private") {
            if inherited {
                continue;
            }
            Access::Private
        } else if words.contains(&"public") {
            Access::Public
        } else {
            Access::Package
        };
        let ty = m.child_by_field_name("type").map(|t| &text[t.byte_range()]).unwrap_or("");
        for d in children(*m).into_iter().filter(|d| d.kind() == "variable_declarator") {
            if let Some(name) = d.child_by_field_name("name").map(|x| text[x.byte_range()].to_owned()) {
                if let Some(getter) = getter_of(&name, ty) {
                    fields.push((name, getter, access));
                }
            }
        }
    }
    fields
}

/// The fields of the Java method's class used in the expression (`rate`,
/// `this.rate`) that have a getter (`getRate()`, `isReady()` for a
/// boolean, no parameters), as IntelliJ's `Util.anyFieldsWithGettersPresent`.
fn java_fields(expression: Node, function: Node, text: &str, classes: super::catches::Classes) -> Vec<crate::domain::introduce_parameter::FieldUse> {
    use super::catches::{bare_type, find_class, Finder};
    use crate::domain::introduce_parameter::FieldUse;
    let Some(class) = function.parent().filter(|p| matches!(p.kind(), "class_body" | "enum_body")) else { return Vec::new() };
    // name, getter, access: the class's own fields, then its superclasses'
    // (not private ones), the nearest declaration winning.
    let mut fields = class_fields(class, text, false);
    let finder = Finder { classes, own: text };
    let mut superclass = class.parent().and_then(|c| c.child_by_field_name("superclass")).and_then(|s| s.named_child(0)).map(|s| (finder.qualify(bare_type(&text[s.byte_range()]), text), text.to_owned()));
    for _ in 0..8 {
        let Some((name, context)) = superclass.take() else { break };
        let Some(source) = finder.class_text(&name, &context) else { break };
        let Some(tree) = symbols::parse(Lang::Java, &source) else { break };
        let Some(node) = find_class(tree.root_node(), &source, name.rsplit('.').next().unwrap_or(&name)) else { break };
        let Some(body) = node.child_by_field_name("body") else { break };
        for field in class_fields(body, &source, true) {
            if !fields.iter().any(|(f, _, _)| *f == field.0) {
                fields.push(field);
            }
        }
        superclass = node.child_by_field_name("superclass").and_then(|s| s.named_child(0)).map(|s| (finder.qualify(bare_type(&source[s.byte_range()]), &source), source.clone()));
    }
    if fields.is_empty() {
        return Vec::new();
    }
    let decls = java_decls(function, text);
    let local = |name: &str, at: usize| decls.iter().any(|d| d.name == name && d.at <= at && inside(&(at..at), &d.scope));
    let base = expression.start_byte();
    let mut out = Vec::new();
    for n in descendants(expression) {
        let (name, range) = match n.kind() {
            "identifier" if is_reference(Lang::Java, n, text) && !local(&text[n.byte_range()], n.start_byte()) => (&text[n.byte_range()], n.byte_range()),
            "field_access" if n.child_by_field_name("object").is_some_and(|o| o.kind() == "this") => match n.child_by_field_name("field") {
                Some(f) => (&text[f.byte_range()], n.byte_range()),
                None => continue,
            },
            _ => continue,
        };
        // Not written: `rate = …`, `rate++`.
        if super::extract_method::is_assigned(Lang::Java, n, text) {
            continue;
        }
        if let Some((_, getter, access)) = fields.iter().find(|(f, _, _)| f == name) {
            out.push(FieldUse { range: range.start - base..range.end - base, getter: getter.clone(), access: *access });
        }
    }
    out
}

/// Where an overload delegating to a Java method goes, and what it copies.
fn delegate_site(function: Node, text: &str) -> Option<crate::domain::introduce_parameter::DelegateSite> {
    let body = function.child_by_field_name("body")?;
    let start = function.start_byte();
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let indent: String = text[line_start..start].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    // One step: the body's first line's indent past the declaration's.
    let unit = text[body.start_byte()..body.end_byte()]
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && l.starts_with(indent.as_str()))
        .map(|l| l[indent.len()..].chars().take_while(|c| *c == ' ' || *c == '\t').collect::<String>())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| "    ".into());
    let constructor = function.kind() == "constructor_declaration";
    let returns = !constructor && function.child_by_field_name("type").is_some_and(|t| t.kind() != "void_type");
    let overrides = children(function)
        .into_iter()
        .filter(|c| c.kind() == "modifiers")
        .flat_map(children)
        .filter(|a| matches!(a.kind(), "marker_annotation" | "annotation") && matches!(a.child_by_field_name("name").map(|n| &text[n.byte_range()]), Some("Override" | "java.lang.Override")))
        .map(|a| {
            let end = a.end_byte() + text[a.end_byte()..].len() - text[a.end_byte()..].trim_start().len();
            a.start_byte()..end
        })
        .collect();
    Some(crate::domain::introduce_parameter::DelegateSite {
        start,
        header: text[start..body.start_byte()].trim_end().to_owned(),
        indent,
        unit,
        returns,
        constructor,
        overrides,
    })
}

/// Keeps only the calls of the function whose name is on `line` of the
/// file `declaration`, not of another function of its name (another
/// class's method), as far as the index tells: what Change Signature,
/// Inline Function and Introduce Parameter update.
pub struct OurCalls {
    pub index: Option<std::sync::Arc<std::sync::RwLock<super::store::ProjectIndex>>>,
    pub declaration: String,
    pub line: u32,
    pub name: String,
}

impl OurCalls {
    /// The declarations overriding it, or that it overrides (path, line, column).
    pub fn overrides(&self) -> Vec<(String, u32, u32)> {
        let Some(index) = self.index.as_ref().and_then(|i| i.read().ok()) else { return Vec::new() };
        super::nav::SameSymbol::new(&index, &self.declaration, self.line, &self.name).map(|mut same| same.overrides()).unwrap_or_default()
    }

    pub fn keep(&self, path: &str, text: &str, calls: Vec<CallSite>) -> Vec<CallSite> {
        let Some(index) = self.index.as_ref().and_then(|i| i.read().ok()) else { return calls };
        let Some(mut same) = super::nav::SameSymbol::new(&index, &self.declaration, self.line, &self.name) else { return calls };
        calls.into_iter().filter(|c| same.other_at(path, text, c.name_range.start).is_none()).collect()
    }
}

/// A Java type's simple name: `A` in `A`, `A<B>`, `p.A`.
fn type_name(ty: Node) -> Option<Node> {
    match ty.kind() {
        "type_identifier" => Some(ty),
        "generic_type" => children(ty).into_iter().next().and_then(type_name),
        "scoped_type_identifier" => children(ty).into_iter().filter(|c| c.kind() == "type_identifier").last(),
        _ => None,
    }
}

/// A Kotlin call's `(…)` arguments: the name when named, and the value.
fn kotlin_arguments(args: Node, text: &str) -> Vec<(Option<String>, String)> {
    children(args)
        .into_iter()
        .filter(|a| a.kind() == "value_argument")
        .map(|a| {
            let parts = children(a);
            let named = parts.first().filter(|p| p.kind() == "simple_identifier" && p.next_sibling().is_some_and(|s| s.kind() == "=")).map(|p| text[p.byte_range()].to_owned());
            (named, parts.last().map(|p| text[p.byte_range()].to_owned()).unwrap_or_default())
        })
        .collect()
}

/// The comments around each argument of the list from `open` to `close`,
/// and the indent of the line it opens on.
fn argument_comments(lang: Lang, root: Node, text: &str, open: usize, close: usize) -> (Vec<Comments>, String) {
    let line = text[..open].rfind('\n').map_or(0, |i| i + 1);
    let indent = text[line..open].chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
    let list = descendants(root).into_iter().find(|n| n.start_byte() == open && n.end_byte() == close + 1 && matches!(n.kind(), "value_arguments" | "argument_list"));
    let Some(list) = list else { return (Vec::new(), indent) };
    let items: Vec<Range<usize>> = children(list)
        .into_iter()
        .filter(|a| if lang == Lang::Kotlin { a.kind() == "value_argument" } else { !a.kind().ends_with("comment") })
        .map(|a| a.start_byte() - open - 1..a.end_byte() - open - 1)
        .collect();
    (keep_comments::of_items(&text[open + 1..close], &items), indent)
}

/// The calls of `function` in a file, with `params` arguments (Kotlin's
/// may leave defaults out).
pub fn call_sites(lang: Lang, text: &str, function: &str, params: usize) -> Vec<CallSite> {
    let Some(tree) = symbols::parse(lang, text) else { return Vec::new() };
    let mut out = Vec::new();
    for n in descendants(tree.root_node()) {
        let site = match lang {
            Lang::Kotlin if n.kind() == "call_expression" => {
                let named = children(n);
                let (Some(callee), Some(suffix)) = (named.first(), named.iter().find(|c| c.kind() == "call_suffix")) else { continue };
                let (name_node, receiver) = match callee.kind() {
                    "simple_identifier" => (*callee, None),
                    "navigation_expression" => {
                        let parts = children(*callee);
                        let (Some(target), Some(last)) = (parts.first(), parts.last()) else { continue };
                        let Some(id) = children(*last).into_iter().find(|c| c.kind() == "simple_identifier") else { continue };
                        let receiver = text[target.byte_range()].to_owned();
                        (id, (receiver != "this").then_some(receiver))
                    }
                    _ => continue,
                };
                let name = &text[name_node.byte_range()];
                let parts = children(*suffix);
                let args = parts.iter().find(|c| c.kind() == "value_arguments");
                let lambda = parts.iter().find(|c| c.kind() == "annotated_lambda").map(|l| l.byte_range());
                // `run { … }`: no parentheses, the lambda alone.
                let (args_open, args_close) = match (args, &lambda) {
                    (Some(a), _) => (a.start_byte(), a.end_byte() - 1),
                    (None, Some(_)) => {
                        let end = parts.iter().find(|c| c.kind() == "type_arguments").map_or(callee.end_byte(), |t| t.end_byte());
                        (end, end)
                    }
                    (None, None) => continue,
                };
                let values = args.map(|a| kotlin_arguments(*a, text)).unwrap_or_default();
                let passed = values.len() + usize::from(lambda.is_some());
                let lambda_text = lambda.clone().map(|l| text[l].to_owned()).unwrap_or_default();
                (name == function && passed <= params && (lambda.is_none() || params > 0)).then(|| CallSite { name_range: name_node.byte_range(), args_open, args_close, args: values, receiver, lambda, lambda_text, reference: false, statement: None, comments: Vec::new(), indent: String::new() })
            }
            // A Kotlin constructor's calls besides `A(…)`: a supertype's
            // `: A(…)`, and `: this(…)` / `: super(…)` from a secondary constructor.
            Lang::Kotlin if matches!(n.kind(), "constructor_invocation" | "constructor_delegation_call") => {
                let Some(args) = children(n).into_iter().find(|c| c.kind() == "value_arguments") else { continue };
                let name = if n.kind() == "constructor_invocation" {
                    children(n).into_iter().find(|c| c.kind() == "user_type").and_then(|t| children(t).into_iter().filter(|c| c.kind() == "type_identifier").last())
                } else {
                    let mut cursor = n.walk();
                    let keyword = n.children(&mut cursor).find(|c| matches!(c.kind(), "this" | "super"));
                    let class = std::iter::successors(n.parent(), |p| p.parent()).find(|p| p.kind() == "class_declaration");
                    let named = class.and_then(|c| match keyword.map(|k| k.kind()) {
                        Some("this") => children(c).into_iter().find(|t| t.kind() == "type_identifier"),
                        _ => children(c)
                            .into_iter()
                            .filter(|d| d.kind() == "delegation_specifier")
                            .flat_map(children)
                            .find(|i| i.kind() == "constructor_invocation")
                            .and_then(|i| children(i).into_iter().find(|t| t.kind() == "user_type"))
                            .and_then(|t| children(t).into_iter().filter(|c| c.kind() == "type_identifier").last()),
                    });
                    named.filter(|c| &text[c.byte_range()] == function).and(keyword)
                };
                let Some(name) = name.filter(|c| matches!(c.kind(), "this" | "super") || &text[c.byte_range()] == function) else { continue };
                let values = kotlin_arguments(args, text);
                (values.len() <= params).then(|| CallSite { name_range: name.byte_range(), args_open: args.start_byte(), args_close: args.end_byte() - 1, args: values, ..Default::default() })
            }
            // References: Kotlin's `::name` / `Type::name`, Java's `Type::name`.
            Lang::Kotlin if n.kind() == "callable_reference" => {
                let Some(id) = children(n).into_iter().filter(|c| c.kind() == "simple_identifier").last() else { continue };
                (&text[id.byte_range()] == function).then(|| CallSite { name_range: id.byte_range(), reference: true, ..Default::default() })
            }
            Lang::Java if n.kind() == "method_reference" => {
                let Some(id) = children(n).into_iter().filter(|c| c.kind() == "identifier").last().filter(|id| id.start_byte() > n.start_byte()) else { continue };
                (&text[id.byte_range()] == function).then(|| CallSite { name_range: id.byte_range(), reference: true, ..Default::default() })
            }
            Lang::Java if n.kind() == "method_invocation" => {
                let (Some(name), Some(args)) = (n.child_by_field_name("name"), n.child_by_field_name("arguments")) else { continue };
                let receiver = n.child_by_field_name("object").map(|o| text[o.byte_range()].to_owned()).filter(|r| r != "this");
                let values: Vec<(Option<String>, String)> = children(args).into_iter().filter(|a| !a.kind().ends_with("comment")).map(|a| (None, text[a.byte_range()].to_owned())).collect();
                (&text[name.byte_range()] == function && values.len() == params).then(|| CallSite { name_range: name.byte_range(), args_open: args.start_byte(), args_close: args.end_byte() - 1, args: values, receiver, ..Default::default() })
            }
            // A constructor's calls: `new A(…)` (`new A<>(…)`, `new p.A(…)`),
            // and `this(…)` / `super(…)` from the class or a subclass.
            Lang::Java if matches!(n.kind(), "object_creation_expression" | "explicit_constructor_invocation") => {
                let Some(args) = n.child_by_field_name("arguments") else { continue };
                let name = if n.kind() == "object_creation_expression" {
                    n.child_by_field_name("type").and_then(type_name).filter(|t| &text[t.byte_range()] == function)
                } else {
                    let Some(keyword) = n.child_by_field_name("constructor") else { continue };
                    let class = std::iter::successors(n.parent(), |p| p.parent()).find(|p| matches!(p.kind(), "class_declaration" | "enum_declaration" | "record_declaration"));
                    let named = class.and_then(|c| match keyword.kind() {
                        "this" => c.child_by_field_name("name"),
                        _ => c.child_by_field_name("superclass").and_then(|s| children(s).into_iter().next()).and_then(type_name),
                    });
                    named.is_some_and(|c| &text[c.byte_range()] == function).then_some(keyword)
                };
                let Some(name) = name else { continue };
                let values: Vec<(Option<String>, String)> = children(args).into_iter().filter(|a| !a.kind().ends_with("comment")).map(|a| (None, text[a.byte_range()].to_owned())).collect();
                (values.len() == params).then(|| CallSite { name_range: name.byte_range(), args_open: args.start_byte(), args_close: args.end_byte() - 1, args: values, receiver: None, ..Default::default() })
            }
            _ => None,
        };
        out.extend(site.map(|mut s| {
            if !s.reference && s.args_close > s.args_open {
                (s.comments, s.indent) = argument_comments(lang, tree.root_node(), text, s.args_open, s.args_close);
            }
            if matches!(n.kind(), "call_expression" | "method_invocation") {
                s.statement = statement_site(lang, n, text);
            }
            s
        }));
    }
    out
}

/// The statement of a block a call is in, when statements can go right
/// before it: not in a loop's condition, a branch, or after `&&` / `?:`,
/// which may not run it, and not in a lambda's expression.
fn statement_site(lang: Lang, call: Node, text: &str) -> Option<StatementSite> {
    let mut child = call;
    let statement = loop {
        let parent = child.parent()?;
        let container = match lang {
            Lang::Kotlin => parent.kind() == "statements",
            _ => matches!(parent.kind(), "block" | "constructor_body"),
        };
        if container {
            break child;
        }
        let conditional = match lang {
            Lang::Kotlin => matches!(
                parent.kind(),
                "conjunction_expression" | "disjunction_expression" | "elvis_expression" | "if_expression" | "when_expression" | "when_entry" | "while_statement" | "do_while_statement" | "for_statement" | "lambda_literal" | "anonymous_function" | "try_expression" | "function_body" | "class_body"
            ) || (parent.kind() == "navigation_expression" && text[parent.byte_range()].contains("?.")),
            _ => {
                matches!(
                    parent.kind(),
                    "ternary_expression" | "if_statement" | "while_statement" | "do_statement" | "for_statement" | "enhanced_for_statement" | "switch_expression" | "switch_block" | "lambda_expression" | "try_statement" | "class_body" | "field_declaration"
                ) || (parent.kind() == "binary_expression" && parent.child_by_field_name("operator").is_some_and(|o| matches!(&text[o.byte_range()], "&&" | "||")))
            }
        };
        if conditional {
            return None;
        }
        child = parent;
    };
    let whole = match lang {
        Lang::Kotlin => statement.id() == call.id(),
        _ => statement.kind() == "expression_statement" && statement.named_child(0).is_some_and(|c| c.id() == call.id()),
    };
    let line_start = text[..statement.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let indent: String = text[line_start..statement.start_byte()].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    if line_start + indent.len() != statement.start_byte() {
        // Not the line's first statement.
        return None;
    }
    let function = std::iter::successors(statement.parent(), |p| p.parent()).find(|p| is_function(lang, *p) || matches!(p.kind(), "lambda_literal" | "lambda_expression" | "anonymous_initializer" | "static_initializer" | "constructor_declaration"));
    let (function, taken) = match function {
        Some(f) => {
            let decls = match lang {
                Lang::Kotlin => kotlin_decls(f, text),
                _ => java_decls(f, text),
            };
            (f.byte_range(), decls.into_iter().map(|d| d.name).collect())
        }
        None => (statement.byte_range(), Vec::new()),
    };
    Some(StatementSite { start: statement.start_byte(), indent, whole, function, taken })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_becomes_the_receiver() {
        use crate::domain::introduce_parameter::{argument_for, CallSite};
        let call = |receiver: Option<&str>| CallSite { args: vec![(None, "3".into())], receiver: receiver.map(str::to_owned), ..Default::default() };
        // A Kotlin extension function's receiver; a lambda's `this` stays.
        let text = "fun String.shout(n: Int) = println(this.length + n + 1.run { this } + length)\n";
        let expr = "this.length + n + 1.run { this } + length";
        let at = text.find(expr).unwrap();
        let (p, _) = plan(Lang::Kotlin, text, at..at + expr.len()).unwrap();
        assert_eq!(p.this_refs, [0..4]);
        assert_eq!(argument_for(&p, &call(Some("s"))), "s.length + 3 + 1.run { this } + s.length");
        assert_eq!(argument_for(&p, &call(Some("a + b"))), "(a + b).length + 3 + 1.run { this } + (a + b).length");
        assert_eq!(argument_for(&p, &call(None)), "this.length + 3 + 1.run { this } + length");
        // `this` itself.
        let at = text.find("this.length").unwrap();
        let (p, _) = plan(Lang::Kotlin, text, at..at + 4).unwrap();
        assert_eq!(argument_for(&p, &call(Some("s"))), "s");
        // Java's `this.rate`; an anonymous class's `this` stays.
        let text = "class Cart {\n  double rate;\n  double total(int n) { return n * this.rate + new Object() { int h = this.hashCode(); }.h; }\n}\n";
        let expr = "n * this.rate + new Object() { int h = this.hashCode(); }.h";
        let at = text.find(expr).unwrap();
        let (p, _) = plan(Lang::Java, text, at..at + expr.len()).unwrap();
        assert_eq!(argument_for(&p, &call(Some("cart"))), "3 * cart.rate + new Object() { int h = this.hashCode(); }.h");
    }

    #[test]
    fn plans_kotlin() {
        let text = "class Cart(val rate: Double) {\n    fun total(price: Double, count: Int): Double {\n        val tax = 2\n        return price * rate + price * rate\n    }\n    fun use() = total(1.0, 2) + Cart(1.0).total(count = 3, price = 4.0)\n}\n";
        let at = text.find("price * rate").unwrap();
        let (plan, _) = plan(Lang::Kotlin, text, at..at + 12).unwrap();
        assert_eq!((plan.function.as_str(), plan.params.clone(), plan.occurrences.len(), plan.ty.as_str()), ("total", vec!["price".to_owned(), "count".into()], 2, ""));
        assert_eq!((plan.uses.clone(), plan.members.clone()), (vec![(0..5, 0)], vec![8..12]));
        assert_eq!(&text[plan.params_close..plan.params_close + 1], ")");
        // A local can't go along.
        let tax = text.find("tax").unwrap();
        let line = text.find("price * rate + ").unwrap();
        let with_local = text.replacen("price * rate + price", "price * tax + price", 1);
        let at = with_local.find("price * tax").unwrap();
        assert!(super::plan(Lang::Kotlin, &with_local, at..at + 11).unwrap_err().contains("local variable 'tax'"));
        let _ = (tax, line);
        // The calls: positional, and named on another object.
        let calls = call_sites(Lang::Kotlin, text, "total", 2);
        assert_eq!(calls.len(), 2);
        assert_eq!((calls[0].args.len(), calls[0].receiver.clone()), (2, None));
        assert_eq!((calls[1].args[1].0.as_deref(), calls[1].receiver.as_deref()), (Some("price"), Some("Cart(1.0)")));
    }

    #[test]
    fn plans_java() {
        let text = "class A {\n  int rate;\n  int total(int price) { return price * 2; }\n  int use() { return total(3) + other.total(4); }\n}\n";
        let at = text.find("price * 2").unwrap();
        let (plan, _) = plan(Lang::Java, text, at..at + 9).unwrap();
        assert_eq!((plan.params.clone(), plan.uses.clone()), (vec!["price".to_owned()], vec![(0..5, 0)]));
        let calls = call_sites(Lang::Java, text, "total", 1);
        assert_eq!(calls.iter().map(|c| c.receiver.clone()).collect::<Vec<_>>(), [None, Some("other".to_owned())]);
    }

    #[test]
    fn finds_java_fields_with_getters() {
        let text = "package p;\nclass A {\n  private int rate;\n  int base;\n  public boolean ready;\n  int noGetter;\n  int getRate() { return rate; }\n  int getBase() { return base; }\n  boolean isReady() { return ready; }\n  int total(int price) { return price * rate + this.base + noGetter + (ready ? 1 : 0); }\n}\nclass B {}\n";
        let expr = "price * rate + this.base + noGetter + (ready ? 1 : 0)";
        let at = text.find(expr).unwrap();
        let (plan, _) = plan(Lang::Java, text, at..at + expr.len()).unwrap();
        let fields: Vec<(&str, &str, crate::domain::introduce_parameter::Access)> = plan.fields.iter().map(|f| (&expr[f.range.clone()], f.getter.as_str(), f.access)).collect();
        use crate::domain::introduce_parameter::Access;
        assert_eq!(fields, [("rate", "getRate", Access::Private), ("this.base", "getBase", Access::Package), ("ready", "isReady", Access::Public)]);
        assert_eq!((&text[plan.class_range.clone()][..7], plan.package.as_str()), ("class A", "p"));
        // Fields of superclasses, in other files: not private ones, the nearest
        // declaration winning; protected counts as package access.
        let base = "package p;\npublic class Base extends Root {\n  protected double rate;\n  private int hidden;\n  public int count;\n  double getRate() { return rate; }\n  int getHidden() { return hidden; }\n  public int getCount() { return count; }\n}\n";
        let root = "package p;\nclass Root {\n  public String name;\n  int count;\n  public String getName() { return name; }\n  int getCount() { return 0; }\n}\n";
        let text = "package p;\nclass Cart extends Base {\n  int hidden;\n  double total(int price) { return price * rate + hidden + count + name.length(); }\n}\n";
        let classes = |n: &str| match n {
            "Base" => vec![base.to_owned()],
            "Root" => vec![root.to_owned()],
            _ => Vec::new(),
        };
        let expr = "price * rate + hidden + count + name.length()";
        let at = text.find(expr).unwrap();
        let (plan, _) = plan_with(Lang::Java, text, at..at + expr.len(), &classes).unwrap();
        let fields: Vec<(&str, &str, Access)> = plan.fields.iter().map(|f| (&expr[f.range.clone()], f.getter.as_str(), f.access)).collect();
        assert_eq!(fields, [("rate", "getRate", Access::Package), ("count", "getCount", Access::Public), ("name", "getName", Access::Public)]);
        assert!(plan_with(Lang::Java, text, at..at + expr.len(), &|_| Vec::new()).unwrap().0.fields.is_empty());
    }

    #[test]
    fn finds_where_a_java_delegate_goes() {
        let text = "class A {\n\t@Override\n\tpublic void run(int n) {\n\t\tlog(n + 1);\n\t}\n\tA(int x) { this.x = x * 2; }\n}\n";
        let at = text.find("n + 1").unwrap();
        let site = plan(Lang::Java, text, at..at + 5).unwrap().0.delegate.unwrap();
        assert_eq!((site.header.as_str(), site.indent.as_str(), site.unit.as_str(), site.returns, site.constructor), ("@Override\n\tpublic void run(int n)", "\t", "\t", false, false));
        assert_eq!(&text[site.overrides[0].clone()], "@Override\n\t");
        let at = text.find("x * 2").unwrap();
        let site = plan(Lang::Java, text, at..at + 5).unwrap().0.delegate.unwrap();
        assert_eq!((site.header.as_str(), site.unit.as_str(), site.returns, site.constructor), ("A(int x)", "    ", false, true));
        let text = "fun f(n: Int) = n + 1\n";
        assert!(plan(Lang::Kotlin, text, 16..21).unwrap().0.delegate.is_none());
    }

    #[test]
    fn finds_java_constructor_calls() {
        let text = "class Box<T> extends Base<T> {\n  Box(int a) { super(a); }\n  Box() { this(1); }\n  Object make() { return List.of(new Box<>(2), new p.Box(3), new Box(4, 5), new Other(6)); }\n}\nclass Sub extends Box<String> { Sub() { super(7); } }\n";
        let args = |function: &str| call_sites(Lang::Java, text, function, 1).iter().map(|c| c.args[0].1.clone()).collect::<Vec<_>>();
        assert_eq!(args("Box"), ["1", "2", "3", "7"]);
        assert_eq!(args("Base"), ["a"]);
        let this = call_sites(Lang::Java, text, "Box", 1).remove(0);
        assert_eq!(&text[this.name_range], "this");
    }
}
