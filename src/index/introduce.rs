//! Introduce Variable's view of the syntax tree (Kotlin and Java): the
//! expressions at the caret IntelliJ's "Expressions" popup lists, and for
//! one of them its occurrences in the enclosing block, the statement each
//! is in, what to name it after and, in Java, its type when the
//! expression shows it.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::lang::Lang;
use super::symbols;
use crate::domain::introduce_variable::{ConstantPlan, ConstructorSite, DefaultConstructor, InitializePlace, ExpressionBody, FieldPlan, LocalToField, Extraction, Literal, NameSource, Occurrence};

const NO_EXPRESSION: &str = "Cannot find an expression to introduce";
const NOT_AN_EXPRESSION: &str = "Selected block should represent an expression";
const NO_CONTAINER: &str = "Cannot refactor in this place";
const NO_RETURN_TYPE: &str = "Cannot convert to a block body without the function's return type";

fn literal(lang: Lang, node: Node, text: &str) -> Option<Literal> {
    let t = &text[node.byte_range()];
    Some(match (lang, node.kind()) {
        (_, "string_literal") => Literal::String,
        (_, "character_literal") => Literal::Char,
        (Lang::Kotlin, "boolean_literal") | (Lang::Java, "true" | "false") => Literal::Boolean,
        (Lang::Kotlin, "long_literal") => Literal::Long,
        (Lang::Kotlin, "integer_literal" | "hex_literal" | "bin_literal" | "unsigned_literal") => Literal::Int,
        (Lang::Java, "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal") => {
            if t.ends_with(['l', 'L']) { Literal::Long } else { Literal::Int }
        }
        (Lang::Kotlin, "real_literal") | (Lang::Java, "decimal_floating_point_literal" | "hex_floating_point_literal") => {
            if t.ends_with(['f', 'F']) { Literal::Float } else { Literal::Double }
        }
        _ => return None,
    })
}

/// A value expression the variable can stand for (not a callee, a
/// declared name, an assignment's target or a type).
/// Whether a Kotlin `if`, `when` or `try` is used for its value: it is
/// initialized with, passed, returned or part of an expression, itself
/// or through the branch of one that is.
fn is_value(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        "control_structure_body" => {
            let around = parent.parent().and_then(|p| if p.kind() == "when_entry" { p.parent() } else { Some(p) });
            around.is_some_and(|p| matches!(p.kind(), "if_expression" | "when_expression") && is_value(p))
        }
        "property_declaration" | "value_argument" | "function_body" | "jump_expression" | "assignment" => true,
        kind => kind.ends_with("_expression"),
    }
}

pub(super) fn is_expression(lang: Lang, node: Node, text: &str) -> bool {
    let Some(parent) = node.parent() else { return false };
    let kind = node.kind();
    if literal(lang, node, text).is_some() {
        return true;
    }
    match lang {
        Lang::Kotlin => {
            // The callee of a call is not a value: `foo` of `foo()`.
            if parent.kind() == "call_expression" && parent.named_child(0).is_some_and(|c| c.id() == node.id()) {
                return false;
            }
            match kind {
                "simple_identifier" => {
                    let named_argument = parent.kind() == "value_argument" && node.next_sibling().is_some_and(|s| s.kind() == "=");
                    !named_argument
                        && (parent.kind().ends_with("_expression")
                            || matches!(parent.kind(), "value_argument" | "statements" | "control_structure_body" | "property_declaration" | "function_body"))
                }
                "call_expression" | "navigation_expression" | "additive_expression" | "multiplicative_expression" | "comparison_expression"
                | "equality_expression" | "conjunction_expression" | "disjunction_expression" | "elvis_expression" | "infix_expression"
                | "range_expression" | "prefix_expression" | "postfix_expression" | "as_expression" | "check_expression"
                | "parenthesized_expression" | "indexing_expression" | "lambda_literal" | "object_literal" | "this_expression" => true,
                "if_expression" | "when_expression" | "try_expression" => is_value(node),
                _ => false,
            }
        }
        Lang::Java => match kind {
            "identifier" => {
                let field = |name: &str| parent.child_by_field_name(name).is_some_and(|c| c.id() == node.id());
                match parent.kind() {
                    "binary_expression" | "unary_expression" | "argument_list" | "parenthesized_expression" | "ternary_expression" | "array_access"
                    | "return_statement" | "array_initializer" => true,
                    "field_access" | "method_invocation" => field("object"),
                    "variable_declarator" => field("value"),
                    "assignment_expression" => field("right"),
                    "cast_expression" => field("value"),
                    // `items;` and `for (… : items)`: the postfix templates' `items.var` / `.for`.
                    "expression_statement" => true,
                    "enhanced_for_statement" => field("value"),
                    _ => false,
                }
            }
            "parenthesized_expression" => !matches!(parent.kind(), "if_statement" | "while_statement" | "do_statement" | "switch_expression" | "synchronized_statement"),
            "method_invocation" | "field_access" | "binary_expression" | "unary_expression" | "object_creation_expression" | "array_access"
            | "cast_expression" | "ternary_expression" | "lambda_expression" | "array_creation_expression" | "instanceof_expression"
            | "method_reference" | "this" | "null_literal" => true,
            _ => false,
        },
        _ => false,
    }
}

/// The node spanning exactly `range` that is an expression.
pub(crate) fn expression_node<'t>(lang: Lang, root: Node<'t>, text: &str, range: Range<usize>) -> Option<Node<'t>> {
    let mut node = root.node_at(range.start, range.end)?;
    loop {
        if node.byte_range() == range && is_expression(lang, node, text) {
            return Some(node);
        }
        if node.start_byte() < range.start || node.end_byte() > range.end {
            return None;
        }
        node = node.parent()?;
    }
}

fn supported(lang: Lang) -> bool {
    matches!(lang, Lang::Kotlin | Lang::Java)
}

/// The expressions Introduce Variable can take: the selected one, or with
/// no selection the ones around the caret, innermost first (IntelliJ's
/// "Expressions" popup).
pub fn expressions_at(lang: Lang, text: &str, selection: Range<usize>) -> Result<Vec<Range<usize>>, String> {
    if !supported(lang) {
        return Err(NO_EXPRESSION.into());
    }
    let tree = symbols::parse(lang, text).ok_or(NO_EXPRESSION)?;
    let root = tree.root_node();
    if !selection.is_empty() {
        let s = &text[selection.clone()];
        let start = selection.start + (s.len() - s.trim_start().len());
        let end = selection.end - (s.len() - s.trim_end().len());
        return expression_node(lang, root, text, start..end).map(|n| vec![n.byte_range()]).ok_or_else(|| NOT_AN_EXPRESSION.into());
    }
    let mut out: Vec<Range<usize>> = Vec::new();
    // The caret right after a name still means it.
    for at in [selection.start, selection.start.saturating_sub(1)] {
        let Some(mut node) = root.node_at(at, at) else { continue };
        loop {
            if is_expression(lang, node, text) && !out.contains(&node.byte_range()) {
                out.push(node.byte_range());
            }
            match node.parent() {
                Some(p) if !matches!(p.kind(), "statements" | "block" | "constructor_body" | "class_body" | "source_file" | "program") => node = p,
                _ => break,
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    if out.is_empty() { Err(NO_EXPRESSION.into()) } else { Ok(out) }
}

fn is_block(lang: Lang, node: Node) -> bool {
    match lang {
        Lang::Kotlin => node.kind() == "statements",
        // A Java constructor's body is a block of its own kind.
        _ => matches!(node.kind(), "block" | "constructor_body"),
    }
}

/// The statement of `node`: its ancestor directly in a block.
fn statement_of<'t>(lang: Lang, node: Node<'t>) -> Option<Node<'t>> {
    let mut n = node;
    loop {
        let parent = n.parent()?;
        if is_block(lang, parent) {
            return Some(n);
        }
        n = parent;
    }
}

/// The expression is its statement (`foo()` on its own).
fn is_whole(lang: Lang, node: Node, statement: Node) -> bool {
    match lang {
        Lang::Kotlin => node.id() == statement.id(),
        _ => statement.kind() == "expression_statement" && statement.named_child(0).is_some_and(|c| c.id() == node.id()),
    }
}

pub(super) fn normalized(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

pub(crate) fn name_source(lang: Lang, node: Node, text: &str) -> NameSource {
    let t = |n: Node| text[n.byte_range()].to_owned();
    if let Some(l) = literal(lang, node, text) {
        return NameSource::Literal(l);
    }
    // The last name in a dotted chain: `a.b.getC` → `getC`.
    let last_name = |n: Node| {
        let s = t(n);
        s.rsplit('.').next().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_'))
    };
    let source = match (lang, node.kind()) {
        (Lang::Kotlin, "call_expression") => node.named_child(0).and_then(last_name),
        (Lang::Kotlin, "navigation_expression") | (_, "simple_identifier" | "identifier") => last_name(node),
        (Lang::Kotlin | Lang::Java, "parenthesized_expression") => {
            return node.named_child(0).map_or(NameSource::Unknown, |inner| name_source(lang, inner, text));
        }
        (Lang::Java, "method_invocation") => node.child_by_field_name("name").map(t),
        (Lang::Java, "field_access") => node.child_by_field_name("field").map(t),
        (Lang::Java, "object_creation_expression" | "cast_expression") => {
            node.child_by_field_name("type").map(t).map(|ty| ty.split('<').next().unwrap_or(&ty).rsplit('.').next().unwrap_or_default().to_owned())
        }
        _ => None,
    };
    if let Some(name) = source {
        return NameSource::Name(name);
    }
    match boolean_or_string(lang, node, text) {
        Some(l) => NameSource::Literal(l),
        None => NameSource::Unknown,
    }
}

/// Comparisons and logic are booleans; `+` with a string is a string.
fn boolean_or_string(lang: Lang, node: Node, text: &str) -> Option<Literal> {
    match node.kind() {
        "comparison_expression" | "equality_expression" | "conjunction_expression" | "disjunction_expression" | "check_expression"
        | "instanceof_expression" => Some(Literal::Boolean),
        "binary_expression" => {
            let op = node.child_by_field_name("operator").map(|o| &text[o.byte_range()])?;
            match op {
                "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||" => Some(Literal::Boolean),
                "+" if has_string(lang, node, text) => Some(Literal::String),
                _ => None,
            }
        }
        "additive_expression" if has_string(lang, node, text) => Some(Literal::String),
        _ => None,
    }
}

fn has_string(lang: Lang, node: Node, text: &str) -> bool {
    let mut cursor = node.walk();
    let children: Vec<Node> = node.named_children(&mut cursor).collect();
    children.into_iter().any(|c| literal(lang, c, text) == Some(Literal::String) || boolean_or_string(lang, c, text) == Some(Literal::String))
}

pub(crate) fn java_type(node: Node, text: &str) -> Option<String> {
    if let Some(l) = literal(Lang::Java, node, text) {
        return Some(l.java_type().to_owned());
    }
    match node.kind() {
        "object_creation_expression" | "cast_expression" => node.child_by_field_name("type").map(|t| text[t.byte_range()].to_owned()),
        "parenthesized_expression" => node.named_child(0).and_then(|n| java_type(n, text)),
        _ => boolean_or_string(Lang::Java, node, text).map(|l| l.java_type().to_owned()),
    }
}

/// The Kotlin type an expression shows: a literal's, a constructor
/// call's (`Foo<Int>(…)`; not in Compose files, whose capitalized calls
/// are composables), a cast's, a comparison's or a string concatenation's.
pub(crate) fn kotlin_type(node: Node, text: &str) -> Option<String> {
    if node.kind() == "unsigned_literal" {
        return None;
    }
    if let Some(l) = literal(Lang::Kotlin, node, text) {
        return Some(l.kotlin_type().to_owned());
    }
    match node.kind() {
        "call_expression" => {
            let callee = node.named_child(0).filter(|c| c.kind() == "simple_identifier")?;
            let name = &text[callee.byte_range()];
            if !name.starts_with(|c: char| c.is_uppercase()) || text.contains("import androidx.compose") {
                return None;
            }
            let suffix = node.named_child(1)?;
            let mut cursor = suffix.walk();
            let arguments = suffix.named_children(&mut cursor).find(|c| c.kind() == "type_arguments").map(|t| &text[t.byte_range()]).unwrap_or_default();
            Some(format!("{name}{arguments}"))
        }
        "as_expression" => {
            let ty = node.named_child((node.named_child_count() as u32).checked_sub(1)?)?;
            let safe = text[node.byte_range()].contains("as?");
            Some(format!("{}{}", &text[ty.byte_range()], if safe { "?" } else { "" }))
        }
        "parenthesized_expression" => node.named_child(0).and_then(|n| kotlin_type(n, text)),
        "simple_identifier" => parameter_type(node, text),
        "additive_expression" | "multiplicative_expression" if boolean_or_string(Lang::Kotlin, node, text).is_none() => {
            // Arithmetic on numbers: the widest of its operands' types.
            const NUMBERS: [&str; 4] = ["Int", "Long", "Float", "Double"];
            let (left, right) = (node.named_child(0)?, node.named_child(1)?);
            let rank = |n: Node| kotlin_type(n, text).and_then(|t| NUMBERS.iter().position(|x| *x == t));
            Some(NUMBERS[rank(left)?.max(rank(right)?)].to_owned())
        }
        _ => boolean_or_string(Lang::Kotlin, node, text).map(|l| l.kotlin_type().to_owned()),
    }
}

/// The declared type of the parameter of the enclosing function `name` is.
fn parameter_type(name: Node, text: &str) -> Option<String> {
    let wanted = &text[name.byte_range()];
    let mut function = name.parent()?;
    while function.kind() != "function_declaration" {
        if matches!(function.kind(), "lambda_literal" | "class_body") {
            return None;
        }
        function = function.parent()?;
    }
    let mut cursor = function.walk();
    let parameters = function.named_children(&mut cursor).find(|c| c.kind() == "function_value_parameters")?;
    let mut cursor = parameters.walk();
    let found = parameters.named_children(&mut cursor).filter(|p| p.kind() == "parameter").find_map(|p| {
        let (n, t) = (p.named_child(0)?, p.named_child(1)?);
        (&text[n.byte_range()] == wanted).then(|| text[t.byte_range()].to_owned())
    });
    found
}

/// Kotlin: the expression body (`fun f() = …`) `node` is in, unless a
/// block around it is closer.
fn expression_body<'t>(node: Node<'t>) -> Option<Node<'t>> {
    let mut n = node;
    while let Some(p) = n.parent() {
        match p.kind() {
            "statements" | "class_body" | "lambda_literal" => return None,
            "function_body" => return (p.child(0).is_some_and(|c| c.kind() == "=") && p.parent().is_some_and(|f| f.kind() == "function_declaration")).then_some(p),
            _ => n = p,
        }
    }
    None
}

/// The block body an expression body becomes: its range, expression,
/// the function's indentation and the return type to write.
fn block_body(body: Node, text: &str) -> Result<ExpressionBody, String> {
    let function = body.parent().ok_or(NO_CONTAINER)?;
    let expression = body.named_child(0).ok_or(NO_CONTAINER)?;
    let line = text[..function.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let indent = text[line..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let mut cursor = function.walk();
    let parameters = function.named_children(&mut cursor).find(|c| c.kind() == "function_value_parameters").ok_or(NO_CONTAINER)?;
    let declared = text[parameters.end_byte()..body.start_byte()].contains(':');
    let return_type = if declared { None } else { Some((parameters.end_byte(), kotlin_type(expression, text).ok_or(NO_RETURN_TYPE)?)) };
    Ok(ExpressionBody { range: body.byte_range(), expression: expression.byte_range(), indent, return_type })
}

/// Names declared in the function around `node` (parameters and locals):
/// the new variable must not clash with them.
fn declared_names(lang: Lang, node: Node, text: &str) -> Vec<String> {
    let mut scope = node;
    while let Some(p) = scope.parent() {
        scope = p;
        if matches!(scope.kind(), "function_declaration" | "method_declaration" | "constructor_declaration" | "anonymous_initializer" | "secondary_constructor") {
            break;
        }
    }
    let mut out = Vec::new();
    let mut stack = vec![scope];
    while let Some(n) = stack.pop() {
        let declares = match (lang, n.kind()) {
            (Lang::Kotlin, "simple_identifier") => n.parent().is_some_and(|p| matches!(p.kind(), "variable_declaration" | "parameter" | "lambda_parameter" | "class_parameter")),
            (Lang::Java, "identifier") => n.parent().is_some_and(|p| {
                matches!(p.kind(), "variable_declarator" | "formal_parameter" | "catch_formal_parameter" | "enhanced_for_statement" | "inferred_parameters" | "lambda_expression")
                    && (p.child_by_field_name("name").is_some_and(|c| c.id() == n.id()) || matches!(p.kind(), "inferred_parameters" | "lambda_expression"))
            }),
            _ => false,
        };
        if declares {
            out.push(text[n.byte_range()].to_owned());
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    out
}

/// Introduce Variable for the expression at `range`: its occurrences in
/// the block around it, what to name it after, its Java type, and the
/// names already declared there.
pub fn extraction(lang: Lang, text: &str, range: Range<usize>) -> Result<(Extraction, Vec<String>), String> {
    let tree = symbols::parse(lang, text).ok_or(NO_EXPRESSION)?;
    let root = tree.root_node();
    let node = expression_node(lang, root, text, range).ok_or(NOT_AN_EXPRESSION)?;
    let body = if lang == Lang::Kotlin { expression_body(node) } else { None };
    let block = match body {
        Some(body) => body,
        None => statement_of(lang, node).and_then(|s| s.parent()).ok_or(NO_CONTAINER)?,
    };
    let body = body.map(|b| block_body(b, text)).transpose()?;
    let wanted = (node.kind(), normalized(&text[node.byte_range()]));
    let mut occurrences = Vec::new();
    let mut stack = vec![block];
    let mut found: Vec<Node> = Vec::new();
    while let Some(n) = stack.pop() {
        if n.kind() == wanted.0 && is_expression(lang, n, text) && normalized(&text[n.byte_range()]) == wanted.1 {
            found.push(n);
            continue;
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    found.sort_by_key(|n| n.start_byte());
    let mut selected = 0;
    for n in found {
        // Its statement in this block.
        let mut s = n;
        while let Some(p) = s.parent() {
            if p.id() == block.id() {
                break;
            }
            s = p;
        }
        if n.id() == node.id() {
            selected = occurrences.len();
        }
        let whole = if body.is_some() { s.id() == n.id() } else { is_whole(lang, n, s) };
        occurrences.push(Occurrence { range: n.byte_range(), statement: s.byte_range(), whole });
    }
    let extraction = Extraction {
        occurrences,
        selected,
        source: name_source(lang, node, text),
        java_type: (lang == Lang::Java).then(|| java_type(node, text)).flatten(),
        kotlin_type: (lang == Lang::Kotlin).then(|| kotlin_type(node, text)).flatten(),
        body,
    };
    Ok((extraction, declared_names(lang, node, text)))
}

const NON_CONSTANT_KOTLIN: &str = "Can't introduce constant for non constant expression";
const NON_CONSTANT_JAVA: &str = "Selected expression cannot be a constant initializer";

/// Kotlin conversions and operators a constant expression may call
/// (`1.toByte()`, `0xFF.and(0x0F)`): Kotlin evaluates them at compile time.
const KOTLIN_CONST_CALLS: &[&str] = &[
    "toByte", "toShort", "toInt", "toLong", "toFloat", "toDouble", "toChar", "toUByte", "toUShort", "toUInt", "toULong", "and", "or", "xor", "inv", "shl", "shr",
    "ushr", "plus", "minus", "times", "div", "rem", "compareTo", "equals", "not", "unaryMinus", "unaryPlus",
];

/// Kotlin's names declared `const val` in the file.
fn kotlin_consts(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in text.match_indices("const val ") {
        if text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let name: String = text[i + 10..].trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !name.is_empty() {
            out.push(name);
        }
    }
    out
}

/// Whether Kotlin can evaluate the expression at compile time (IntelliJ
/// asks the compiler; this is the same rule on the syntax).
fn kotlin_constant(node: Node, text: &str, consts: &[String]) -> bool {
    let named: Vec<Node> = {
        let mut cursor = node.walk();
        node.named_children(&mut cursor).collect()
    };
    match node.kind() {
        // Templates of constants (`"v$VERSION"`) are constant too.
        "string_literal" => named.iter().all(|c| match c.kind() {
            "interpolated_identifier" => consts.iter().any(|k| k == &text[c.byte_range()]),
            "interpolated_expression" => c.named_child(0).is_some_and(|e| kotlin_constant(e, text, consts)),
            _ => true,
        }),
        _ if literal(Lang::Kotlin, node, text).is_some() => true,
        "simple_identifier" => consts.iter().any(|c| c == &text[node.byte_range()]),
        "parenthesized_expression" | "prefix_expression" | "additive_expression" | "multiplicative_expression" | "comparison_expression"
        | "equality_expression" | "conjunction_expression" | "disjunction_expression" => named.iter().all(|c| kotlin_constant(*c, text, consts)),
        // `a shl 2`: its operator is a name.
        "infix_expression" => named.len() == 3 && kotlin_constant(named[0], text, consts) && kotlin_constant(named[2], text, consts),
        "call_expression" => {
            let (Some(callee), Some(suffix)) = (named.first(), named.get(1)) else { return false };
            if callee.kind() != "navigation_expression" {
                return false;
            }
            let receiver = callee.named_child(0);
            let method = text[callee.byte_range()].rsplit('.').next().unwrap_or_default().trim();
            let mut args = Vec::new();
            let mut stack = vec![*suffix];
            while let Some(n) = stack.pop() {
                if n.kind() == "value_argument" {
                    args.extend(n.named_child((n.named_child_count() as u32).saturating_sub(1)));
                    continue;
                }
                let mut cursor = n.walk();
                stack.extend(n.named_children(&mut cursor));
            }
            KOTLIN_CONST_CALLS.contains(&method)
                && receiver.is_some_and(|r| kotlin_constant(r, text, consts))
                && args.iter().all(|a| kotlin_constant(*a, text, consts))
        }
        _ => false,
    }
}

/// Whether a Java expression can initialize a static field: it uses no
/// local, parameter, `this` or instance field (an unqualified lower-case
/// name not declared static in the file).
fn java_static_safe(node: Node, text: &str, locals: &[String]) -> bool {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "this" | "super" => return false,
            "identifier" => {
                let parent = n.parent();
                let named_part = parent.is_some_and(|p| {
                    ["name", "field", "type"].iter().any(|f| p.child_by_field_name(f).is_some_and(|c| c.id() == n.id()))
                });
                let name = &text[n.byte_range()];
                // Declared `static … name =` / `;` somewhere in the file.
                let static_field = text.match_indices(name).any(|(i, _)| {
                    let line_start = text[..i].rfind('\n').map_or(0, |j| j + 1);
                    let line = &text[line_start..i];
                    line.contains("static ") && !line.contains('(') && text[i + name.len()..].trim_start().starts_with(['=', ';'])
                });
                let class_like = name.chars().next().is_some_and(char::is_uppercase);
                if !named_part && (locals.iter().any(|l| l == name) || !class_like && !static_field) {
                    return false;
                }
            }
            _ => {}
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    true
}

/// Introduce Constant for the expression at `range`: whether it can be
/// one, its occurrences in the file, and where the constant goes.
pub fn constant(lang: Lang, text: &str, range: Range<usize>) -> Result<(ConstantPlan, Vec<String>), String> {
    let tree = symbols::parse(lang, text).ok_or(NO_EXPRESSION)?;
    let root = tree.root_node();
    let node = expression_node(lang, root, text, range).ok_or(NOT_AN_EXPRESSION)?;
    match lang {
        Lang::Kotlin if !kotlin_constant(node, text, &kotlin_consts(text)) => return Err(NON_CONSTANT_KOTLIN.into()),
        Lang::Java if !java_static_safe(node, text, &declared_names(lang, node, text)) => return Err(NON_CONSTANT_JAVA.into()),
        _ => {}
    }
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut interface = false;
    let (mut class_name, mut class_fields) = (String::new(), Vec::new());
    let (insert_at, indent) = match lang {
        Lang::Kotlin => {
            // Before the top-level declaration holding it, its doc comment
            // staying with it.
            let mut top = node;
            while let Some(p) = top.parent() {
                if p.parent().is_none() {
                    break;
                }
                top = p;
            }
            let mut start = top;
            while let Some(prev) = start.prev_sibling().filter(|p| p.kind().contains("comment") && text[p.end_byte()..start.start_byte()].matches('\n').count() <= 1) {
                start = prev;
            }
            (line_start(start.start_byte()), String::new())
        }
        _ => {
            // First in the nearest class that can hold a static field.
            let mut n = node;
            let body = loop {
                let p = n.parent().ok_or(NO_CONTAINER)?;
                if matches!(p.kind(), "class_body" | "interface_body" | "enum_body" | "annotation_type_body") {
                    let class = p.parent().ok_or(NO_CONTAINER)?;
                    let top_level = class.parent().is_some_and(|g| g.kind() == "program");
                    let is_static = class.named_child(0).is_some_and(|m| m.kind() == "modifiers" && text[m.byte_range()].split_whitespace().any(|w| w == "static"));
                    if top_level || is_static || class.kind() != "class_declaration" {
                        break p;
                    }
                }
                n = p;
            };
            let first = body.named_child(0).ok_or(NO_CONTAINER)?;
            let at = line_start(first.start_byte());
            let indent: String = text[at..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            // After the last field of the class it uses: no forward reference.
            let used = identifiers(node, text);
            class_name = body.parent().and_then(|c| c.child_by_field_name("name")).map(|n| text[n.byte_range()].to_owned()).unwrap_or_default();
            let mut cursor = body.walk();
            for m in body.named_children(&mut cursor).filter(|m| m.kind() == "field_declaration" || m.kind() == "constant_declaration") {
                let mut c = m.walk();
                for d in m.named_children(&mut c).filter(|d| d.kind() == "variable_declarator") {
                    if let Some(n) = d.child_by_field_name("name").map(|n| &text[n.byte_range()]).filter(|n| used.contains(n)) {
                        class_fields.push(n.to_owned());
                    }
                }
            }
            let mut cursor = body.walk();
            let after = body
                .named_children(&mut cursor)
                .filter(|m| m.kind() == "field_declaration" || m.kind() == "constant_declaration")
                .filter(|m| {
                    let mut c = m.walk();
                    m.named_children(&mut c).filter(|d| d.kind() == "variable_declarator").any(|d| d.child_by_field_name("name").is_some_and(|n| used.contains(&&text[n.byte_range()])))
                })
                .map(|m| m.end_byte())
                .max();
            let at = match after {
                Some(end) => text[end..].find('\n').map_or(text.len(), |i| end + i + 1),
                None => at,
            };
            interface = matches!(body.kind(), "interface_body" | "annotation_type_body");
            (at, indent)
        }
    };
    let wanted = (node.kind(), normalized(&text[node.byte_range()]));
    let mut found: Vec<Node> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.kind() == wanted.0 && is_expression(lang, n, text) && normalized(&text[n.byte_range()]) == wanted.1 {
            found.push(n);
            continue;
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    found.sort_by_key(|n| n.start_byte());
    let selected = found.iter().position(|n| n.id() == node.id()).unwrap_or(0);
    let plain = node.named_child_count() <= 1 || lang == Lang::Java;
    let string_content = (node.kind() == "string_literal" && plain).then(|| text[node.byte_range()].trim_matches('"').to_owned());
    let plan = ConstantPlan {
        occurrences: found.iter().map(|n| n.byte_range()).collect(),
        selected,
        insert_at,
        indent,
        source: name_source(lang, node, text),
        java_type: (lang == Lang::Java).then(|| java_type(node, text)).flatten(),
        string_content,
        interface,
        class_name,
        class_fields,
    };
    // Every name in the file: a new constant must not shadow or clash.
    let taken = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    Ok((plan, taken))
}

/// The Java local variable whose declared name is at `range`.
pub fn local_name_at(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let tree = symbols::parse(Lang::Java, text)?;
    // The caret at the name's end too.
    [range.start, range.start.saturating_sub(1)].into_iter().find_map(|at| {
        let n = tree.root_node().node_at(at, at)?;
        let declarator = n.parent().filter(|p| p.kind() == "variable_declarator" && p.child_by_field_name("name") == Some(n))?;
        declarator.parent().filter(|d| d.kind() == "local_variable_declaration")?;
        (range.end <= n.end_byte()).then(|| n.byte_range())
    })
}

/// Introduce Field (Java) for the expression at `range`, or for the local
/// variable declared there (which becomes the field): the edit's plan and
/// the names already used in the class.
pub fn field(text: &str, range: Range<usize>) -> Result<(FieldPlan, Vec<String>), String> {
    let tree = symbols::parse(Lang::Java, text).ok_or(NO_EXPRESSION)?;
    let root = tree.root_node();
    let local = local_name_at(text, range.clone());
    let node = match &local {
        Some(name) => root.node_at(name.start, name.end).ok_or(NO_EXPRESSION)?,
        None => expression_node(Lang::Java, root, text, range.clone()).ok_or(NOT_AN_EXPRESSION)?,
    };
    // The class it goes into, and whether it's in static code there.
    let mut is_static = false;
    let mut in_code = false;
    let mut n = node;
    let body = loop {
        let p = n.parent().ok_or(NO_CONTAINER)?;
        let modified_static = |m: Node| m.named_child(0).is_some_and(|m| m.kind() == "modifiers" && text[m.byte_range()].split_whitespace().any(|w| w == "static"));
        match p.kind() {
            "method_declaration" | "constructor_declaration" => {
                in_code = true;
                is_static |= modified_static(p);
            }
            "static_initializer" => (in_code, is_static) = (true, true),
            "class_body" | "enum_body_declarations" => break p,
            "interface_body" | "annotation_type_body" => return Err("Cannot introduce a field in an interface".into()),
            "block" if p.parent().is_some_and(|g| g.kind() == "class_body") => in_code = true,
            _ => {}
        }
        n = p;
    };
    if !in_code {
        return Err(NO_CONTAINER.into());
    }
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let members: Vec<Node> = {
        let mut cursor = body.walk();
        body.named_children(&mut cursor).filter(|m| !m.kind().contains("comment")).collect()
    };
    // After the last field, else before the first member.
    let last_field = members.iter().rev().find(|m| m.kind() == "field_declaration");
    let anchor = *last_field.or(members.first()).ok_or(NO_CONTAINER)?;
    let insert_at = match last_field {
        Some(f) => text[f.end_byte()..].find('\n').map_or(text.len(), |i| f.end_byte() + i + 1),
        None => line_start(anchor.start_byte()),
    };
    let indent: String = text[line_start(anchor.start_byte())..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let class_name = body.parent().and_then(|c| c.child_by_field_name("name")).map(|n| &text[n.byte_range()]);
    let qualifier = match class_name.filter(|_| is_static) {
        Some(class) => format!("{class}."),
        None => "this.".to_owned(),
    };
    // IntelliJ makes it `final` when the only constructor assigns it, not
    // inside an `if` or a loop.
    let only_constructor = !is_static && members.iter().filter(|m| m.kind() == "constructor_declaration").count() == 1;
    let in_constructor = |n: Node| {
        let statement = std::iter::successors(Some(n), |n| n.parent()).find(|n| n.parent().is_some_and(|p| matches!(p.kind(), "block" | "constructor_body")));
        only_constructor && statement.and_then(|s| s.parent()).is_some_and(|p| p.kind() == "constructor_body")
    };
    let mut plan = FieldPlan {
        extraction: None,
        local: None,
        insert_at,
        indent,
        is_static,
        after_field: last_field.is_some(),
        shadowed: Vec::new(),
        qualifier,
        is_final: false,
        places: Vec::new(),
        written: false,
        in_constructor: false,
        constructors: Vec::new(),
        default_constructor: None,
    };
    // The constructor the expression is in, and the others.
    let current = std::iter::successors(Some(node), |n| n.parent()).take_while(|n| n.id() != body.id()).find(|n| n.kind() == "constructor_declaration");
    plan.in_constructor = current.is_some();
    plan.constructors = members
        .iter()
        .filter(|m| m.kind() == "constructor_declaration" && current.is_none_or(|c| c.id() != m.id()))
        .filter_map(|m| constructor_site(text, *m))
        .collect();
    // An anonymous class has no constructor of its own.
    let has_constructor = members.iter().any(|m| m.kind() == "constructor_declaration");
    plan.default_constructor = class_name.filter(|_| !has_constructor).map(|class| DefaultConstructor {
        head: if body.kind() == "class_body" { format!("public {class}()") } else { format!("{class}()") },
        unit: crate::domain::surround::indent_unit(text),
    });
    let constructible = !is_static && class_name.is_some() && !(plan.in_constructor && members.iter().filter(|m| m.kind() == "constructor_declaration").count() == 1);
    // A parameter's or local's name can be the field's (`this.name`);
    // another field's can't.
    let taken: Vec<String> = members
        .iter()
        .filter(|m| m.kind() == "field_declaration")
        .flat_map(|m| m.children_by_field_name("declarator", &mut m.walk()).filter_map(|d| d.child_by_field_name("name")).map(|n| text[n.byte_range()].to_owned()).collect::<Vec<_>>())
        .collect();
    let Some(name_range) = local else {
        plan.shadowed = declared_names(Lang::Java, node, text);
        plan.is_final = in_constructor(node);
        let found = extraction(Lang::Java, text, range)?.0;
        plan.written = found.occurrences.iter().any(|o| root.node_at(o.range.start, o.range.end).is_some_and(assigned_to));
        plan.places = initialize_places(text, node, body, &plan.shadowed, constructible);
        plan.extraction = Some(found);
        return Ok((plan, taken));
    };
    let name = &text[name_range.clone()];
    let declarator = node.parent().ok_or(NO_CONTAINER)?;
    let declaration = declarator.parent().ok_or(NO_CONTAINER)?;
    let mut cursor = declaration.walk();
    if declaration.named_children(&mut cursor).filter(|c| c.kind() == "variable_declarator").count() > 1 {
        return Err("Declare the variable on its own first".into());
    }
    let ty = declaration.child_by_field_name("type").map(|t| text[t.byte_range()].to_owned()).filter(|t| t != "var").ok_or("Cannot perform refactoring without a type")?;
    if members.iter().filter(|m| m.kind() == "field_declaration").any(|m| {
        let mut c = m.walk();
        m.named_children(&mut c).any(|d| d.child_by_field_name("name").is_some_and(|n| &text[n.byte_range()] == name))
    }) {
        return Err(format!("A field named '{name}' already exists"));
    }
    // Its uses: the plain names after it in its block (Java can't declare
    // the name again there).
    let block = declaration.parent().ok_or(NO_CONTAINER)?;
    let mut uses = Vec::new();
    let mut stack = vec![block];
    while let Some(n) = stack.pop() {
        if n.kind() == "identifier" && n.start_byte() >= declarator.end_byte() && &text[n.byte_range()] == name {
            let member = n.parent().is_some_and(|p| {
                p.kind() == "field_access" && p.child_by_field_name("field") == Some(n) || p.kind() == "method_invocation" && p.child_by_field_name("name") == Some(n)
            });
            if !member {
                uses.push(n.byte_range());
            }
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    uses.sort_by_key(|r| r.start);
    let written = |r: &Range<usize>| root.node_at(r.start, r.end).is_some_and(assigned_to);
    plan.written = uses.iter().any(written);
    plan.is_final = declarator.child_by_field_name("value").is_some() && !plan.written && in_constructor(declaration);
    // Without a value there is nothing to initialize anywhere else.
    plan.places = match declarator.child_by_field_name("value") {
        Some(value) => initialize_places(text, value, body, &declared_names(Lang::Java, node, text), constructible),
        None => vec![InitializePlace::CurrentMethod],
    };
    plan.local = Some(LocalToField {
        declaration: declaration.byte_range(),
        name: name_range,
        initialized: declarator.child_by_field_name("value").map(|v| v.byte_range()),
        ty,
        uses,
    });
    Ok((plan, taken))
}

/// Whether the expression `n` is assigned to or incremented.
fn assigned_to(n: Node) -> bool {
    n.parent().is_some_and(|p| p.kind() == "update_expression" || p.kind() == "assignment_expression" && p.child_by_field_name("left") == Some(n))
}

/// What Introduce Field's "Initialize in:" offers for `value`, in the
/// class whose body is `body` (IntelliJ's
/// `getInitializationPlaceParameters`): not in the declaration when it uses
/// the method's `locals` or a field without an initializer, and not in the
/// constructors when it uses a local or such a field that isn't `final`, or
/// when they aren't `constructible` for it. Inside `this(…)` or `super(…)`
/// nothing can be assigned before it: only the declaration.
fn initialize_places(text: &str, value: Node, body: Node, locals: &[String], constructible: bool) -> Vec<InitializePlace> {
    let (mut uses_local, mut uses_field, mut field_not_final) = (false, false, false);
    let mut stack = vec![value];
    while let Some(n) = stack.pop() {
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
        if n.kind() != "identifier" {
            continue;
        }
        let Some(parent) = n.parent() else { continue };
        let is = |field: &str| parent.child_by_field_name(field).is_some_and(|c| c.id() == n.id());
        // A member's or a declaration's name, not a use of a variable.
        let named = matches!(parent.kind(), "field_access") && is("field")
            || matches!(parent.kind(), "method_invocation" | "variable_declarator" | "formal_parameter") && is("name")
            || matches!(parent.kind(), "inferred_parameters" | "lambda_expression" | "method_reference" | "annotation" | "marker_annotation");
        if named {
            continue;
        }
        let name = &text[n.byte_range()];
        if locals.iter().any(|l| l == name) {
            // Not one the expression declares itself (a lambda's parameter).
            uses_local |= !declares(text, value, name);
            continue;
        }
        // The nearest enclosing class's field of the name.
        let field = std::iter::successors(Some(body), |n| n.parent()).filter(|n| matches!(n.kind(), "class_body" | "enum_body_declarations")).find_map(|class| {
            let mut cursor = class.walk();
            let found = class.named_children(&mut cursor).filter(|m| m.kind() == "field_declaration").find_map(|m| {
                let declarator = m.children_by_field_name("declarator", &mut m.walk()).find(|d| d.child_by_field_name("name").is_some_and(|c| &text[c.byte_range()] == name))?;
                let is_final = m.named_child(0).is_some_and(|c| c.kind() == "modifiers" && text[c.byte_range()].split_whitespace().any(|w| w == "final"));
                Some((declarator.child_by_field_name("value").is_some(), is_final))
            });
            found
        });
        if let Some((initialized, is_final)) = field.filter(|(initialized, _)| !initialized) {
            uses_field |= !initialized;
            field_not_final |= !is_final;
        }
    }
    let delegated = std::iter::successors(Some(value), |n| n.parent()).any(|n| n.kind() == "explicit_constructor_invocation");
    let mut places = Vec::new();
    if !delegated {
        places.push(InitializePlace::CurrentMethod);
    }
    if !uses_local && !uses_field {
        places.push(InitializePlace::FieldDeclaration);
    }
    if !delegated && !uses_local && !field_not_final && constructible {
        places.push(InitializePlace::Constructor);
    }
    places
}

/// Whether `node`'s subtree declares a variable called `name`.
fn declares(text: &str, node: Node, name: &str) -> bool {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind() == "identifier" && &text[n.byte_range()] == name {
            let declaring = n.parent().is_some_and(|p| {
                matches!(p.kind(), "inferred_parameters" | "lambda_expression") && p.child_by_field_name("body").is_none_or(|b| b.id() != n.id())
                    || matches!(p.kind(), "formal_parameter" | "variable_declarator") && p.child_by_field_name("name").is_some_and(|c| c.id() == n.id())
            });
            if declaring {
                return true;
            }
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    false
}

/// Where `constructor` assigns a new field: at the end of its body. None
/// for one that starts with `this(…)` (the other constructor assigns it).
fn constructor_site(text: &str, constructor: Node) -> Option<ConstructorSite> {
    let block = constructor.child_by_field_name("body")?;
    let mut cursor = block.walk();
    let statements: Vec<Node> = block.named_children(&mut cursor).collect();
    let first = statements.iter().find(|s| !s.kind().contains("comment"));
    if first.is_some_and(|s| s.kind() == "explicit_constructor_invocation" && text[s.byte_range()].starts_with("this")) {
        return None;
    }
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let indent_of = |at: usize| text[line_start(at)..].chars().take_while(|c| *c == ' ' || *c == '\t').collect::<String>();
    let (open, close) = (block.start_byte() + 1, block.end_byte() - 1);
    let outer = indent_of(constructor.start_byte());
    let inner = match statements.last().filter(|s| text[line_start(s.start_byte())..s.start_byte()].trim().is_empty()) {
        Some(s) => indent_of(s.start_byte()),
        None => format!("{outer}{}", crate::domain::surround::indent_unit(text)),
    };
    let shadowed = declared_names(Lang::Java, block, text);
    Some(if statements.is_empty() {
        ConstructorSite { range: open..close, before: format!("\n{inner}"), after: format!("\n{outer}"), shadowed }
    } else if text[line_start(close)..close].trim().is_empty() {
        ConstructorSite { range: line_start(close)..line_start(close), before: inner, after: "\n".into(), shadowed }
    } else {
        ConstructorSite { range: close..close, before: format!("\n{inner}"), after: format!("\n{outer}"), shadowed }
    })
}

/// Where Introduce Constant's "Move to another class" puts the constant
/// in a Java file's class named `class` (a nested one too): before its
/// first member (an enum's, after its constants), or in its empty body.
pub fn constant_slot(text: &str, class: &str) -> Result<crate::domain::introduce_variable::ConstantSlot, String> {
    use crate::domain::introduce_variable::ConstantSlot;
    let not_found = || format!("Class {class} not found");
    let tree = symbols::parse(Lang::Java, text).ok_or_else(not_found)?;
    let mut stack = vec![tree.root_node()];
    let declaration = loop {
        let n = stack.pop().ok_or_else(not_found)?;
        let is_class = matches!(n.kind(), "class_declaration" | "interface_declaration" | "enum_declaration" | "annotation_type_declaration");
        if is_class && n.child_by_field_name("name").is_some_and(|name| &text[name.byte_range()] == class) {
            break n;
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    };
    let body = declaration.child_by_field_name("body").ok_or_else(not_found)?;
    let interface = matches!(body.kind(), "interface_body" | "annotation_type_body");
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let class_indent: String = text[line_start(declaration.start_byte())..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let unit = crate::domain::surround::indent_unit(text);
    let members = if body.kind() == "enum_body" {
        let mut cursor = body.walk();
        let declarations = body.named_children(&mut cursor).find(|c| c.kind() == "enum_body_declarations");
        match declarations {
            Some(d) => d,
            None => return Err(format!("Cannot add a constant to enum {class} without a ';' after its constants")),
        }
    } else {
        body
    };
    let first = {
        let mut cursor = members.walk();
        let first = members.named_children(&mut cursor).find(|c| !c.kind().contains("comment"));
        first
    };
    match first {
        Some(first) if text[line_start(first.start_byte())..first.start_byte()].trim().is_empty() => {
            let at = line_start(first.start_byte());
            let indent = text[at..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            Ok(ConstantSlot { insert_at: at, indent, interface, blank_after: true, after: String::new() })
        }
        _ => {
            // An empty body (or members on the brace's line): on a new
            // line after the `{` (an enum's `;`).
            let open = if members.kind() == "enum_body_declarations" { members.start_byte() } else { body.start_byte() };
            let after = open + 1;
            let ends_line = text[after..].starts_with('\n');
            let at = if ends_line { after + 1 } else { after };
            let indent = format!("{class_indent}{unit}");
            if ends_line {
                Ok(ConstantSlot { insert_at: at, indent, interface, blank_after: first.is_some(), after: String::new() })
            } else {
                Ok(ConstantSlot { insert_at: at, indent: format!("\n{indent}"), interface, blank_after: first.is_some(), after: class_indent })
            }
        }
    }
}

/// The Java enum named `class` (a nested one too) in a file.
fn find_enum<'t>(tree: &'t tree_sitter::Tree, text: &str, class: &str) -> Option<Node<'t>> {
    let mut stack = vec![tree.root_node()];
    while let Some(n) = stack.pop() {
        if n.kind() == "enum_declaration" && n.child_by_field_name("name").is_some_and(|name| &text[name.byte_range()] == class) {
            return Some(n);
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    None
}

/// Whether the expression's type `ty` can go to a parameter of type
/// `param`: the same, boxed, widened, or a supertype IntelliJ's
/// TypeConversionUtil.isAssignable would take.
fn assignable(param: &str, ty: &str) -> bool {
    const WIDER: &[(&str, &[&str])] = &[
        ("byte", &["short", "int", "long", "float", "double"]),
        ("short", &["int", "long", "float", "double"]),
        ("char", &["int", "long", "float", "double"]),
        ("int", &["long", "float", "double"]),
        ("long", &["float", "double"]),
        ("float", &["double"]),
    ];
    const BOXES: &[(&str, &str)] = &[("boolean", "Boolean"), ("byte", "Byte"), ("short", "Short"), ("char", "Character"), ("int", "Integer"), ("long", "Long"), ("float", "Float"), ("double", "Double")];
    let boxed = BOXES.iter().find(|(p, _)| *p == ty).map_or(ty, |(_, b)| *b);
    param == ty
        || param == boxed
        || param == "Object"
        || WIDER.iter().any(|(from, to)| *from == ty && to.contains(&param))
        || (ty == "String" && param == "CharSequence")
        || (boxed != ty && boxed != "Boolean" && boxed != "Character" && param == "Number")
}

/// IntelliJ's EnumConstantsUtil.isSuitableForEnumConstant: `class` is an
/// enum in this Java file with a one-parameter constructor taking `ty`.
pub fn enum_accepts(text: &str, class: &str, ty: &str) -> bool {
    let Some(tree) = symbols::parse(Lang::Java, text) else { return false };
    let Some(body) = find_enum(&tree, text, class).and_then(|e| e.child_by_field_name("body")) else { return false };
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        if n.kind() == "constructor_declaration" {
            let params: Vec<Node> = n.child_by_field_name("parameters").map_or(Vec::new(), |p| {
                let mut cursor = p.walk();
                let params = p.named_children(&mut cursor).filter(|c| c.kind() == "formal_parameter").collect();
                params
            });
            if let [param] = params.as_slice() {
                if param.child_by_field_name("type").is_some_and(|t| assignable(&text[t.byte_range()], ty)) {
                    return true;
                }
            }
            continue;
        }
        if matches!(n.kind(), "enum_body" | "enum_body_declarations") {
            let mut cursor = n.walk();
            stack.extend(n.named_children(&mut cursor));
        }
    }
    false
}

/// The enum constant `NAME(…)` added to the enum `class` after its last
/// constant (on its own line when they are), or before the `;` when it
/// has none.
pub fn insert_enum_constant(text: &str, class: &str, constant: &str) -> Result<String, String> {
    let tree = symbols::parse(Lang::Java, text).ok_or_else(|| format!("Class {class} not found"))?;
    let body = find_enum(&tree, text, class).and_then(|e| e.child_by_field_name("body")).ok_or_else(|| format!("Class {class} not found"))?;
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut cursor = body.walk();
    let constants: Vec<Node> = body.named_children(&mut cursor).filter(|c| c.kind() == "enum_constant").collect();
    let mut out = text.to_owned();
    if let Some(last) = constants.last() {
        let own_lines = constants.len() == 1 && text[body.start_byte()..last.start_byte()].contains('\n') || constants.windows(2).all(|w| text[w[0].end_byte()..w[1].start_byte()].contains('\n')) && constants.len() > 1;
        let insert = if own_lines {
            let indent: String = text[line_start(last.start_byte())..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            format!(",\n{indent}{constant}")
        } else {
            format!(", {constant}")
        };
        out.insert_str(last.end_byte(), &insert);
        return Ok(out);
    }
    let mut cursor = body.walk();
    let semicolon = body.named_children(&mut cursor).find(|c| c.kind() == "enum_body_declarations").map(|d| d.start_byte()).ok_or_else(|| format!("Cannot add a constant to enum {class}"))?;
    let start = line_start(semicolon);
    if text[start..semicolon].trim().is_empty() {
        let class_line = line_start(body.start_byte());
        let class_indent: String = text[class_line..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let indent = format!("{class_indent}{}", crate::domain::surround::indent_unit(text));
        out.replace_range(start..semicolon, &format!("{indent}{constant}"));
    } else {
        out.insert_str(semicolon, constant);
    }
    Ok(out)
}

/// The names an expression uses.
fn identifiers<'a>(node: Node, text: &'a str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind() == "identifier" {
            out.push(&text[n.byte_range()]);
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    out
}

/// Where a live template's abbreviation starting at `offset` is, as
/// IntelliJ's template contexts see it: a statement or expression in a
/// body, a class (or Kotlin `object`) member, the Kotlin top level, or
/// Java's place after an `if` block. None in comments and strings.
pub fn template_contexts(lang: Lang, text: &str, offset: usize) -> Vec<crate::domain::live_templates::Context> {
    use crate::domain::live_templates::Context;
    let Some(tree) = symbols::parse(lang, text) else { return Vec::new() };
    let Some(node) = tree.root_node().node_at(offset, offset) else { return Vec::new() };
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let before = text[line_start..offset].trim();
    let statement_start = before.is_empty() || before.ends_with(['{', ';', '}']);
    let mut n = Some(node);
    while let Some(x) = n {
        let kind = x.kind();
        if kind.contains("comment") {
            return vec![Context::Comment];
        }
        if kind.contains("string") {
            return Vec::new();
        }
        match (lang, kind) {
            (Lang::Kotlin, "statements" | "function_body" | "lambda_literal" | "control_structure_body") | (Lang::Java, "block" | "constructor_body" | "switch_block_statement_group") => {
                let mut out = vec![Context::Expression];
                if statement_start {
                    out.push(Context::Statement);
                }
                if lang == Lang::Java && text[..offset].trim_end().ends_with('}') {
                    out.push(Context::Else);
                }
                return out;
            }
            (_, "class_body" | "interface_body" | "enum_body" | "enum_class_body") => {
                let object = x.parent().is_some_and(|p| p.kind() == "companion_object" || symbols::is_kotlin_object(p, text));
                return if object { vec![Context::Class, Context::Object] } else { vec![Context::Class] };
            }
            _ => {}
        }
        n = x.parent();
    }
    if lang == Lang::Kotlin { vec![Context::TopLevel] } else { Vec::new() }
}

/// What a live template's computed variables see at `offset`: the
/// enclosing class and function, its parameters, the locals declared
/// before the place in the blocks around it, and the class's fields; each
/// with its type as written, or as a Kotlin initializer shows it
/// (`listOf(…)` → `List`, `Foo()` → `Foo`), or as the declaration of
/// the call or field it is initialized from says; and the type the place
/// expects.
pub fn template_scope(lang: Lang, text: &str, offset: usize, classes: super::catches::Classes) -> crate::domain::live_templates::Scope {
    let mut scope = crate::domain::live_templates::Scope::default();
    let Some(tree) = symbols::parse(lang, text) else { return scope };
    let Some(node) = tree.root_node().node_at(offset, offset) else { return scope };
    let t = |n: Node| text[n.byte_range()].to_owned();
    fn named<'t>(n: Node<'t>) -> Vec<Node<'t>> {
        let mut c = n.walk();
        n.named_children(&mut c).collect()
    }
    let mut function: Option<Node> = None;
    let mut class: Option<Node> = None;
    let mut n = Some(node);
    while let Some(x) = n {
        // What the place expects: a declaration's type, a return's.
        if scope.expected.is_empty() && function.is_none() {
            let declared = match x.kind() {
                "variable_declarator" if x.child_by_field_name("value").is_some_and(|v| v.start_byte() <= offset) => x.parent().and_then(|d| d.child_by_field_name("type")),
                "property_declaration" => {
                    let mut c = x.walk();
                    let v = x.named_children(&mut c).find(|v| v.kind() == "variable_declaration");
                    v.filter(|v| v.end_byte() < offset).and_then(|v| v.named_child(1))
                }
                _ => None,
            };
            scope.expected = declared.map(t).unwrap_or_default();
        }
        match x.kind() {
            "function_declaration" | "method_declaration" | "constructor_declaration" | "secondary_constructor" if function.is_none() && class.is_none() => function = Some(x),
            "class_declaration" | "object_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" if class.is_none() => class = Some(x),
            _ => {}
        }
        n = x.parent();
    }
    if let Some(c) = class {
        let name = c.child_by_field_name("name").or_else(|| named(c).into_iter().find(|k| k.kind() == "type_identifier"));
        scope.class_name = name.map(t).unwrap_or_default();
        let body = named(c).into_iter().find(|k| matches!(k.kind(), "class_body" | "enum_class_body" | "interface_body" | "enum_body"));
        for member in body.map(named).unwrap_or_default() {
            match (lang, member.kind()) {
                (Lang::Java, "field_declaration") => {
                    let ty = member.child_by_field_name("type").map(t).unwrap_or_default();
                    for d in named(member).into_iter().filter(|d| d.kind() == "variable_declarator") {
                        if let Some(name) = d.child_by_field_name("name") {
                            scope.fields.push((t(name), ty.clone()));
                        }
                    }
                }
                (Lang::Kotlin, "property_declaration") => scope.fields.extend(kotlin_property(member, text)),
                _ => {}
            }
        }
        // Kotlin's primary constructor `val`s are properties too.
        if lang == Lang::Kotlin {
            for p in named(c).into_iter().filter(|k| k.kind() == "primary_constructor").flat_map(named).filter(|k| k.kind() == "class_parameter") {
                if text[p.byte_range()].trim_start().starts_with(['v']) || text[p.byte_range()].contains("val ") || text[p.byte_range()].contains("var ") {
                    let parts = named(p);
                    let name = parts.iter().find(|k| k.kind() == "simple_identifier").map(|k| t(*k));
                    let ty = parts.iter().find(|k| k.kind().ends_with("type")).map(|k| t(*k)).unwrap_or_default();
                    scope.fields.extend(name.map(|n| (n, ty)));
                }
            }
        }
    }
    let Some(f) = function else { return scope };
    scope.method_name = match lang {
        Lang::Java => f.child_by_field_name("name").map(t).unwrap_or_default(),
        _ => named(f).into_iter().find(|k| k.kind() == "simple_identifier").map(t).unwrap_or_default(),
    };
    let params = match lang {
        Lang::Java => f.child_by_field_name("parameters"),
        _ => named(f).into_iter().find(|k| k.kind() == "function_value_parameters"),
    };
    // The return type: Java's `type`, Kotlin's type after the parameters.
    scope.return_type = match lang {
        Lang::Java => f.child_by_field_name("type").map(t).unwrap_or_default(),
        _ => {
            let after = params.map_or(usize::MAX, |p| p.end_byte());
            named(f).into_iter().find(|k| k.start_byte() >= after && k.kind().ends_with("type")).map(t).unwrap_or_default()
        }
    };
    for p in params.map(named).unwrap_or_default() {
        match (lang, p.kind()) {
            (Lang::Java, "formal_parameter" | "spread_parameter") => {
                let ty = p.child_by_field_name("type").map(t).unwrap_or_default();
                let name = p.child_by_field_name("name").or_else(|| named(p).into_iter().rev().find(|k| k.kind() == "variable_declarator" || k.kind() == "identifier"));
                if let Some(name) = name {
                    let name = name.child_by_field_name("name").unwrap_or(name);
                    scope.parameters.push((t(name), if p.kind() == "spread_parameter" { format!("{ty}[]") } else { ty }));
                }
            }
            (Lang::Kotlin, "parameter") => {
                let parts = named(p);
                if let (Some(name), Some(ty)) = (parts.first(), parts.get(1)) {
                    scope.parameters.push((t(*name), t(*ty)));
                }
            }
            _ => {}
        }
    }
    // A call's or field's type, from its declaration.
    let declared = |v: Node| super::types::type_of(lang, text, v.byte_range(), classes).map(|found| found.ty);
    // Locals before the place, in a block around it.
    let mut stack = vec![f];
    let mut locals: Vec<(usize, (String, String))> = Vec::new();
    while let Some(x) = stack.pop() {
        if x.start_byte() >= offset {
            continue;
        }
        let visible = x.parent().is_some_and(|b| b.start_byte() <= offset && offset <= b.end_byte()) && x.end_byte() <= offset;
        match (lang, x.kind()) {
            (Lang::Java, "local_variable_declaration") if visible => {
                let ty = x.child_by_field_name("type").map(t).unwrap_or_default();
                for d in named(x).into_iter().filter(|d| d.kind() == "variable_declarator") {
                    if let Some(name) = d.child_by_field_name("name") {
                        let value = d.child_by_field_name("value");
                        let ty = if ty == "var" { value.and_then(|v| v.child_by_field_name("type")).map(t).or_else(|| value.and_then(|v| declared(v))).unwrap_or_default() } else { ty.clone() };
                        locals.push((x.start_byte(), (t(name), ty)));
                    }
                }
            }
            (Lang::Kotlin, "property_declaration") if visible => {
                let property = kotlin_property(x, text).map(|(name, ty)| {
                    let initializer = || {
                        let mut c = x.walk();
                        let found = x.named_children(&mut c).last().filter(|v| v.kind() != "variable_declaration");
                        found
                    };
                    let ty = if ty.is_empty() { initializer().and_then(|v| declared(v)).unwrap_or_default() } else { ty };
                    (name, ty)
                });
                locals.extend(property.map(|v| (x.start_byte(), v)));
            }
            _ => {}
        }
        stack.extend(named(x));
    }
    locals.sort_by_key(|(at, _)| *at);
    scope.variables = locals.into_iter().map(|(_, v)| v).collect();
    scope
}

/// A Kotlin property's name and type: declared, or as its initializer
/// shows (`listOf(…)` → `List`, `arrayOf` → `Array`, `Foo()` → `Foo`).
fn kotlin_property(p: Node, text: &str) -> Option<(String, String)> {
    let mut c = p.walk();
    let parts: Vec<Node> = p.named_children(&mut c).collect();
    let decl = parts.iter().find(|k| k.kind() == "variable_declaration")?;
    let name = decl.named_child(0)?;
    if let Some(ty) = decl.named_child(1) {
        return Some((text[name.byte_range()].to_owned(), text[ty.byte_range()].to_owned()));
    }
    let init = parts.iter().rev().find(|k| k.start_byte() > decl.end_byte()).map(|k| text[k.byte_range()].trim().to_owned()).unwrap_or_default();
    let callee = init.split(['(', '{', '<']).next().unwrap_or("").trim();
    let ty = match callee {
        "listOf" | "mutableListOf" | "arrayListOf" | "emptyList" | "listOfNotNull" => format!("List{}", generic_part(&init)),
        "setOf" | "mutableSetOf" | "hashSetOf" | "emptySet" => format!("Set{}", generic_part(&init)),
        "mapOf" | "mutableMapOf" | "hashMapOf" | "emptyMap" => format!("Map{}", generic_part(&init)),
        "arrayOf" | "emptyArray" | "arrayOfNulls" => format!("Array{}", generic_part(&init)),
        "intArrayOf" => "IntArray".into(),
        "longArrayOf" => "LongArray".into(),
        "doubleArrayOf" => "DoubleArray".into(),
        "floatArrayOf" => "FloatArray".into(),
        "booleanArrayOf" => "BooleanArray".into(),
        "charArrayOf" => "CharArray".into(),
        c if c.starts_with(|ch: char| ch.is_uppercase()) && c.chars().all(|ch| ch.is_alphanumeric() || ch == '_') => format!("{c}{}", generic_part(&init)),
        _ => match literal(Lang::Kotlin, parts.last().copied()?, text) {
            Some(l) => l.kotlin_type().to_owned(),
            None => String::new(),
        },
    };
    Some((text[name.byte_range()].to_owned(), ty))
}

/// `listOf<String>(…)` → `<String>`; nothing without type arguments.
fn generic_part(init: &str) -> String {
    let head = init.split('(').next().unwrap_or("");
    head.find('<').map(|i| head[i..].trim().to_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, needle: &str) -> Range<usize> {
        let i = text.find(needle).unwrap();
        i..i + needle.len()
    }

    #[test]
    fn introduces_fields() {
        use crate::domain::introduce_variable::introduce_field;
        let apply = |text: &str, range: Range<usize>, all: bool, name: &str| {
            let (mut plan, _) = field(text, range).unwrap();
            if let Some(e) = &mut plan.extraction {
                e.java_type.get_or_insert_with(|| "int".into());
            }
            let done = introduce_field(text, &plan, all, name, InitializePlace::CurrentMethod).unwrap();
            let mut out = text.to_owned();
            out.replace_range(done.range.clone(), &done.text);
            assert_eq!(&out[done.name_at.clone()], name);
            assert!(done.uses.iter().all(|u| &out[u.clone()] == name));
            (out, done.uses.len())
        };
        let text = "class A {\n    private int a;\n\n    void f(int v) {\n        use(v * 2);\n        use(v * 2);\n    }\n}\n";
        let (out, uses) = apply(text, at(text, "v * 2"), true, "i");
        assert_eq!(out, "class A {\n    private int a;\n    private int i;\n\n    void f(int v) {\n        i = v * 2;\n        use(i);\n        use(i);\n    }\n}\n");
        assert_eq!(uses, 3);
        // No fields yet; a static method; the expression is the statement.
        let text = "class A {\n    static void f() {\n        next();\n    }\n}\n";
        let (out, _) = apply(text, at(text, "next()"), false, "n");
        assert_eq!(out, "class A {\n    private static int n;\n\n    static void f() {\n        n = next();\n    }\n}\n");
        // A local variable turns into the field.
        let text = "class A {\n    void f() {\n        int sum = 0;\n        sum += 1;\n        this.sum(sum);\n    }\n}\n";
        let name = local_name_at(text, at(text, "sum").start..at(text, "sum").start).unwrap();
        let (out, uses) = apply(text, name, false, "sum");
        assert_eq!(out, "class A {\n    private int sum;\n\n    void f() {\n        sum = 0;\n        sum += 1;\n        this.sum(sum);\n    }\n}\n");
        assert_eq!(uses, 3);
        let text = "class A {\n    void f() {\n        int[] a;\n        a = null;\n    }\n}\n";
        let (out, _) = apply(text, at(text, "a;").start..at(text, "a;").start, false, "a");
        assert_eq!(out, "class A {\n    private int[] a;\n\n    void f() {\n        a = null;\n    }\n}\n");
        assert!(field("interface I {\n    default void f() {\n        g(1);\n    }\n}\n", 45..46).is_err());
        // An expression in a constructor can be a variable too.
        let text = "class A {\n    A() {\n        use(1 + 2);\n    }\n}\n";
        assert!(extraction(Lang::Java, text, at(text, "1 + 2")).is_ok());
        // A parameter's name takes `this.`; the only constructor's is final.
        let text = "class A {\n    A(int arg) {\n        arg;\n    }\n}\n";
        let (out, _) = apply(text, at(text, "arg;").start..at(text, "arg;").start + 3, false, "arg");
        assert_eq!(out, "class A {\n    private final int arg;\n\n    A(int arg) {\n        this.arg = arg;\n    }\n}\n");
        let text = "class A {\n    static void f(int v) {\n        use(v + 1);\n        use(v + 1);\n    }\n}\n";
        let (out, _) = apply(text, at(text, "v + 1"), true, "v");
        assert_eq!(out, "class A {\n    private static int v;\n\n    static void f(int v) {\n        A.v = v + 1;\n        use(A.v);\n        use(A.v);\n    }\n}\n");
        let text = "class A {\n    A() {\n        int n = 1;\n    }\n}\n";
        let (out, _) = apply(text, at(text, "n =").start..at(text, "n =").start, false, "n");
        assert_eq!(out, "class A {\n    private final int n;\n\n    A() {\n        n = 1;\n    }\n}\n");
    }

    #[test]
    fn initializes_a_field_elsewhere() {
        use crate::domain::introduce_variable::introduce_field;
        use InitializePlace::{Constructor, CurrentMethod, FieldDeclaration};
        let places = |text: &str, range: Range<usize>| field(text, range).unwrap().0.places;
        let apply = |text: &str, range: Range<usize>, all: bool, name: &str, place: InitializePlace| {
            let (mut plan, _) = field(text, range).unwrap();
            assert!(plan.places.contains(&place), "{:?}", plan.places);
            if let Some(e) = &mut plan.extraction {
                e.java_type.get_or_insert_with(|| "int".into());
            }
            let done = introduce_field(text, &plan, all, name, place).unwrap();
            let mut out = text.to_owned();
            out.replace_range(done.range.clone(), &done.text);
            assert_eq!(&out[done.name_at.clone()], name);
            assert!(done.uses.iter().all(|u| &out[u.clone()] == name));
            out
        };
        let text = "class A {\n    private int a;\n\n    void f() {\n        use(1 + 2);\n        use(1 + 2);\n    }\n}\n";
        assert_eq!(places(text, at(text, "1 + 2")), [CurrentMethod, FieldDeclaration, Constructor]);
        assert_eq!(
            apply(text, at(text, "1 + 2"), true, "i", FieldDeclaration),
            "class A {\n    private int a;\n    private final int i = 1 + 2;\n\n    void f() {\n        use(i);\n        use(i);\n    }\n}\n"
        );
        // A class without a constructor gets one.
        assert_eq!(
            apply(text, at(text, "1 + 2"), true, "i", Constructor),
            "class A {\n    private int a;\n    private final int i;\n\n    public A() {\n        i = 1 + 2;\n    }\n\n    void f() {\n        use(i);\n        use(i);\n    }\n}\n"
        );
        // Every constructor assigns it, but one that calls another; a
        // statement that was only the value goes.
        let text = "class A {\n    A() {\n        this(1);\n    }\n\n    A(int i) {\n        log();\n    }\n\n    A(long b) {}\n\n    void f() {\n        next();\n    }\n}\n";
        assert_eq!(
            apply(text, at(text, "next()"), false, "i", Constructor),
            "class A {\n    private final int i;\n\n    A() {\n        this(1);\n    }\n\n    A(int i) {\n        log();\n        this.i = next();\n    }\n\n    A(long b) {\n        i = next();\n    }\n\n    void f() {\n    }\n}\n"
        );
        // A local's value moves with it; an array literal stays one.
        let text = "class A {\n    void f() {\n        int[] a = {1};\n        use(a);\n    }\n}\n";
        let name = local_name_at(text, at(text, "a =").start..at(text, "a =").start).unwrap();
        assert_eq!(apply(text, name.clone(), false, "a", FieldDeclaration), "class A {\n    private final int[] a = {1};\n\n    void f() {\n        use(a);\n    }\n}\n");
        assert_eq!(apply(text, name, false, "a", Constructor), "class A {\n    private final int[] a;\n\n    public A() {\n        a = new int[]{1};\n    }\n\n    void f() {\n        use(a);\n    }\n}\n");
        // A written local isn't final.
        let text = "class A {\n    void f() {\n        int n = 0;\n        n++;\n    }\n}\n";
        let name = local_name_at(text, at(text, "n =").start..at(text, "n =").start).unwrap();
        assert_eq!(apply(text, name, false, "n", FieldDeclaration), "class A {\n    private int n = 0;\n\n    void f() {\n        n++;\n    }\n}\n");
        // What the value uses decides what is offered.
        let text = "class A {\n    int open;\n    final int fixed;\n    int set = 1;\n    void f(int v) {\n        use(v + 1);\n        use(open + 2);\n        use(fixed + 3);\n        use(set + 4);\n        use(call(x -> x + 5));\n    }\n}\n";
        assert_eq!(places(text, at(text, "v + 1")), [CurrentMethod]);
        assert_eq!(places(text, at(text, "open + 2")), [CurrentMethod]);
        assert_eq!(places(text, at(text, "fixed + 3")), [CurrentMethod, Constructor]);
        assert_eq!(places(text, at(text, "set + 4")), [CurrentMethod, FieldDeclaration, Constructor]);
        assert_eq!(places(text, at(text, "call(x -> x + 5)")), [CurrentMethod, FieldDeclaration, Constructor]);
        // Not in the constructors for static code or the only constructor.
        let text = "class A {\n    static void f() {\n        use(1 + 2);\n    }\n}\n";
        assert_eq!(places(text, at(text, "1 + 2")), [CurrentMethod, FieldDeclaration]);
        assert!(apply(text, at(text, "1 + 2"), false, "i", FieldDeclaration).contains("private static final int i = 1 + 2;"));
        let text = "class A {\n    A() {\n        use(1 + 2);\n    }\n}\n";
        assert_eq!(places(text, at(text, "1 + 2")), [CurrentMethod, FieldDeclaration]);
        // Nothing is assigned before `super(…)`.
        let text = "class A extends B {\n    A() {\n        super(1 + 2);\n    }\n\n    A(int x) {}\n}\n";
        assert_eq!(places(text, at(text, "1 + 2")), [FieldDeclaration]);
    }

    #[test]
    fn lists_expressions_at_the_caret() {
        let kt = "fun f(p: Point) {\n    println(p.getX() + 1)\n}\n";
        let caret = kt.find("getX").unwrap() + 1;
        let found: Vec<&str> = expressions_at(Lang::Kotlin, kt, caret..caret).unwrap().into_iter().map(|r| &kt[r]).collect();
        assert_eq!(found, ["p.getX()", "p.getX() + 1", "println(p.getX() + 1)"]);
        let java = "class A { void f(Point p) { foo(new Bar(1), p.x); } }\n";
        let caret = java.find("Bar").unwrap();
        let found: Vec<&str> = expressions_at(Lang::Java, java, caret..caret).unwrap().into_iter().map(|r| &java[r]).collect();
        assert_eq!(found, ["new Bar(1)", "foo(new Bar(1), p.x)"]);
        // A selection must be an expression.
        assert_eq!(expressions_at(Lang::Kotlin, kt, at(kt, "p.getX() ")).unwrap(), vec![at(kt, "p.getX()")]);
        assert_eq!(expressions_at(Lang::Kotlin, kt, at(kt, "getX() +")), Err(NOT_AN_EXPRESSION.into()));
    }

    #[test]
    fn finds_template_contexts() {
        use crate::domain::live_templates::Context;
        let kt = "fun f() {\n    sout\n    val x = ifn\n}\nclass A {\n    fun0\n}\nobject O {\n    maino\n}\nmain\n// sout\n";
        let at = |w: &str| kt.find(w).unwrap();
        assert_eq!(template_contexts(Lang::Kotlin, kt, at("sout")), vec![Context::Expression, Context::Statement]);
        assert_eq!(template_contexts(Lang::Kotlin, kt, at("ifn")), vec![Context::Expression]);
        assert_eq!(template_contexts(Lang::Kotlin, kt, at("fun0")), vec![Context::Class]);
        assert_eq!(template_contexts(Lang::Kotlin, kt, at("maino")), vec![Context::Class, Context::Object]);
        assert_eq!(template_contexts(Lang::Kotlin, kt, kt.rfind("main").unwrap() - 0), vec![Context::TopLevel]);
        assert_eq!(template_contexts(Lang::Kotlin, kt, kt.rfind("sout").unwrap()), vec![Context::Comment]);
        let java = "class A {\n  psvm\n  void f() {\n    if (a) {\n    } else-if\n    sout\n  }\n}\n";
        assert_eq!(template_contexts(Lang::Java, java, java.find("psvm").unwrap()), vec![Context::Class]);
        assert!(template_contexts(Lang::Java, java, java.find("else-if").unwrap()).contains(&Context::Else));
        assert!(template_contexts(Lang::Java, java, java.find("sout").unwrap()).contains(&Context::Statement));
    }

    #[test]
    fn finds_template_scopes() {
        let java = "class Shop {\n  int[] prices;\n  java.util.Map<String, Integer> stock;\n  void sell(String item, int count) {\n    List<String> names = load();\n    int i = 0;\n    soutp\n  }\n}\n";
        let none = |_: &str| -> Vec<String> { Vec::new() };
        let s = template_scope(Lang::Java, java, java.find("soutp").unwrap(), &none);
        assert_eq!((s.class_name.as_str(), s.method_name.as_str()), ("Shop", "sell"));
        assert_eq!(s.parameters, [("item".to_owned(), "String".to_owned()), ("count".to_owned(), "int".to_owned())]);
        assert_eq!(s.variables, [("names".to_owned(), "List<String>".to_owned()), ("i".to_owned(), "int".to_owned())]);
        assert_eq!(s.fields.len(), 2);
        assert_eq!(s.return_type, "void");
        let kt = "class Cart(val items: List<Item>) {\n    fun total(tax: Double): Double {\n        val names = listOf(\"a\")\n        if (tax > 0) {\n            val hidden = 1\n        }\n        soutp\n    }\n}\n";
        let s = template_scope(Lang::Kotlin, kt, kt.find("soutp").unwrap(), &none);
        assert_eq!((s.class_name.as_str(), s.method_name.as_str()), ("Cart", "total"));
        assert_eq!(s.parameters, [("tax".to_owned(), "Double".to_owned())]);
        assert_eq!(s.variables, [("names".to_owned(), "List".to_owned())]);
        assert_eq!(s.fields, [("items".to_owned(), "List<Item>".to_owned())]);
        assert_eq!(s.return_type, "Double");
        // Typed from the declarations of what they're initialized from;
        // what the place expects.
        let repo = "package app;\n\npublic class Repo {\n    public java.util.List<String> names() { return null; }\n}\n";
        let classes = |name: &str| -> Vec<String> { if name == "Repo" { vec![repo.to_owned()] } else { Vec::new() } };
        let java = "package app;\n\nclass A {\n  String[] f(Repo repo) {\n    var names = repo.names();\n    String[] all = toar;\n  }\n}\n";
        let s = template_scope(Lang::Java, java, java.find("toar").unwrap(), &classes);
        assert_eq!(s.variables, [("names".to_owned(), "java.util.List<String>".to_owned())]);
        assert_eq!(s.expected, "String[]");
        let kt = "package app\n\nfun f(repo: Repo) {\n    val names = repo.names()\n    iter\n}\n";
        let s = template_scope(Lang::Kotlin, kt, kt.find("iter").unwrap(), &classes);
        assert_eq!(s.variables, [("names".to_owned(), "List<String>".to_owned())]);
    }

    #[test]
    fn finds_constant_slots() {
        use crate::domain::introduce_variable::insert_constant;
        let put = |text: &str, class: &str| constant_slot(text, class).map(|slot| insert_constant(text, &slot, "static final int A = 1;"));
        assert_eq!(put("class Calc {\n    // hi\n    int f() {}\n}\n", "Calc").unwrap(), "class Calc {\n    // hi\n    static final int A = 1;\n\n    int f() {}\n}\n");
        assert_eq!(put("class Calc {\n}\n", "Calc").unwrap(), "class Calc {\n    static final int A = 1;\n}\n");
        assert_eq!(put("class Out {\n  static class In {}\n  void g() {}\n}\n", "In").unwrap(), "class Out {\n  static class In {\n    static final int A = 1;\n  }\n  void g() {}\n}\n");
        assert_eq!(put("enum E {\n  X, Y;\n\n  int v;\n}\n", "E").unwrap(), "enum E {\n  X, Y;\n\n  static final int A = 1;\n\n  int v;\n}\n");
        assert!(put("enum E { X, Y }\n", "E").is_err());
        assert_eq!(put("class Calc {}\n", "Other"), Err("Class Other not found".into()));
        let slot = constant_slot("interface Keys {\n}\n", "Keys").unwrap();
        assert!(slot.interface);
    }

    #[test]
    fn adds_enum_constants() {
        let e = "public enum EnumConstant {\n  ;\n  EnumConstant(String s){}\n  void foo() {\n  }\n}\n";
        assert!(enum_accepts(e, "EnumConstant", "String"));
        assert!(!enum_accepts(e, "EnumConstant", "int"));
        assert!(!enum_accepts(e, "Other", "String"));
        assert!(enum_accepts("enum E {\n  A(1);\n  E(long v) {}\n}\n", "E", "int"));
        assert!(enum_accepts("enum E {\n  A(1);\n  E(Number v) {}\n}\n", "E", "double"));
        assert!(!enum_accepts("enum E {\n  A(1, 2);\n  E(int a, int b) {}\n}\n", "E", "int"));
        // As IntelliJ's introduceConstant/EnumConstant_after.java, in this file's indentation.
        assert_eq!(insert_enum_constant(e, "EnumConstant", "xxx(\"dddddd\")").unwrap(), "public enum EnumConstant {\n  xxx(\"dddddd\");\n  EnumConstant(String s){}\n  void foo() {\n  }\n}\n");
        assert_eq!(insert_enum_constant("enum E {\n    A(1),\n    B(2);\n    E(int v) {}\n}\n", "E", "C(3)").unwrap(), "enum E {\n    A(1),\n    B(2),\n    C(3);\n    E(int v) {}\n}\n");
        assert_eq!(insert_enum_constant("enum E {\n  A(1), B(2);\n  E(int v) {}\n}\n", "E", "C(3)").unwrap(), "enum E {\n  A(1), B(2), C(3);\n  E(int v) {}\n}\n");
        assert_eq!(insert_enum_constant("enum E {\n  A(1);\n  E(int v) {}\n}\n", "E", "C(3)").unwrap(), "enum E {\n  A(1),\n  C(3);\n  E(int v) {}\n}\n");
    }

    #[test]
    fn plans_constants() {
        let kt = "val a = 1\n\n/** Doc. */\nfun foo(): Int {\n    val x = 2 + 3\n    println(\"Hi $a\")\n    return 2\n}\n\nconst val K = 4\nfun bar() = K * 2 + a\n";
        let (plan, _) = constant(Lang::Kotlin, kt, at(kt, "2 + 3")).unwrap();
        assert_eq!(plan.insert_at, kt.find("/** Doc.").unwrap());
        let two = kt.find("return 2").unwrap() + 7;
        let (plan, _) = constant(Lang::Kotlin, kt, two..two + 1).unwrap();
        // Every `2` in the file: in `2 + 3`, `return 2` and `K * 2`.
        assert_eq!(plan.occurrences.len(), 3);
        assert_eq!(plan.selected, 1);
        assert!(constant(Lang::Kotlin, kt, at(kt, "K * 2")).is_ok());
        assert_eq!(constant(Lang::Kotlin, kt, at(kt, "K * 2 + a")).unwrap_err(), NON_CONSTANT_KOTLIN);
        assert_eq!(constant(Lang::Kotlin, kt, at(kt, "\"Hi $a\"")).unwrap_err(), NON_CONSTANT_KOTLIN);
        let templated = "const val K = 1\nfun f() = g(\"v$K ${K + 1}\")\n";
        let (plan, _) = constant(Lang::Kotlin, templated, at(templated, "\"v$K ${K + 1}\"")).unwrap();
        assert_eq!((plan.occurrences.len(), plan.string_content), (1, None));
        let java = "class Test {\n\n  int count;\n  static final int MAX = 3;\n\n  int get(int n) {\n    return Math.max(MAX, 4) + n + count;\n  }\n}\n";
        let (plan, _) = constant(Lang::Java, java, at(java, "Math.max(MAX, 4)")).unwrap();
        // After `MAX`, the field it uses.
        assert_eq!(plan.insert_at, java.find("\n\n  int get").unwrap() + 1);
        assert_eq!(plan.indent, "  ");
        assert_eq!(constant(Lang::Java, java, at(java, "Math.max(MAX, 4) + n")).unwrap_err(), NON_CONSTANT_JAVA);
        assert_eq!(constant(Lang::Java, java, at(java, "Math.max(MAX, 4) + n + count")).unwrap_err(), NON_CONSTANT_JAVA);
        let (plan, _) = constant(Lang::Java, java, at(java, "4")).unwrap();
        assert_eq!((plan.insert_at, plan.interface), (java.find("  int count").unwrap(), false));
        // An interface's.
        let java = "interface I {\n  int A = 1;\n  int B = 2;\n  default int f() { return A + 1; }\n}\n";
        let (plan, _) = constant(Lang::Java, java, at(java, "A + 1")).unwrap();
        assert_eq!((plan.insert_at, plan.interface), (java.find("  int B").unwrap(), true));
    }

    #[test]
    fn finds_occurrences_and_names() {
        let kt = "fun f(p: Point, x: Int) {\n    println(p.x + 1)\n    if (ok) show(p.x)\n    val q = 2\n}\n";
        let first = at(kt, "p.x");
        let (ex, taken) = extraction(Lang::Kotlin, kt, first.clone()).unwrap();
        assert_eq!(ex.occurrences.len(), 2);
        assert_eq!(&kt[ex.occurrences[1].statement.clone()], "if (ok) show(p.x)");
        assert_eq!(ex.source, NameSource::Name("x".into()));
        assert!(taken.contains(&"x".to_owned()) && taken.contains(&"q".to_owned()) && taken.contains(&"p".to_owned()));
        // A call on its own line is its whole statement.
        let (ex, _) = extraction(Lang::Kotlin, kt, at(kt, "println(p.x + 1)")).unwrap();
        assert!(ex.occurrences[0].whole);
        // Java types from what the expression shows.
        let java = "class A { void f() { foo(\"a\" + b, new Bar<String>(1), c > 2, d.get()); } }\n";
        let ty = |e: &str| extraction(Lang::Java, java, at(java, e)).unwrap().0.java_type;
        assert_eq!(ty("\"a\" + b").as_deref(), Some("String"));
        assert_eq!(ty("new Bar<String>(1)").as_deref(), Some("Bar<String>"));
        assert_eq!(ty("c > 2").as_deref(), Some("boolean"));
        assert_eq!(ty("d.get()"), None);
        assert_eq!(extraction(Lang::Java, java, at(java, "new Bar<String>(1)")).unwrap().0.source, NameSource::Name("Bar".into()));
        // Outside a block: nowhere to declare it.
        let field = "class A { val x = 1 + 2 }\n";
        assert_eq!(extraction(Lang::Kotlin, field, at(field, "1 + 2")).unwrap_err(), NO_CONTAINER);
        // Kotlin types for "Specify type explicitly".
        let kt = "fun f() {\n    g(\"a\" + b, Box<Int>(1), c > 2, d as? Foo, 1L, h(), 2u)\n}\n";
        let ty = |e: &str| extraction(Lang::Kotlin, kt, at(kt, e)).unwrap().0.kotlin_type;
        assert_eq!(ty("\"a\" + b").as_deref(), Some("String"));
        assert_eq!(ty("Box<Int>(1)").as_deref(), Some("Box<Int>"));
        assert_eq!(ty("c > 2").as_deref(), Some("Boolean"));
        assert_eq!(ty("d as? Foo").as_deref(), Some("Foo?"));
        assert_eq!(ty("1L").as_deref(), Some("Long"));
        assert_eq!(ty("h()"), None);
        assert_eq!(ty("2u"), None);
        let kt = "fun f(a: Int, d: Double) = a * 2 + a * d\n";
        let ty = |e: &str| extraction(Lang::Kotlin, kt, at(kt, e)).unwrap().0.kotlin_type;
        assert_eq!(ty("a * 2").as_deref(), Some("Int"));
        assert_eq!(ty("a * 2 + a * d").as_deref(), Some("Double"));
    }

    #[test]
    fn plans_expression_bodies() {
        let kt = "class A {\n    fun f(a: Int): Int = a * 2 + a * 2\n    fun g(s: String) = \"<\" + s\n    fun h() = run { 1 + 2 }\n    fun k(x: X) = x.y + 1\n}\n";
        let (ex, _) = extraction(Lang::Kotlin, kt, at(kt, "a * 2")).unwrap();
        assert_eq!(ex.occurrences.len(), 2);
        let body = ex.body.unwrap();
        assert_eq!(&kt[body.range.clone()], "= a * 2 + a * 2");
        assert_eq!(&kt[body.expression.clone()], "a * 2 + a * 2");
        assert_eq!((body.indent.as_str(), body.return_type), ("    ", None));
        let (ex, _) = extraction(Lang::Kotlin, kt, at(kt, "\"<\"")).unwrap();
        let (at_, ty) = ex.body.unwrap().return_type.unwrap();
        assert_eq!((&kt[..at_].rsplit('\n').next().unwrap()[4..], ty.as_str()), ("fun g(s: String)", "String"));
        // In a lambda: its block, not the body.
        assert!(extraction(Lang::Kotlin, kt, at(kt, "1 + 2")).unwrap().0.body.is_none());
        // The return type isn't known.
        assert_eq!(extraction(Lang::Kotlin, kt, at(kt, "x.y")).unwrap_err(), NO_RETURN_TYPE);
    }

    #[test]
    fn a_kotlin_branch_expression_is_one_where_its_value_is_used() {
        let at_name = |text: &str| -> Vec<String> {
            let at = text.find("name").unwrap();
            expressions_at(Lang::Kotlin, text, at..at).unwrap().into_iter().map(|r| text[r].to_owned()).collect()
        };
        assert_eq!(at_name("fun f() {\n    val a = if (x) name else b\n}\n"), ["name", "if (x) name else b"]);
        assert_eq!(at_name("fun f() {\n    use(if (x) a else if (y) name else c)\n}\n"), ["name", "if (y) name else c", "if (x) a else if (y) name else c", "use(if (x) a else if (y) name else c)"]);
        assert_eq!(at_name("fun f() {\n    if (x) name else b\n    done()\n}\n"), ["name"], "a statement");
        assert_eq!(at_name("fun f() {\n    return when (x) {\n        1 -> name\n        else -> b\n    }\n}\n").len(), 2);
    }
}
