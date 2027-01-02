//! Extract Method's view of the syntax tree (Kotlin and Java), as
//! IntelliJ's `ExtractMethodProcessor` / Kotlin's `ExtractionData` see the
//! selection: whole statements of one block or one expression; the
//! variables declared before it that it reads (the parameters, with their
//! declared or literal types), the one declared or assigned in it that the
//! code after it reads (the result), and the jumps it can't take along.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::lang::Lang;
use super::symbols;
use crate::domain::extract_method::{Duplicate, MethodPlan, Output, Parameter};

const NOT_STATEMENTS: &str = "Selected block should represent a set of statements or an expression";
const NO_FUNCTION: &str = "Cannot extract a method from here: the selection is not in a method";
const MULTIPLE_OUTPUTS: &str = "There are multiple output values for the selected code fragment";
const RETURN_INSIDE: &str = "The selection contains a return that doesn't end the method";
const JUMP_OUTSIDE: &str = "The selection contains a break or continue whose loop is outside it";

/// A variable declared in the method.
#[derive(Debug)]
pub(super) struct Decl {
    pub(super) name: String,
    pub(super) ty: String,
    /// The end of its name: references after it see it.
    pub(super) at: usize,
    /// Where it's visible.
    pub(super) scope: Range<usize>,
    pub(super) mutable: bool,
}

pub(super) fn children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(super) fn descendants<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        out.push(n);
        stack.extend(children(n).into_iter().rev());
    }
    out
}

pub(super) fn inside(inner: &Range<usize>, outer: &Range<usize>) -> bool {
    inner.start >= outer.start && inner.end <= outer.end
}

pub(super) fn is_function(lang: Lang, node: Node) -> bool {
    match lang {
        Lang::Kotlin => node.kind() == "function_declaration",
        _ => matches!(node.kind(), "method_declaration" | "constructor_declaration"),
    }
}

/// Lambdas, local functions and classes: their returns aren't the method's.
fn is_nested_body(lang: Lang, node: Node) -> bool {
    match lang {
        Lang::Kotlin => matches!(node.kind(), "lambda_literal" | "anonymous_function" | "function_declaration" | "class_declaration" | "object_literal"),
        _ => matches!(node.kind(), "lambda_expression" | "class_body" | "method_declaration"),
    }
}

/// A Kotlin expression's type when it shows it.
pub(super) fn kotlin_type(node: Node, text: &str, known: &dyn Fn(&str) -> String) -> String {
    let t = &text[node.byte_range()];
    match node.kind() {
        "integer_literal" | "hex_literal" | "bin_literal" => "Int",
        "long_literal" => "Long",
        "real_literal" => {
            if t.ends_with(['f', 'F']) {
                "Float"
            } else {
                "Double"
            }
        }
        "boolean_literal" | "comparison_expression" | "equality_expression" | "conjunction_expression" | "disjunction_expression" | "check_expression" => "Boolean",
        "string_literal" => "String",
        "character_literal" => "Char",
        "prefix_expression" if t.starts_with('!') => "Boolean",
        "parenthesized_expression" => return node.named_child(0).map(|n| kotlin_type(n, text, known)).unwrap_or_default(),
        // A variable: its declared type.
        "simple_identifier" => return known(t),
        // `Point(1, 2)`: a constructor.
        "call_expression" => {
            let callee = node.named_child(0).filter(|c| c.kind() == "simple_identifier").map(|c| &text[c.byte_range()]).unwrap_or_default();
            return if callee.starts_with(|c: char| c.is_uppercase()) { callee.to_owned() } else { String::new() };
        }
        "additive_expression" | "multiplicative_expression" => {
            let types: Vec<String> = children(node).iter().map(|c| kotlin_type(*c, text, known)).collect();
            return if types.iter().any(|t| t == "String") && node.kind() == "additive_expression" {
                "String".into()
            } else if types.iter().all(|t| t == "Int") {
                "Int".into()
            } else if types.iter().all(|t| matches!(t.as_str(), "Int" | "Double")) {
                "Double".into()
            } else {
                String::new()
            };
        }
        _ => "",
    }
    .to_owned()
}

/// A Java expression's type when it shows it: literals, `new`, casts,
/// comparisons, variables, and arithmetic on them with Java's numeric
/// promotion (`a + b` of two ints is int, with a long is long; with a
/// String, String).
pub(super) fn java_type(node: Node, text: &str, known: &dyn Fn(&str) -> String) -> String {
    if let Some(t) = super::introduce::java_type(node, text) {
        return t;
    }
    const NUMBERS: [&str; 4] = ["int", "long", "float", "double"];
    let promoted = |t: String| -> String {
        match t.as_str() {
            "byte" | "short" | "char" | "Byte" | "Short" | "Character" | "Integer" => "int".into(),
            "Long" => "long".into(),
            "Float" => "float".into(),
            "Double" => "double".into(),
            _ => t,
        }
    };
    match node.kind() {
        "identifier" => known(&text[node.byte_range()]),
        "parenthesized_expression" => node.named_child(0).map(|n| java_type(n, text, known)).unwrap_or_default(),
        "unary_expression" => {
            let op = node.child_by_field_name("operator").map(|o| &text[o.byte_range()]).unwrap_or_default();
            match (op, node.child_by_field_name("operand")) {
                ("-" | "+" | "~", Some(operand)) => {
                    let t = promoted(java_type(operand, text, known));
                    if NUMBERS.contains(&t.as_str()) { t } else { String::new() }
                }
                _ => String::new(),
            }
        }
        "binary_expression" => {
            let op = node.child_by_field_name("operator").map(|o| &text[o.byte_range()]).unwrap_or_default();
            let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return String::new() };
            let (l, r) = (java_type(left, text, known), java_type(right, text, known));
            match op {
                "+" if l == "String" || r == "String" => "String".into(),
                "+" | "-" | "*" | "/" | "%" => {
                    let rank = |t: String| {
                        let t = promoted(t);
                        NUMBERS.iter().position(|n| *n == t)
                    };
                    match (rank(l), rank(r)) {
                        (Some(a), Some(b)) => NUMBERS[a.max(b)].into(),
                        _ => String::new(),
                    }
                }
                "<<" | ">>" | ">>>" => {
                    let t = promoted(l);
                    if t == "int" || t == "long" { t } else { String::new() }
                }
                _ => String::new(),
            }
        }
        "ternary_expression" => {
            let (Some(a), Some(b)) = (node.child_by_field_name("consequence"), node.child_by_field_name("alternative")) else { return String::new() };
            let (a, b) = (java_type(a, text, known), java_type(b, text, known));
            if a == b { a } else { String::new() }
        }
        _ => String::new(),
    }
}

/// The declarations in the method, Kotlin.
pub(super) fn kotlin_decls(function: Node, text: &str) -> Vec<Decl> {
    let mut out = Vec::new();
    fn name_of(n: Node) -> Option<Node> {
        children(n).into_iter().find(|c| c.kind() == "simple_identifier")
    }
    let type_after = |n: Node| children(n).into_iter().skip_while(|c| c.kind() != "simple_identifier").nth(1).map(|t| text[t.byte_range()].to_owned()).unwrap_or_default();
    for n in descendants(function) {
        let parent = n.parent();
        match n.kind() {
            "parameter" => {
                if let Some(name) = name_of(n) {
                    // This method's or a nested function's: visible in that function.
                    let scope = n.parent().and_then(|p| p.parent()).map_or(function.byte_range(), |f| f.byte_range());
                    out.push(Decl { name: text[name.byte_range()].into(), ty: type_after(n), at: name.end_byte(), scope, mutable: false });
                }
            }
            "variable_declaration" => {
                let Some(name) = name_of(n) else { continue };
                let Some(parent) = parent else { continue };
                let mut ty = type_after(n);
                let (scope, mutable) = match parent.kind() {
                    "property_declaration" => {
                        let mutable = children(parent).first().is_some_and(|k| &text[k.byte_range()] == "var");
                        if ty.is_empty() {
                            // The initializer's type when it shows it.
                            if let Some(init) = children(parent).into_iter().skip_while(|c| c.id() != n.id()).nth(1) {
                                ty = kotlin_type(init, text, &|name| out.iter().rev().find(|d: &&Decl| d.name == name).map(|d| d.ty.clone()).unwrap_or_default());
                            }
                        }
                        (parent.parent().map_or(parent.byte_range(), |c| parent.start_byte()..c.end_byte()), mutable)
                    }
                    "for_statement" => {
                        if ty.is_empty() && children(parent).iter().any(|c| c.kind() == "range_expression") {
                            ty = "Int".into();
                        }
                        (parent.byte_range(), false)
                    }
                    // `val (a, b) = …`, `for ((a, b) in …)`, `{ (a, b) -> … }`.
                    "multi_variable_declaration" => {
                        let Some(owner) = parent.parent() else { continue };
                        let around = owner.parent().map_or(owner.byte_range(), |p| p.byte_range());
                        match owner.kind() {
                            "property_declaration" => (owner.start_byte()..around.end, children(owner).first().is_some_and(|k| &text[k.byte_range()] == "var")),
                            "for_statement" => (owner.byte_range(), false),
                            "lambda_parameters" => (around, false),
                            _ => continue,
                        }
                    }
                    // A lambda's parameters.
                    "lambda_parameters" => (parent.parent().map_or(parent.byte_range(), |l| l.byte_range()), false),
                    _ => continue,
                };
                out.push(Decl { name: text[name.byte_range()].into(), ty, at: name.end_byte(), scope, mutable });
            }
            "catch_block" => {
                if let Some(name) = name_of(n) {
                    out.push(Decl { name: text[name.byte_range()].into(), ty: type_after(n), at: name.end_byte(), scope: n.byte_range(), mutable: false });
                }
            }
            _ => {}
        }
    }
    out
}

/// The `it` of the lambdas around the method's uses of it, as declared by
/// their braces.
fn implicit_parameters(function: Node, text: &str, infer: &Inference, decls: &mut Vec<Decl>) {
    let mut braces: Vec<usize> = Vec::new();
    for n in descendants(function) {
        if !is_reference(Lang::Kotlin, n, text) || text[n.byte_range()].trim_start_matches('$') != "it" {
            continue;
        }
        let Some(brace) = (infer.it)(n.end_byte() - 2).filter(|b| !braces.contains(b)) else { continue };
        braces.push(brace);
        let lambda = std::iter::successors(Some(n), |p| p.parent()).find(|p| p.kind() == "lambda_literal" && p.start_byte() == brace);
        if let Some(lambda) = lambda {
            decls.push(Decl { name: "it".into(), ty: String::new(), at: brace + 1, scope: lambda.byte_range(), mutable: false });
        }
    }
}

/// The declarations in the method, Java.
pub(super) fn java_decls(function: Node, text: &str) -> Vec<Decl> {
    let mut out = Vec::new();
    let field = |n: Node, f: &str| n.child_by_field_name(f).map(|c| text[c.byte_range()].to_owned()).unwrap_or_default();
    for n in descendants(function) {
        match n.kind() {
            "formal_parameter" | "spread_parameter" => {
                if let Some(name) = n.child_by_field_name("name").or_else(|| children(n).into_iter().rev().find(|c| c.kind() == "identifier")) {
                    let scope = n.parent().and_then(|p| p.parent()).map_or(function.byte_range(), |f| f.byte_range());
                    out.push(Decl { name: text[name.byte_range()].into(), ty: field(n, "type"), at: name.end_byte(), scope, mutable: true });
                }
            }
            "local_variable_declaration" => {
                let ty = field(n, "type");
                let ty = if ty == "var" { String::new() } else { ty };
                let Some(parent) = n.parent() else { continue };
                let scope = if parent.kind() == "for_statement" { parent.byte_range() } else { n.start_byte()..parent.end_byte() };
                for d in children(n).into_iter().filter(|c| c.kind() == "variable_declarator") {
                    if let Some(name) = d.child_by_field_name("name") {
                        let dims = d.child_by_field_name("dimensions").map(|x| text[x.byte_range()].to_owned()).unwrap_or_default();
                        out.push(Decl { name: text[name.byte_range()].into(), ty: format!("{ty}{dims}"), at: name.end_byte(), scope: scope.clone(), mutable: true });
                    }
                }
            }
            "enhanced_for_statement" => {
                if let Some(name) = n.child_by_field_name("name") {
                    out.push(Decl { name: text[name.byte_range()].into(), ty: field(n, "type"), at: name.end_byte(), scope: n.byte_range(), mutable: true });
                }
            }
            "catch_formal_parameter" => {
                if let Some(name) = n.child_by_field_name("name") {
                    let ty = children(n).into_iter().find(|c| c.kind() == "catch_type").map(|c| text[c.byte_range()].to_owned()).unwrap_or_default();
                    let scope = n.parent().map_or(n.byte_range(), |c| c.byte_range());
                    out.push(Decl { name: text[name.byte_range()].into(), ty, at: name.end_byte(), scope, mutable: true });
                }
            }
            "lambda_expression" => {
                if let Some(params) = n.child_by_field_name("parameters") {
                    let names: Vec<Node> = if params.kind() == "identifier" { vec![params] } else { children(params).into_iter().filter(|c| c.kind() == "identifier").collect() };
                    for name in names {
                        out.push(Decl { name: text[name.byte_range()].into(), ty: String::new(), at: name.end_byte(), scope: n.byte_range(), mutable: true });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A name read or written as a variable (not a member after `.`, a
/// method's name, a declared name, a named argument).
pub(super) fn is_reference(lang: Lang, node: Node, text: &str) -> bool {
    let Some(parent) = node.parent() else { return false };
    match lang {
        Lang::Kotlin => {
            matches!(node.kind(), "simple_identifier" | "interpolated_identifier")
                && !matches!(parent.kind(), "navigation_suffix" | "variable_declaration" | "parameter" | "function_declaration" | "class_declaration" | "catch_block" | "label" | "type_identifier")
                && !(parent.kind() == "value_argument" && node.next_sibling().is_some_and(|s| s.kind() == "="))
                && !text[node.byte_range()].starts_with('@')
        }
        _ => {
            node.kind() == "identifier"
                && !["name", "field", "label"].iter().any(|f| parent.child_by_field_name(f).is_some_and(|c| c.id() == node.id()) && parent.kind() != "assignment_expression")
                && !matches!(parent.kind(), "inferred_parameters" | "lambda_expression" | "catch_formal_parameter" | "labeled_statement" | "break_statement" | "continue_statement")
        }
    }
}

/// Whether the reference is written: assigned, incremented.
pub(super) fn is_assigned(lang: Lang, node: Node, text: &str) -> bool {
    let Some(parent) = node.parent() else { return false };
    match lang {
        Lang::Kotlin => {
            (parent.kind() == "directly_assignable_expression" && parent.parent().is_some_and(|a| a.kind() == "assignment"))
                || (matches!(parent.kind(), "postfix_expression" | "prefix_expression") && {
                    let t = &text[parent.byte_range()];
                    t.contains("++") || t.contains("--")
                })
        }
        _ => {
            (parent.kind() == "assignment_expression" && parent.child_by_field_name("left").is_some_and(|l| l.id() == node.id())) || parent.kind() == "update_expression"
        }
    }
}

/// The method's declared result type.
fn function_type(lang: Lang, function: Node, text: &str) -> String {
    match lang {
        Lang::Kotlin => {
            let named = children(function);
            let params = named.iter().position(|c| c.kind() == "function_value_parameters");
            params
                .and_then(|i| named.get(i + 1))
                .filter(|t| !matches!(t.kind(), "function_body" | "type_constraints"))
                .map(|t| text[t.byte_range()].to_owned())
                .unwrap_or_default()
        }
        _ => function.child_by_field_name("type").map(|t| text[t.byte_range()].to_owned()).unwrap_or_default(),
    }
}

/// The selected statements: whole children of one block.
fn statements<'t>(lang: Lang, function: Node<'t>, range: &Range<usize>) -> Option<Vec<Node<'t>>> {
    let mut node = function.node_at(range.start, range.end)?;
    loop {
        let container = match lang {
            Lang::Kotlin => node.kind() == "statements",
            _ => matches!(node.kind(), "block" | "constructor_body"),
        };
        if container {
            let overlapping: Vec<Node> = children(node).into_iter().filter(|c| c.end_byte() > range.start && c.start_byte() < range.end).collect();
            if !overlapping.is_empty() && overlapping.iter().all(|c| inside(&c.byte_range(), range)) {
                return Some(overlapping);
            }
        }
        if node.id() == function.id() {
            return None;
        }
        node = node.parent()?;
    }
}

/// What the text alone doesn't tell of a Kotlin file.
pub struct Inference<'a> {
    /// The type of the expression ending at a byte.
    pub ty: &'a dyn Fn(usize) -> Option<String>,
    /// The brace of the lambda whose parameter the `it` at a byte is.
    pub it: &'a dyn Fn(usize) -> Option<usize>,
    /// The type the name at a range is smart cast to, if it is.
    pub cast: &'a dyn Fn(Range<usize>) -> Option<String>,
}

/// Extract Method for the selection, by the text alone.
#[cfg(test)]
pub fn plan(lang: Lang, text: &str, selection: Range<usize>) -> Result<MethodPlan, String> {
    plan_with(lang, text, selection, &Inference { ty: &|_| None, it: &|_| None, cast: &|_| None })
}

/// Extract Method for the selection; the types nothing in the method
/// writes come from `infer`.
pub fn plan_with(lang: Lang, text: &str, selection: Range<usize>, infer: &Inference) -> Result<MethodPlan, String> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return Err("Extract Method works in Kotlin and Java files".into());
    }
    // The selection without its surrounding blanks.
    let selected = &text[selection.clone()];
    let start = selection.start + (selected.len() - selected.trim_start().len());
    let end = (selection.start + selected.trim_end().len()).max(start);
    if start == end {
        return Err("Select the statements or the expression to extract".into());
    }
    let tree = symbols::parse(lang, text).ok_or(NOT_STATEMENTS)?;
    let root = tree.root_node();
    let mut function = root.node_at(start, end).ok_or(NO_FUNCTION)?;
    while !is_function(lang, function) {
        function = function.parent().ok_or(NO_FUNCTION)?;
    }
    let (range, expression, expression_node) = match statements(lang, function, &(start..end)) {
        Some(nodes) => (nodes[0].start_byte()..nodes[nodes.len() - 1].end_byte(), false, None),
        None => {
            // A statement's whole expression (an assignment too), its `;`
            // left out, is the statement (IntelliJ's ExtractSelector).
            let whole = root
                .node_at(start, end)
                .and_then(|n| n.parent().filter(|s| s.kind() == "expression_statement" && s.named_child(0) == Some(n) && n.byte_range() == (start..end)));
            match whole {
                Some(statement) => (statement.byte_range(), false, None),
                None => {
                    let node = super::introduce::expression_node(lang, root, text, start..end).ok_or(NOT_STATEMENTS)?;
                    (node.byte_range(), true, Some(node))
                }
            }
        }
    };
    let mut decls = match lang {
        Lang::Kotlin => kotlin_decls(function, text),
        _ => java_decls(function, text),
    };
    if lang == Lang::Kotlin {
        implicit_parameters(function, text, infer, &mut decls);
    }
    let decls = decls;
    // A reference's declaration: the latest visible one with its name.
    let resolve = |name: &str, at: usize| decls.iter().enumerate().filter(|(_, d)| d.name == name && d.at <= at && inside(&(at..at), &d.scope)).max_by_key(|(_, d)| d.at).map(|(i, _)| i);
    let refs: Vec<(usize, Range<usize>, bool)> = descendants(function)
        .into_iter()
        .filter(|n| is_reference(lang, *n, text))
        .filter_map(|n| {
            let name = text[n.byte_range()].trim_start_matches('$');
            Some((resolve(name, n.start_byte())?, n.byte_range(), is_assigned(lang, n, text)))
        })
        .collect();
    // The type a declaration writes, or what a use of it has.
    let type_of = |decl: usize, uses: &dyn Fn(&Range<usize>) -> bool| {
        let written = decls[decl].ty.clone();
        if !written.is_empty() || lang != Lang::Kotlin {
            return written;
        }
        refs.iter().filter(|(d, r, assigned)| *d == decl && !assigned && uses(r)).find_map(|(_, r, _)| (infer.ty)(r.end)).unwrap_or_default()
    };
    // Parameters: declared before the selection, used in it.
    let mut parameters: Vec<(usize, Parameter)> = Vec::new();
    for (decl, r, assigned) in refs.iter().filter(|(_, r, _)| inside(r, &range)) {
        let d = &decls[*decl];
        if d.at > range.start {
            continue;
        }
        let rel = r.start - range.start..r.end - range.start;
        let rel = if text[r.clone()].starts_with('$') { rel.start + 1..rel.end } else { rel };
        match parameters.iter_mut().find(|(i, _)| i == decl) {
            Some((_, p)) => {
                p.uses.push(rel);
                p.assigned |= *assigned;
            }
            None => parameters.push((*decl, Parameter { name: d.name.clone(), ty: type_of(*decl, &|r| inside(r, &range)), uses: vec![rel], assigned: *assigned })),
        }
    }
    // What was checked before the selection stays so in the new function.
    for (_, p) in parameters.iter_mut().filter(|(i, p)| lang == Lang::Kotlin && !p.assigned && !decls[*i].ty.is_empty()) {
        if let Some(ty) = p.uses.first().and_then(|r| (infer.cast)(range.start + r.start..range.start + r.end)) {
            p.ty = ty;
        }
    }
    // The result: what the code after the selection reads of it.
    let mut outputs: Vec<Output> = Vec::new();
    if !expression {
        let after = |decl: usize| refs.iter().any(|(d, r, _)| *d == decl && r.start >= range.end && r.end <= function.end_byte());
        for (i, d) in decls.iter().enumerate() {
            if inside(&(d.at..d.at), &range) && d.scope.end > range.end && after(i) {
                outputs.push(Output::Declared { name: d.name.clone(), ty: type_of(i, &|_| true), mutable: d.mutable });
            }
        }
        for (i, p) in &parameters {
            if p.assigned && after(*i) {
                outputs.push(Output::Assigned { name: p.name.clone(), ty: p.ty.clone() });
            }
        }
    }
    if outputs.len() > 1 {
        return Err(MULTIPLE_OUTPUTS.into());
    }
    // Jumps out of the selection.
    let mut returns = None;
    let selection_nodes: Vec<Node> = descendants(function).into_iter().filter(|n| inside(&n.byte_range(), &range)).collect();
    let nested = |n: Node| {
        let mut p = n.parent();
        while let Some(x) = p {
            if !inside(&x.byte_range(), &range) {
                return false;
            }
            if is_nested_body(lang, x) {
                return true;
            }
            p = x.parent();
        }
        false
    };
    for n in &selection_nodes {
        let t = &text[n.byte_range()];
        let (is_return, is_jump) = match lang {
            Lang::Kotlin if n.kind() == "jump_expression" => (t.starts_with("return") && !t.starts_with("return@"), t.starts_with("break") || t.starts_with("continue")),
            Lang::Java => (n.kind() == "return_statement", matches!(n.kind(), "break_statement" | "continue_statement")),
            _ => (false, false),
        };
        if is_return && !nested(*n) {
            // Only a return ending the method: the call is returned.
            let last_in_method = n.end_byte() == range.end && {
                let body_end = text[..function.end_byte()].trim_end().trim_end_matches('}').trim_end().len();
                range.end >= body_end
            };
            if !last_in_method || expression || returns.is_some() {
                return Err(RETURN_INSIDE.into());
            }
            returns = Some(function_type(lang, function, text));
        }
        if is_jump && !t.contains('@') {
            let mut p = n.parent();
            let mut target_inside = false;
            while let Some(x) = p {
                if matches!(x.kind(), "for_statement" | "while_statement" | "do_while_statement" | "do_statement" | "enhanced_for_statement" | "switch_expression" | "switch_block") {
                    target_inside = inside(&x.byte_range(), &range);
                    break;
                }
                p = x.parent();
            }
            if !target_inside {
                return Err(JUMP_OUTSIDE.into());
            }
        }
    }
    if returns.is_some() && !outputs.is_empty() {
        return Err(MULTIPLE_OUTPUTS.into());
    }
    let expression_type = match (lang, expression_node) {
        (Lang::Java, Some(n)) => java_type(n, text, &|name| resolve(name, n.start_byte()).map(|i| decls[i].ty.clone()).unwrap_or_default()),
        (Lang::Kotlin, Some(n)) => kotlin_type(n, text, &|name| resolve(name, n.start_byte()).map(|i| decls[i].ty.clone()).unwrap_or_default()),
        _ => String::new(),
    };
    let line_start = text[..function.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let member_indent: String = text[line_start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let is_static = lang == Lang::Java && children(function).iter().any(|c| c.kind() == "modifiers" && text[c.byte_range()].split_whitespace().any(|w| w == "static"));
    let taken: Vec<String> = descendants(root)
        .into_iter()
        .filter(|n| is_function(lang, *n))
        .filter_map(|f| match lang {
            Lang::Kotlin => children(f).into_iter().find(|c| c.kind() == "simple_identifier").map(|c| text[c.byte_range()].to_owned()),
            _ => f.child_by_field_name("name").map(|c| text[c.byte_range()].to_owned()),
        })
        .collect();
    let parameters: Vec<Parameter> = parameters.into_iter().map(|(_, p)| p).collect();
    let output = outputs.pop();
    // The enclosing function's type parameters the code or its types use.
    let mut types: Vec<String> = parameters.iter().map(|p| p.ty.clone()).collect();
    types.extend(output.as_ref().map(|o| o.ty().to_owned()));
    types.extend(returns.clone());
    types.push(expression_type.clone());
    let in_code = |name: &str| {
        descendants(function).into_iter().any(|n| inside(&n.byte_range(), &range) && matches!(n.kind(), "type_identifier" | "simple_identifier" | "identifier") && &text[n.byte_range()] == name && (n.kind() == "type_identifier" || resolve(name, n.start_byte()).is_none()))
    };
    let (type_parameters, type_constraints) = generics(lang, function, text, &types, &in_code);
    let receiver = match lang {
        Lang::Kotlin if uses_receiver(function, text, &range, &|name, at| resolve(name, at).is_some(), &taken) => {
            children(function).into_iter().find(|c| c.kind() == "receiver_type").map(|r| text[r.byte_range()].to_owned()).unwrap_or_default()
        }
        _ => String::new(),
    };
    // `this@<function>` names the new function's receiver as `this@<new name>`.
    let receiver_labels = if receiver.is_empty() {
        Vec::new()
    } else {
        let name = children(function).into_iter().find(|c| c.kind() == "simple_identifier").map(|c| &text[c.byte_range()]).unwrap_or("");
        let label = format!("this@{name}");
        descendants(function)
            .into_iter()
            .filter(|n| n.kind() == "this_expression" && inside(&n.byte_range(), &range) && text[n.byte_range()] == label)
            .map(|n| n.start_byte() + 5 - range.start..n.end_byte() - range.start)
            .collect()
    };
    Ok(MethodPlan {
        range,
        expression,
        parameters,
        output,
        returns,
        expression_type,
        insert_at: crate::domain::line_edit::past_trailing_comment(text, function.end_byte()),
        member_indent,
        is_static,
        taken,
        type_parameters,
        type_constraints,
        receiver,
        receiver_labels,
    })
}

/// Whether a type mentions a name as a whole word.
fn mentions(ty: &str, name: &str) -> bool {
    ty.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == name)
}

/// The function's type parameters (as declared) and Kotlin `where`
/// constraints the code needs: those it or its types name, and those
/// their bounds name in turn.
fn generics(lang: Lang, function: Node, text: &str, types: &[String], in_code: &dyn Fn(&str) -> bool) -> (Vec<String>, Vec<String>) {
    let Some(list) = children(function).into_iter().find(|c| c.kind() == "type_parameters") else { return (Vec::new(), Vec::new()) };
    let params: Vec<(String, String)> = children(list)
        .into_iter()
        .filter(|c| c.kind() == "type_parameter")
        .filter_map(|p| {
            let name = children(p).into_iter().find(|c| c.kind() == "type_identifier")?;
            Some((text[name.byte_range()].to_owned(), text[p.byte_range()].split_whitespace().collect::<Vec<_>>().join(" ")))
        })
        .collect();
    let constraints: Vec<(String, String)> = match lang {
        Lang::Kotlin => children(function)
            .into_iter()
            .filter(|c| c.kind() == "type_constraints")
            .flat_map(children)
            .filter(|c| c.kind() == "type_constraint")
            .filter_map(|c| {
                let name = children(c).into_iter().find(|n| n.kind() == "type_identifier")?;
                Some((text[name.byte_range()].to_owned(), text[c.byte_range()].split_whitespace().collect::<Vec<_>>().join(" ")))
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut used: Vec<bool> = params.iter().map(|(name, _)| types.iter().any(|t| mentions(t, name)) || in_code(name)).collect();
    // A used parameter's bounds bring theirs.
    loop {
        let mut changed = false;
        for i in 0..params.len() {
            if used[i] {
                continue;
            }
            let name = &params[i].0;
            let bound_by_used = params.iter().zip(&used).any(|((n, decl), u)| *u && n != name && mentions(decl, name))
                || constraints.iter().any(|(n, c)| params.iter().zip(&used).any(|((p, _), u)| *u && p == n) && n != name && mentions(c, name));
            if bound_by_used {
                used[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let is_used = |name: &str| params.iter().zip(&used).any(|((n, _), u)| *u && n == name);
    (
        params.iter().zip(&used).filter(|(_, u)| **u).map(|((_, decl), _)| decl.clone()).collect(),
        constraints.into_iter().filter(|(n, _)| is_used(n)).map(|(_, c)| c).collect(),
    )
}

/// Kotlin: whether the code uses the enclosing extension function's
/// receiver: a plain `this` (not in a nested lambda, function or class),
/// `this@<function>`, or a name that is neither a local nor declared in
/// the file (a member of the receiver, called without `this`).
fn uses_receiver(function: Node, text: &str, range: &Range<usize>, local: &dyn Fn(&str, usize) -> bool, taken: &[String]) -> bool {
    if !children(function).iter().any(|c| c.kind() == "receiver_type") {
        return false;
    }
    let name = children(function).into_iter().find(|c| c.kind() == "simple_identifier").map(|c| &text[c.byte_range()]).unwrap_or("");
    let declared: Vec<&str> = {
        let root = {
            let mut r = function;
            while let Some(p) = r.parent() {
                r = p;
            }
            r
        };
        descendants(root)
            .into_iter()
            .filter(|n| matches!(n.kind(), "property_declaration" | "class_parameter" | "class_declaration" | "object_declaration"))
            .filter_map(|n| {
                let id = match n.kind() {
                    "property_declaration" => children(n).into_iter().find(|c| c.kind() == "variable_declaration").and_then(|v| children(v).into_iter().find(|c| c.kind() == "simple_identifier")),
                    "class_parameter" => children(n).into_iter().find(|c| c.kind() == "simple_identifier"),
                    _ => children(n).into_iter().find(|c| c.kind() == "type_identifier"),
                };
                id.map(|i| &text[i.byte_range()])
            })
            .collect()
    };
    let in_nested = |n: Node| {
        let mut p = n.parent();
        while let Some(x) = p {
            if !inside(&x.byte_range(), range) {
                return false;
            }
            if matches!(x.kind(), "lambda_literal" | "anonymous_function" | "function_declaration" | "class_declaration" | "object_literal") {
                return true;
            }
            p = x.parent();
        }
        false
    };
    descendants(function).into_iter().filter(|n| inside(&n.byte_range(), range)).any(|n| {
        let t = &text[n.byte_range()];
        if n.kind() == "this_expression" {
            return if t == "this" { !in_nested(n) } else { t == format!("this@{name}") };
        }
        if n.kind() != "simple_identifier" || !is_reference(Lang::Kotlin, n, text) || local(t, n.start_byte()) {
            return false;
        }
        // The standard library's top-level functions.
        const TOP_LEVEL: [&str; 20] = ["println", "print", "listOf", "setOf", "mapOf", "mutableListOf", "mutableSetOf", "mutableMapOf", "arrayOf", "require", "check", "error", "repeat", "run", "with", "maxOf", "minOf", "lazy", "requireNotNull", "emptyList"];
        if TOP_LEVEL.contains(&t) && n.parent().is_some_and(|p| p.kind() == "call_expression") {
            return false;
        }
        // A name the file declares, or a type's name (`Math.max`), isn't the receiver's.
        !taken.iter().any(|f| f == t) && !declared.contains(&t) && t != "it" && !t.starts_with(|c: char| c.is_uppercase())
    })
}

/// The other places in the file with the same code as the plan's (as
/// IntelliJ's `DuplicatesFinder` finds them): the same syntax, the
/// parameters standing for any expression (the same one each time),
/// in a method of the same class that can call the new one, and not
/// leaving a variable the code after them reads undeclared.
pub fn duplicates(lang: Lang, text: &str, plan: &MethodPlan, is_static: bool) -> Vec<Duplicate> {
    // A returned call can't stand anywhere else; a written parameter other
    // than the result would go unwritten.
    if plan.returns.is_some() || plan.parameters.iter().any(|p| p.assigned && plan.output.as_ref().is_none_or(|o| !matches!(o, Output::Assigned { name, .. } if *name == p.name))) {
        return Vec::new();
    }
    let Some(tree) = symbols::parse(lang, text) else { return Vec::new() };
    let root = tree.root_node();
    let Some(mut function) = root.node_at(plan.range.start, plan.range.end) else { return Vec::new() };
    while !is_function(lang, function) {
        let Some(p) = function.parent() else { return Vec::new() };
        function = p;
    }
    let pattern: Vec<Node> = if plan.expression {
        match super::introduce::expression_node(lang, root, text, plan.range.clone()) {
            Some(n) => vec![n],
            None => return Vec::new(),
        }
    } else {
        match statements(lang, function, &plan.range) {
            Some(nodes) => nodes,
            None => return Vec::new(),
        }
    };
    // A lone parameter isn't worth a call.
    if plan.expression && plan.parameters.iter().any(|p| p.uses.iter().any(|u| u.len() == plan.range.len())) {
        return Vec::new();
    }
    let class = |n: Node| {
        let mut p = n.parent();
        while let Some(x) = p {
            if matches!(x.kind(), "class_body" | "enum_class_body" | "enum_body" | "interface_body") {
                return Some(x.id());
            }
            p = x.parent();
        }
        None
    };
    let home = class(function);
    // Candidates: an expression of the same kind, or as many statements
    // in a row of one block.
    let mut candidates: Vec<Vec<Node>> = Vec::new();
    for n in descendants(root) {
        if plan.expression {
            if n.kind() == pattern[0].kind() {
                candidates.push(vec![n]);
            }
        } else if n.kind() == pattern[0].parent().map_or("", |p| p.kind()) {
            let kids = children(n);
            for w in kids.windows(pattern.len()) {
                candidates.push(w.to_vec());
            }
        }
    }
    let mut out: Vec<Duplicate> = Vec::new();
    for c in candidates {
        let range = c[0].start_byte()..c[c.len() - 1].end_byte();
        if range.start < plan.range.end && plan.range.start < range.end || out.iter().any(|d| range.start < d.range.end && d.range.start < range.end) {
            continue;
        }
        let Some(f) = enclosing(lang, c[0]) else { continue };
        if class(f) != home {
            continue;
        }
        // An extension's code: only where the same receiver is `this`.
        let receiver = children(f).into_iter().find(|c| c.kind() == "receiver_type").map(|r| &text[r.byte_range()]);
        if !plan.receiver.is_empty() && receiver != Some(plan.receiver.as_str()) {
            continue;
        }
        if lang == Lang::Java && !is_static && children(f).iter().any(|m| m.kind() == "modifiers" && text[m.byte_range()].split_whitespace().any(|w| w == "static")) {
            continue;
        }
        let mut bound: Vec<Option<String>> = vec![None; plan.parameters.len()];
        if !pattern.iter().zip(&c).all(|(p, n)| same(lang, text, plan, *p, *n, &mut bound)) {
            continue;
        }
        let args: Vec<String> = bound.into_iter().map(Option::unwrap_or_default).collect();
        let assigned = match &plan.output {
            Some(Output::Assigned { name, .. }) => plan.parameters.iter().position(|p| &p.name == name).map(|i| args[i].clone()),
            _ => None,
        };
        // The variables declared in it that the code after it reads: only
        // the result can be.
        if !plan.expression {
            let decls = match lang {
                Lang::Kotlin => kotlin_decls(f, text),
                _ => java_decls(f, text),
            };
            let result = match &plan.output {
                Some(Output::Declared { name, .. }) => Some(name.as_str()),
                _ => None,
            };
            let read_after = |d: &Decl| {
                descendants(f).into_iter().any(|n| n.start_byte() >= range.end && n.end_byte() <= d.scope.end && is_reference(lang, n, text) && text[n.byte_range()].trim_start_matches('$') == d.name)
            };
            if decls.iter().any(|d| inside(&(d.at..d.at), &range) && Some(d.name.as_str()) != result && read_after(d)) {
                continue;
            }
        }
        out.push(Duplicate { range, args, assigned });
    }
    out
}

/// The method a node is in.
fn enclosing(lang: Lang, node: Node) -> Option<Node> {
    let mut f = node;
    while !is_function(lang, f) {
        f = f.parent()?;
    }
    Some(f)
}

/// Whether the candidate has the pattern's syntax, binding each parameter
/// use to the candidate's expression there (the same one each time).
fn same(lang: Lang, text: &str, plan: &MethodPlan, p: Node, c: Node, bound: &mut [Option<String>]) -> bool {
    if is_reference(lang, p, text) {
        let start = p.start_byte() + usize::from(text[p.byte_range()].starts_with('$')) - plan.range.start;
        let rel = start..p.end_byte() - plan.range.start;
        if let Some(i) = plan.parameters.iter().position(|q| q.uses.contains(&rel)) {
            // In a string template or written: only a variable.
            let variable = p.kind() == "interpolated_identifier" || plan.parameters[i].assigned;
            if variable && c.kind() != p.kind() {
                return false;
            }
            if !c.is_named() || c.kind().ends_with("comment") {
                return false;
            }
            let arg = text[c.byte_range()].trim_start_matches(|ch| variable && ch == '$');
            let arg: String = arg.split_whitespace().collect::<Vec<_>>().join(" ");
            return match &bound[i] {
                Some(b) => *b == arg,
                None => {
                    bound[i] = Some(arg);
                    true
                }
            };
        }
    }
    if p.kind() != c.kind() || p.child_count() != c.child_count() {
        return false;
    }
    if p.child_count() == 0 {
        return text[p.byte_range()] == text[c.byte_range()];
    }
    let mut pc = p.walk();
    let mut cc = c.walk();
    let (ps, cs): (Vec<Node>, Vec<Node>) = (p.children(&mut pc).collect(), c.children(&mut cc).collect());
    ps.into_iter().zip(cs).all(|(a, b)| same(lang, text, plan, a, b, bound))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KT: &str = "class A {\n    fun f(n: Int, s: String): Int {\n        val a = n + 1\n        var b = 2\n        b += a\n        val unused = s.length\n        for (i in 0..n) { println(i + b) }\n        return a * b\n    }\n}\n";

    fn span(text: &str, from: &str, to: &str) -> Range<usize> {
        let start = text.find(from).unwrap();
        start..text[start..].find(to).unwrap() + start + to.len()
    }

    #[test]
    fn plans_kotlin() {
        // `b += a`: reads a and b, assigns b, used after: b is the result.
        let plan = plan(Lang::Kotlin, KT, span(KT, "b += a", "b += a")).unwrap();
        assert_eq!(plan.parameters.iter().map(|p| (p.name.as_str(), p.ty.as_str(), p.assigned)).collect::<Vec<_>>(), [("b", "Int", true), ("a", "Int", false)]);
        assert_eq!(plan.output, Some(Output::Assigned { name: "b".into(), ty: "Int".into() }));
        assert_eq!(plan.member_indent, "    ");
        assert_eq!(plan.taken, ["f"]);
        // From `val a` through `b += a`: a and b are declared inside; both used after.
        assert_eq!(super::plan(Lang::Kotlin, KT, span(KT, "val a", "b += a")).unwrap_err(), MULTIPLE_OUTPUTS);
        // The loop: n and b in, nothing out.
        let loop_plan = super::plan(Lang::Kotlin, KT, span(KT, "for (i", "b) }")).unwrap();
        assert_eq!(loop_plan.parameters.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["n", "b"]);
        assert_eq!(loop_plan.output, None);
        // The last statements return: the call is returned with f's type.
        let tail = super::plan(Lang::Kotlin, KT, span(KT, "for (i", "a * b")).unwrap();
        assert_eq!(tail.returns.as_deref(), Some("Int"));
        // A return in the middle can't go.
        let text = "fun f(x: Int): Int {\n    if (x > 0) return 1\n    println(x)\n    return 0\n}\n";
        assert_eq!(super::plan(Lang::Kotlin, text, span(text, "if (x", "println(x)")).unwrap_err(), RETURN_INSIDE);
        // An expression; a partial statement is neither.
        let e = super::plan(Lang::Kotlin, KT, span(KT, "n + 1", "n + 1")).unwrap();
        assert!(e.expression && e.expression_type == "Int" && e.parameters.len() == 1);
        assert_eq!(super::plan(Lang::Kotlin, KT, span(KT, "1\n        var", "var b")).unwrap_err(), NOT_STATEMENTS);
        // A string template's variable is a parameter.
        let text = "fun f(name: String) {\n    println(\"Hi $name\")\n}\n";
        let t = super::plan(Lang::Kotlin, text, span(text, "println", "\")")).unwrap();
        assert_eq!(t.parameters.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["name"]);
    }

    #[test]
    fn infers_kotlin_types() {
        use crate::index::kotlin_types;
        let model = "package data\nclass Topic(val name: String)\ninterface Repo { fun load(): Flow<List<Topic>> }\n";
        let (dir, index) = crate::index::nav::tests::project(&[("data/Topic.kt", model)]);
        let run = |text: &str, from: &str, to: &str| {
            let infer = Inference { ty: &|end| kotlin_types::type_ending(&index, text, end), it: &|at| kotlin_types::it_lambda(&index, text, at), cast: &|r| kotlin_types::smart_cast_at(&index, text, r).map(|c| c.0) };
            let plan = plan_with(Lang::Kotlin, text, span(text, from, to), &infer).unwrap();
            let parameters: Vec<String> = plan.parameters.iter().map(|p| format!("{}: {}", p.name, p.ty)).collect();
            (parameters.join(", "), plan.output.map(|o| format!("{}: {}", o.name(), o.ty())))
        };
        let text = "fun f(repo: Repo) {\n    val topics = repo.load().first()\n    for (topic in topics) {\n        println(topic.name)\n    }\n    topics.forEach { println(\"$it\" + it.name) }\n    val first = topics.first()\n    use(first)\n}\n";
        assert_eq!(run(text, "println(topic", "name)").0, "topic: Topic");
        assert_eq!(run(text, "for (", "    }").0, "topics: List<Topic>");
        // `it` of a lambda outside the selection is a parameter, IntelliJ's too.
        assert_eq!(run(text, "\"$it", "it.name").0, "it: Topic");
        assert_eq!(run(text, "topics.forEach", "it.name) }").0, "topics: List<Topic>");
        assert_eq!(run(text, "val first", ".first()").1.as_deref(), Some("first: Topic"), "the result's");
        let text = "fun f(byId: Map<String, Topic>) {\n    for ((id, topic) in byId) {\n        println(id + topic.name)\n    }\n    byId.forEach { (key, value) -> println(value) }\n}\n";
        assert_eq!(run(text, "println(id", "name)").0, "id: String, topic: Topic");
        assert_eq!(run(text, "println(value", "value)").0, "value: Topic");
        // An inner lambda without a parameter leaves `it` to the outer one.
        let text = "fun f(topics: List<Topic>) {\n    topics.map { run { println(it.name) } }\n}\n";
        assert_eq!(run(text, "println(", "name)").0, "it: Topic");
        // As the checks before the selection leave it, not those in it.
        let text = "fun f(topic: Topic?, all: List<Topic>, any: Any) {\n    use(topic)\n    if (topic == null) return\n    println(topic.name)\n    val first = all.firstOrNull()\n    if (first != null) log(first)\n    any as Topic\n    println(any.name + \"$topic\")\n}\n";
        assert_eq!(run(text, "use(topic", ")").0, "topic: Topic?");
        assert_eq!(run(text, "println(topic", "name)").0, "topic: Topic");
        assert_eq!(run(text, "log(first", ")").0, "first: Topic");
        assert_eq!(run(text, "if (first", "log(first)").0, "first: Topic?");
        assert_eq!(run(text, "println(any", "\")").0, "any: Topic, topic: Topic");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn plans_java() {
        let text = "class A {\n  static int f(int n, String s) {\n    int a = n + 1;\n    long b = 2;\n    for (int i = 0; i < n; i++) { if (i > 3) break; b += i; }\n    return (int) b + a;\n  }\n}\n";
        let p = plan(Lang::Java, text, span(text, "long b", "b += i; }")).unwrap();
        assert_eq!(p.parameters.iter().map(|p| (p.name.as_str(), p.ty.as_str())).collect::<Vec<_>>(), [("n", "int")]);
        assert_eq!(p.output, Some(Output::Declared { name: "b".into(), ty: "long".into(), mutable: true }));
        assert!(p.is_static);
        // A break whose loop is outside.
        assert_eq!(plan(Lang::Java, text, span(text, "if (i > 3) break;", "break;")).unwrap_err(), JUMP_OUTSIDE);
        let e = plan(Lang::Java, text, span(text, "n + 1", "n + 1")).unwrap();
        assert!(e.expression && e.parameters.len() == 1);
        assert_eq!(e.expression_type, "int");
        // Numeric promotion, strings, casts.
        let text = "class A {\n  void f(int i, long l, short s, String t, double d) {\n    use(i + l, s * 2, t + i, -s, (i > 0 ? d : d) / i, i << 2, (int) d + i, i == 1);\n  }\n}\n";
        let ty = |e: &str| plan(Lang::Java, text, span(text, e, e)).unwrap().expression_type;
        assert_eq!(
            ["i + l", "s * 2", "t + i", "-s", "(i > 0 ? d : d) / i", "i << 2", "(int) d + i", "i == 1"].map(ty),
            ["long", "int", "String", "int", "double", "int", "int", "boolean"]
        );
        assert_eq!(plan(Lang::Java, text, 0..5).unwrap_err(), NO_FUNCTION);
        // A whole statement's expression, without its `;`, is the statement.
        let text = "class A {\n  void f(int v) {\n    int sum = 0;\n    sum += v * 2;\n    use(sum);\n  }\n}\n";
        let p = plan(Lang::Java, text, span(text, "sum += v * 2", "v * 2")).unwrap();
        assert!(!p.expression);
        assert_eq!(&text[p.range.clone()], "sum += v * 2;");
        assert_eq!(p.output, Some(Output::Assigned { name: "sum".into(), ty: "int".into() }));
    }

    #[test]
    fn keeps_type_parameters_and_receiver() {
        use crate::domain::extract_method::{extract, signature, ExtractRequest};
        use crate::domain::imports::ImportStyle;
        let run = |lang: Lang, text: &str, from: &str, to: &str| {
            let plan = plan(lang, text, span(text, from, to)).unwrap();
            let style = if lang == Lang::Java { ImportStyle::Java } else { ImportStyle::Kotlin };
            let request = ExtractRequest {
                name: "g".into(),
                visibility: "private".into(),
                is_static: plan.is_static,
                parameters: plan.parameters.iter().map(|p| (p.name.clone(), p.ty.clone())).collect(),
                result_type: String::new(),
                order: Vec::new(),
                skipped: Vec::new(),
            };
            let e = extract(style, text, &plan, &request, "    ", &[]).unwrap();
            (signature(style, &plan, &request), format!("{}{}{}", &text[..e.range.start], e.text, &text[e.range.end..]))
        };
        // Only the type parameters the code uses, with the bounds they need.
        let text = "fun <K, V : List<K>, U> pick(m: Map<K, V>, k: K, u: U): Int {\n    val v: V = m.getValue(k)\n    return v.size\n}\n";
        let (sig, out) = run(Lang::Kotlin, text, "val v", "getValue(k)");
        assert_eq!(sig, "private fun <K, V : List<K>> g(m: Map<K, V>, k: K): V");
        assert!(out.contains("    val v = g(m, k)\n"), "{out}");
        // `where` constraints and reified parameters.
        let text = "inline fun <reified T, R> f(x: Any, r: R) where R : Comparable<R>, R : Any {\n    println(x is T)\n    println(r)\n}\n";
        assert_eq!(run(Lang::Kotlin, text, "println(x", "T)").0, "private inline fun <reified T> g(x: Any)");
        assert_eq!(run(Lang::Kotlin, text, "println(r", "(r)").0, "private fun <R> g(r: R) where R : Comparable<R>, R : Any");
        // An extension's receiver, used through `this` or a member call.
        let text = "fun <T> List<T>.second(n: Int): T {\n    val i = n + 1\n    val x: T = this[i]\n    return x\n}\n";
        let (sig, out) = run(Lang::Kotlin, text, "val x", "[i]");
        assert_eq!(sig, "private fun <T> List<T>.g(i: Int): T");
        assert!(out.contains("    val x = g(i)\n") && out.contains("private fun <T> List<T>.g(i: Int): T {\n    val x: T = this[i]\n    return x\n}"), "{out}");
        let text = "fun String.shout(n: Int) {\n    val t = uppercase()\n    println(t + n)\n}\n";
        assert_eq!(run(Lang::Kotlin, text, "val t", "+ n)").0, "private fun String.g(n: Int)");
        // `this@<function>` (a nested lambda's own `this` aside) names the new function.
        let text = "fun String.shout(n: Int) {\n    val t: String = with(n) { this@shout.repeat(this) }\n    println(t)\n}\n";
        let (sig, out) = run(Lang::Kotlin, text, "val t", "println(t)");
        assert_eq!(sig, "private fun String.g(n: Int)");
        assert!(out.contains("    val t: String = with(n) { this@g.repeat(this) }\n") && !out.contains("this@shout.repeat"), "{out}");
        // Code not using it stays a plain function.
        let text = "fun String.shout(n: Int) {\n    val m: Int = n * 2\n    println(m)\n    println(this + m)\n}\n";
        assert_eq!(run(Lang::Kotlin, text, "val m", "println(m)").0, "private fun g(n: Int): Int");
        // Java: the method's type parameters, after `static`.
        let text = "class A {\n  static <T extends Comparable<T>, U> T max(T a, T b, U u) {\n    T m = a.compareTo(b) > 0 ? a : b;\n    return m;\n  }\n}\n";
        let (sig, out) = run(Lang::Java, text, "T m =", "a : b;");
        assert_eq!(sig, "private static <T extends Comparable<T>> T g(T a, T b)");
        assert!(out.contains("    T m = g(a, b);\n"), "{out}");
    }

    #[test]
    fn finds_duplicates() {
        use crate::domain::extract_method::{extract, ExtractRequest};
        use crate::domain::imports::ImportStyle;
        // Kotlin statements with a result: the other copy's parameter is
        // another expression; a copy whose local is read after isn't one.
        let text = "class A {\n    fun f(n: Int) {\n        val a = n + 1\n        val b = a * 2\n        println(b)\n    }\n\n    fun g(m: Int) {\n        val a = (m - 1) + 1\n        val b = a * 2\n        println(b + a)\n    }\n\n    fun h(k: Int) {\n        val a = k + 1\n        val b = a * 2\n        println(b)\n    }\n}\n";
        let p = plan(Lang::Kotlin, text, span(text, "val a = n", "a * 2")).unwrap();
        let d = duplicates(Lang::Kotlin, text, &p, false);
        assert_eq!(d.iter().map(|d| d.args.clone()).collect::<Vec<_>>(), [vec!["k".to_owned()]]);
        let request = ExtractRequest { name: "twice".into(), visibility: "private".into(), is_static: false, parameters: vec![("n".into(), "Int".into())], result_type: String::new(), order: Vec::new(), skipped: Vec::new() };
        let e = extract(ImportStyle::Kotlin, text, &p, &request, "    ", &d).unwrap();
        let out = format!("{}{}{}", &text[..e.range.start], e.text, &text[e.range.end..]);
        assert!(out.contains("    fun h(k: Int) {\n        val b = twice(k)\n        println(b)"), "{out}");
        assert!(out.contains("val a = (m - 1) + 1"));
        assert_eq!(&out[e.select.clone()], "twice");
        // An expression: the same parameter must stand for the same thing.
        let text = "class A {\n  int f(int x, int y) {\n    return x * x + 1;\n  }\n  int g(int z) {\n    int q = (z + 2) * (z + 2) + 1;\n    return z * y() + 1 + q;\n  }\n  static int s(int w) { return w * w + 1; }\n  int y() { return 0; }\n}\n";
        let p = plan(Lang::Java, text, span(text, "x * x + 1", "x * x + 1")).unwrap();
        let d = duplicates(Lang::Java, text, &p, false);
        assert_eq!(d.iter().map(|d| (&text[d.range.clone()], d.args.clone())).collect::<Vec<_>>(), [("(z + 2) * (z + 2) + 1", vec!["(z + 2)".to_owned()])]);
        // A static method can call a static one.
        assert_eq!(duplicates(Lang::Java, text, &p, true).len(), 2);
        // An assigned result goes to the copy's variable.
        let text = "fun f() {\n    var s = 0\n    s += 2\n    println(s)\n    var t = 1\n    t += 2\n    println(t)\n}\n";
        let p = plan(Lang::Kotlin, text, span(text, "s += 2", "s += 2")).unwrap();
        let d = duplicates(Lang::Kotlin, text, &p, false);
        assert_eq!(d.iter().map(|d| d.assigned.clone()).collect::<Vec<_>>(), [Some("t".to_owned())]);
        let request = ExtractRequest { name: "add".into(), visibility: "private".into(), is_static: false, parameters: vec![("s".into(), "Int".into())], result_type: String::new(), order: Vec::new(), skipped: Vec::new() };
        let e = extract(ImportStyle::Kotlin, text, &p, &request, "    ", &d).unwrap();
        let out = format!("{}{}{}", &text[..e.range.start], e.text, &text[e.range.end..]);
        assert!(out.starts_with("fun f() {\n    var s = 0\n    s = add(s)\n    println(s)\n    var t = 1\n    t = add(t)\n    println(t)\n}\n\nprivate fun add(s: Int): Int {"), "{out}");
    }
}
