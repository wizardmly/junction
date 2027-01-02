//! Surround With's declarations moved out (IntelliJ's Kotlin
//! MoveDeclarationsOutHelper and Java SurroundWithUtil.moveDeclarationsOut):
//! a declaration among the wrapped lines that the code after them uses
//! goes in front of the new construct, its initializer left inside as an
//! assignment (Kotlin's last line as the construct's value, `val b = if
//! (…) { … }`); and what the expression surrounders need of a selected
//! expression.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::introduce::{expression_node, java_type, kotlin_type};
use super::lang::Lang;
use super::symbols;
use crate::domain::surround::{DeclarationsOut, ExpressionContext};

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The whole lines of a node, through its line break.
fn lines(text: &str, node: Node) -> Range<usize> {
    let end = text[node.end_byte()..].find('\n').map_or(text.len(), |i| node.end_byte() + i + 1);
    line_start(text, node.start_byte())..end
}

fn indent_at(text: &str, at: usize) -> String {
    text[line_start(text, at)..].chars().take_while(|c| *c == ' ' || *c == '\t').collect()
}

/// Whether `name` is used in `range` of the text, as a name of its own
/// (not a member, `x.name`).
fn used(lang: Lang, root: Node, text: &str, name: &str, range: Range<usize>) -> bool {
    let kind = if lang == Lang::Kotlin { "simple_identifier" } else { "identifier" };
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.end_byte() <= range.start || n.start_byte() >= range.end {
            continue;
        }
        if n.kind() == kind && n.start_byte() >= range.start && &text[n.byte_range()] == name && !text[..n.start_byte()].trim_end().ends_with('.') {
            return true;
        }
        let mut cursor = n.walk();
        stack.extend(n.named_children(&mut cursor));
    }
    false
}

/// A Kotlin `var`'s default value by its type, as the Analysis API's
/// `defaultInitializer`; none for other types.
fn kotlin_default(ty: &str) -> Option<&'static str> {
    if ty.ends_with('?') {
        return Some("null");
    }
    Some(match ty {
        "Int" | "Long" | "Short" | "Byte" => "0",
        "Double" => "0.0",
        "Float" => "0.0f",
        "Char" => "'\\u0000'",
        "Boolean" => "false",
        _ => return None,
    })
}

/// PsiTypesUtil.getDefaultValueOfType.
fn java_default(ty: &str) -> &'static str {
    match ty {
        "boolean" => "false",
        "int" | "long" | "short" | "byte" | "char" | "float" | "double" => "0",
        _ => "null",
    }
}

/// The declarations to move out of the whole lines `range` for a
/// surrounder (`defaults`: a `var` keeps a default value); None when
/// none is used after them, or nothing would be left to wrap.
pub fn declarations_out(lang: Lang, text: &str, range: Range<usize>, defaults: bool) -> Option<DeclarationsOut> {
    let tree = symbols::parse(lang, text)?;
    let root = tree.root_node();
    let first = range.start + text[range.clone()].len() - text[range.clone()].trim_start().len();
    let mut node = root.node_at(first, first)?;
    let container = loop {
        let parent = node.parent()?;
        if matches!((lang, parent.kind()), (Lang::Kotlin, "statements") | (Lang::Java, "block" | "constructor_body")) {
            break parent;
        }
        node = parent;
    };
    // What the code after the lines can see: to the end of the block.
    let scope_end = if lang == Lang::Kotlin { container.parent().map_or(container.end_byte(), |p| p.end_byte()) } else { container.end_byte() };
    let after = range.end..scope_end;
    let mut cursor = container.walk();
    let statements: Vec<Node> = container
        .named_children(&mut cursor)
        .filter(|s| s.start_byte() >= range.start && s.end_byte() <= range.end && !s.kind().contains("comment"))
        .collect();
    let last = statements.last()?.id();
    let mut out = DeclarationsOut::default();
    // (lines replaced, their new text), in order.
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for statement in &statements {
        let indent = indent_at(text, statement.start_byte());
        match (lang, statement.kind()) {
            (Lang::Kotlin, "property_declaration") => {
                let Some(variable) = statement.named_children(&mut statement.walk()).find(|c| c.kind() == "variable_declaration") else { continue };
                let Some(name) = variable.named_child(0).filter(|n| n.kind() == "simple_identifier").map(|n| &text[n.byte_range()]) else { continue };
                if !used(lang, root, text, name, after.clone()) {
                    continue;
                }
                let keyword = if text[statement.byte_range()].trim_start().split_whitespace().any(|w| w == "var") { "var" } else { "val" };
                let declared = text[variable.byte_range()].split_once(':').map(|(_, t)| t.trim().to_owned());
                let mut c = statement.walk();
                let children: Vec<Node> = statement.children(&mut c).collect();
                let eq = children.iter().position(|c| c.kind() == "=");
                let Some(initializer) = eq.and_then(|i| children[i + 1..].iter().find(|c| c.is_named())) else {
                    // No initializer: the declaration itself goes out.
                    if text[statement.byte_range()].contains(" by ") {
                        continue;
                    }
                    out.declarations.push(text[statement.byte_range()].to_owned());
                    edits.push((lines(text, *statement), String::new()));
                    continue;
                };
                let value = &text[initializer.byte_range()];
                let typed = declared.as_ref().map(|t| format!(": {t}")).unwrap_or_default();
                if statement.id() == last {
                    out.prefix = format!("{keyword} {name}{typed} = ");
                    edits.push((lines(text, *statement), format!("{indent}{value}\n")));
                    continue;
                }
                let Some(ty) = declared.clone().or_else(|| kotlin_type(*initializer, text)) else { continue };
                let default = if defaults && keyword == "var" { kotlin_default(&ty).map(|d| format!(" = {d}")) } else { None };
                out.declarations.push(format!("{keyword} {name}: {ty}{}", default.unwrap_or_default()));
                edits.push((lines(text, *statement), format!("{indent}{name} = {value}\n")));
            }
            (Lang::Kotlin, "function_declaration" | "class_declaration" | "object_declaration") => {
                let name = statement.named_children(&mut statement.walk()).find(|c| matches!(c.kind(), "simple_identifier" | "type_identifier")).map(|n| text[n.byte_range()].to_owned());
                if name.is_some_and(|n| used(lang, root, text, &n, after.clone())) {
                    out.declarations.push(text[statement.byte_range()].to_owned());
                    edits.push((lines(text, *statement), String::new()));
                }
            }
            (Lang::Java, "local_variable_declaration") => {
                let mut c = statement.walk();
                let declarators: Vec<Node> = statement.children_by_field_name("declarator", &mut c).collect();
                let names: Vec<&str> = declarators.iter().filter_map(|d| d.child_by_field_name("name")).map(|n| &text[n.byte_range()]).collect();
                if !names.iter().any(|n| used(lang, root, text, n, after.clone())) {
                    continue;
                }
                let Some(type_node) = statement.child_by_field_name("type") else { continue };
                let mut ty = text[type_node.byte_range()].to_owned();
                if ty == "var" {
                    // The type written out, when the initializer shows it.
                    match declarators.first().and_then(|d| d.child_by_field_name("value")).and_then(|v| java_type(v, text)) {
                        Some(t) if declarators.len() == 1 => ty = t,
                        _ => continue,
                    }
                }
                let modifiers = statement.named_child(0).filter(|m| m.kind() == "modifiers").map(|m| format!("{} ", &text[m.byte_range()])).unwrap_or_default();
                let is_final = modifiers.split_whitespace().any(|w| w == "final");
                let mut assignments = String::new();
                let mut parts = Vec::new();
                for d in &declarators {
                    let Some(name) = d.child_by_field_name("name").map(|n| &text[n.byte_range()]) else { continue };
                    match d.child_by_field_name("value") {
                        Some(value) => {
                            let value_text = &text[value.byte_range()];
                            // An array initializer needs its type in an assignment.
                            let value_text = if value.kind() == "array_initializer" { format!("new {ty}{value_text}") } else { value_text.to_owned() };
                            assignments.push_str(&format!("{indent}{name} = {value_text};\n"));
                            parts.push(if defaults && !is_final { format!("{name} = {}", java_default(&ty)) } else { name.to_owned() });
                        }
                        None => parts.push(name.to_owned()),
                    }
                }
                out.declarations.push(format!("{modifiers}{ty} {};", parts.join(", ")));
                edits.push((lines(text, *statement), assignments));
            }
            _ => {}
        }
    }
    if edits.is_empty() {
        return None;
    }
    let mut block = String::new();
    let mut at = range.start;
    for (lines, with) in &edits {
        block.push_str(&text[at..lines.start]);
        block.push_str(with);
        at = lines.end;
    }
    block.push_str(&text[at..range.end]);
    if block.trim().is_empty() {
        return None;
    }
    // The block's last line keeps its break as the lines had one.
    if !range.end.eq(&text.len()) && !block.ends_with('\n') && text[..range.end].ends_with('\n') {
        block.push('\n');
    }
    Some(out_with(out, block))
}

fn out_with(mut out: DeclarationsOut, block: String) -> DeclarationsOut {
    out.block = block;
    out
}

/// Whether the whole lines `lines` are statements of a code block, where
/// the statement surrounders apply (Kotlin's `findStatements` wants a
/// block's statements, Java's `findStatementsInRange` a code block's): a
/// class body's members or a file's declarations are not (a Kotlin
/// script's top level is).
pub fn surrounds_statements(lang: Lang, text: &str, lines: Range<usize>, script: bool) -> bool {
    let Some(offset) = text[lines.clone()].find(|c: char| !c.is_whitespace()) else { return false };
    let at = lines.start + offset;
    let Some(tree) = symbols::parse(lang, text) else { return true };
    // Lines that cut a block or an argument list in two can't be wrapped.
    if !balanced(tree.root_node(), &lines) {
        return false;
    }
    let Some(node) = tree.root_node().node_at(at, at + 1) else { return true };
    let mut current = Some(node);
    while let Some(n) = current {
        match (lang, n.kind()) {
            (Lang::Kotlin, "statements") => return true,
            (Lang::Kotlin, "class_body" | "enum_class_body") => return false,
            (Lang::Kotlin, "source_file") => return script,
            (Lang::Java, "block" | "switch_block_statement_group" | "constructor_body" | "switch_rule") => return true,
            (Lang::Java, "class_body" | "interface_body" | "enum_body" | "enum_body_declarations" | "annotation_type_body" | "record_body" | "program") => return false,
            _ => {}
        }
        current = n.parent();
    }
    true
}

/// Whether every bracket in `range` has its partner there.
fn balanced(root: Node, range: &Range<usize>) -> bool {
    let mut open = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let kind = n.kind();
        if n.end_byte() <= range.start || n.start_byte() >= range.end || kind.contains("string") || kind.contains("comment") {
            continue;
        }
        match kind {
            "{" | "(" | "[" => open.push(kind),
            "}" | ")" | "]" => {
                let pair = match kind {
                    "}" => "{",
                    ")" => "(",
                    _ => "[",
                };
                if open.pop() != Some(pair) {
                    return false;
                }
            }
            _ => {
                let mut cursor = n.walk();
                let children: Vec<Node> = n.children(&mut cursor).collect();
                // Reversed, so that they come off the stack in order.
                stack.extend(children.into_iter().rev());
            }
        }
    }
    open.is_empty()
}

/// The context of the expression at exactly `range`, or None when it
/// isn't one.
pub fn expression_context(lang: Lang, text: &str, range: Range<usize>) -> Option<ExpressionContext> {
    let tree = symbols::parse(lang, text)?;
    let node = expression_node(lang, tree.root_node(), text, range)?;
    let parent = node.parent()?;
    let mut context = ExpressionContext { ty: expression_type(lang, node, text), ..Default::default() };
    match lang {
        Lang::Kotlin => {
            if matches!(parent.kind(), "statements" | "control_structure_body") {
                context.statement = Some(node.byte_range());
            }
            // Where an `if` / `when` / `try` can stand as it is.
            context.parenthesize = !matches!(
                parent.kind(),
                "statements" | "control_structure_body" | "property_declaration" | "function_body" | "value_argument" | "jump_expression" | "parenthesized_expression"
                    | "assignment" | "when_subject" | "if_expression" | "when_entry" | "interpolated_expression" | "source_file"
            );
        }
        _ => {
            if parent.kind() == "expression_statement" && parent.parent().is_some_and(|b| matches!(b.kind(), "block" | "constructor_body")) {
                context.statement = Some(parent.byte_range());
            }
            let mut up = Some(parent);
            while let Some(n) = up {
                if n.kind() == "expression_statement" {
                    context.enclosing = n.parent().filter(|b| matches!(b.kind(), "block" | "constructor_body")).map(|_| n.byte_range());
                    break;
                }
                if matches!(n.kind(), "block" | "constructor_body" | "lambda_expression" | "class_body") {
                    break;
                }
                up = n.parent();
            }
            context.parenthesize = matches!(node.kind(), "binary_expression" | "ternary_expression" | "assignment_expression" | "lambda_expression" | "instanceof_expression");
            context.cast_types = cast_types(node, text);
        }
    }
    Some(context)
}

/// The types an `instanceof` shows the Java expression `node` to have
/// where it is, nearest first: an `if` / `while` / `?:` / `&&` it is
/// guarded by, or an earlier `if (!(x instanceof T)) return;` in its
/// blocks (GuessManager's control flow conjuncts).
fn cast_types(node: Node, text: &str) -> Vec<String> {
    let squeeze = |s: &str| s.split_whitespace().collect::<String>();
    let wanted = squeeze(&text[node.byte_range()]);
    let mut out: Vec<String> = Vec::new();
    // The `instanceof` checks a condition's truth (or falsehood) implies.
    fn checks(cond: Node, text: &str, wanted: &str, truth: bool, out: &mut Vec<String>) {
        let squeeze = |s: &str| s.split_whitespace().collect::<String>();
        match cond.kind() {
            "parenthesized_expression" => {
                if let Some(inner) = cond.named_child(0) {
                    checks(inner, text, wanted, truth, out);
                }
            }
            "unary_expression" if text[cond.byte_range()].starts_with('!') => {
                if let Some(inner) = cond.child_by_field_name("operand") {
                    checks(inner, text, wanted, !truth, out);
                }
            }
            "binary_expression" => {
                let op = cond.child_by_field_name("operator").map(|o| &text[o.byte_range()]);
                // a && b true: both; a || b false: neither.
                if (op == Some("&&") && truth) || (op == Some("||") && !truth) {
                    for side in ["left", "right"] {
                        if let Some(s) = cond.child_by_field_name(side) {
                            checks(s, text, wanted, truth, out);
                        }
                    }
                }
            }
            "instanceof_expression" if truth => {
                let left = cond.child_by_field_name("left").map(|l| squeeze(&text[l.byte_range()]));
                let ty = cond.child_by_field_name("right").or_else(|| cond.named_child(1));
                if left.as_deref() == Some(wanted) {
                    if let Some(ty) = ty {
                        let ty = text[ty.byte_range()].to_owned();
                        if !out.contains(&ty) {
                            out.push(ty);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let jumps = |s: Node| {
        let body = s.child_by_field_name("consequence").map_or("", |b| &text[b.byte_range()]);
        let body = body.trim().trim_start_matches('{').trim_start();
        ["return", "throw", "continue", "break"].iter().any(|k| body.starts_with(k))
    };
    let mut child = node;
    while let Some(parent) = child.parent() {
        match parent.kind() {
            "if_statement" | "while_statement" if parent.child_by_field_name("consequence").or_else(|| parent.child_by_field_name("body")).is_some_and(|b| b.id() == child.id()) => {
                if let Some(c) = parent.child_by_field_name("condition") {
                    checks(c, text, &wanted, true, &mut out);
                }
            }
            "if_statement" if parent.child_by_field_name("alternative").is_some_and(|b| b.id() == child.id()) => {
                if let Some(c) = parent.child_by_field_name("condition") {
                    checks(c, text, &wanted, false, &mut out);
                }
            }
            "ternary_expression" if parent.child_by_field_name("consequence").is_some_and(|b| b.id() == child.id()) => {
                if let Some(c) = parent.child_by_field_name("condition") {
                    checks(c, text, &wanted, true, &mut out);
                }
            }
            "binary_expression" if parent.child_by_field_name("right").is_some_and(|r| r.id() == child.id()) => {
                let op = parent.child_by_field_name("operator").map(|o| &text[o.byte_range()]);
                if let Some(left) = parent.child_by_field_name("left") {
                    checks(left, text, &wanted, op == Some("&&"), &mut out);
                }
            }
            "block" | "constructor_body" => {
                // An earlier guard leaving when the check fails.
                let mut c = parent.walk();
                let earlier: Vec<Node> = parent.named_children(&mut c).take_while(|s| s.id() != child.id()).collect();
                for s in earlier.into_iter().rev() {
                    if s.kind() == "if_statement" && s.child_by_field_name("alternative").is_none() && jumps(s) {
                        if let Some(c) = s.child_by_field_name("condition") {
                            checks(c, text, &wanted, false, &mut out);
                        }
                    }
                }
            }
            "method_declaration" | "class_body" | "lambda_expression" => break,
            _ => {}
        }
        child = parent;
    }
    out
}

/// The element types of the container a Java `list.get(i)` (or
/// `elementAt`, `firstElement`, `lastElement`) reads (GuessManager's
/// guessContainerElementType): its declared type's single type argument
/// (`List<Dog>`), else the types of what the file puts into a variable of
/// that name (`list.add(new Dog())`, `set(i, x)`, `contains(x)`…).
pub fn container_types(text: &str, range: Range<usize>, classes: super::catches::Classes) -> Vec<String> {
    let Some(tree) = symbols::parse(Lang::Java, text) else { return Vec::new() };
    let Some(node) = expression_node(Lang::Java, tree.root_node(), text, range) else { return Vec::new() };
    if node.kind() != "method_invocation" {
        return Vec::new();
    }
    let name = node.child_by_field_name("name").map_or("", |n| &text[n.byte_range()]);
    let count = node.child_by_field_name("arguments").map_or(0, |a| a.named_child_count());
    let reads = matches!((name, count), ("get" | "elementAt", 1) | ("firstElement" | "lastElement", 0));
    let Some(container) = node.child_by_field_name("object").filter(|_| reads) else { return Vec::new() };
    if let Some(declared) = expression_type(Lang::Java, container, text) {
        // `List<Dog>`: one type argument.
        if let Some((_, args)) = declared.split_once('<') {
            let args = args.trim_end().trim_end_matches('>');
            if !args.contains(',') && !args.trim().is_empty() && !args.contains('?') {
                return vec![args.trim().to_owned()];
            }
        }
    }
    if container.kind() != "identifier" {
        return Vec::new();
    }
    let var = &text[container.byte_range()];
    // A call on the variable and which argument is the element.
    let element = |name: &str, count: usize| match (name, count) {
        ("add" | "contains" | "remove" | "addElement" | "indexOf" | "lastIndexOf" | "removeElement", 1) => Some(0),
        ("add" | "set", 2) => Some(1),
        ("indexOf" | "lastIndexOf" | "insertElementAt" | "setElementAt", 2) => Some(0),
        _ => None,
    };
    let mut root = node;
    while let Some(p) = root.parent() {
        root = p;
    }
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.kind() == "method_invocation"
            && n.child_by_field_name("object").is_some_and(|o| o.kind() == "identifier" && &text[o.byte_range()] == var)
            && let Some(args) = n.child_by_field_name("arguments")
            && let Some(at) = element(n.child_by_field_name("name").map_or("", |m| &text[m.byte_range()]), args.named_child_count())
            && let Some(arg) = args.named_child(at)
            && let Some(ty) = expression_type(Lang::Java, arg, text).or_else(|| super::types::type_of(Lang::Java, text, arg.byte_range(), classes).map(|t| t.ty))
            && !matches!(ty.as_str(), "boolean" | "int" | "long" | "short" | "byte" | "char" | "float" | "double" | "null")
            && !out.contains(&ty)
        {
            out.push(ty);
        }
        let mut c = n.walk();
        let children: Vec<Node> = n.named_children(&mut c).collect();
        stack.extend(children.into_iter().rev());
    }
    out
}

/// What the type of an expression is known to be: a literal's, a
/// comparison's, a constructor call's or a cast's, or a local variable's
/// or parameter's as declared.
pub(crate) fn expression_type(lang: Lang, node: Node, text: &str) -> Option<String> {
    let kotlin = lang == Lang::Kotlin;
    if matches!(node.kind(), "prefix_expression" | "unary_expression") && text[node.byte_range()].starts_with('!') {
        return Some(if kotlin { "Boolean" } else { "boolean" }.into());
    }
    if matches!(node.kind(), "simple_identifier" | "identifier") {
        let local = super::locals::resolve(lang, text, node.start_byte())?;
        let tree = symbols::parse(lang, text)?;
        let mut decl = tree.root_node().node_at(local.decl, local.decl)?;
        while let Some(parent) = decl.parent() {
            match (lang, parent.kind()) {
                (Lang::Kotlin, "variable_declaration" | "parameter" | "class_parameter") => {
                    if let Some((_, ty)) = text[parent.byte_range()].split_once(':') {
                        return Some(ty.trim().to_owned());
                    }
                    let property = parent.parent().filter(|p| p.kind() == "property_declaration")?;
                    let mut c = property.walk();
                    let children: Vec<Node> = property.children(&mut c).collect();
                    let eq = children.iter().position(|c| c.kind() == "=")?;
                    let value = children[eq + 1..].iter().find(|c| c.is_named())?;
                    return kotlin_type(*value, text).or_else(|| enum_entry_type(*value, text));
                }
                (Lang::Java, "formal_parameter" | "catch_formal_parameter") => {
                    return parent.child_by_field_name("type").map(|t| text[t.byte_range()].to_owned());
                }
                (Lang::Java, "variable_declarator") => {
                    let declaration = parent.parent()?;
                    let ty = declaration.child_by_field_name("type").map(|t| text[t.byte_range()].to_owned())?;
                    return if ty == "var" { parent.child_by_field_name("value").and_then(|v| java_type(v, text)) } else { Some(ty) };
                }
                _ => decl = parent,
            }
            if decl.kind().ends_with("_declaration") || matches!(decl.kind(), "block" | "constructor_body") {
                break;
            }
        }
        return None;
    }
    if kotlin { kotlin_type(node, text).or_else(|| enum_entry_type(node, text)) } else { java_type(node, text) }
}

/// `Color.RED`'s type by the naming convention: `Color`.
fn enum_entry_type(node: Node, text: &str) -> Option<String> {
    let (class, entry) = text[node.byte_range()].split_once('.')?;
    let upper = |s: &str| s.starts_with(|c: char| c.is_uppercase()) && s.chars().all(|c| c.is_alphanumeric() || c == '_');
    (node.kind() == "navigation_expression" && upper(class) && upper(entry) && entry.chars().all(|c| !c.is_lowercase())).then(|| class.to_owned())
}

/// The branches a Kotlin `when` on the expression at `range` needs
/// (computeMissingCases): its enum's entries, its sealed class's
/// subclasses (`is A` for a class, `B` for an object, `Outer.C` nested),
/// and `null` when it is nullable; empty otherwise. `classes` gives the
/// texts of files declaring a class of a name, `subtypes` those of
/// classes naming it as a supertype.
pub fn when_branches(text: &str, range: Range<usize>, classes: super::catches::Classes, subtypes: super::catches::Classes) -> Vec<String> {
    let Some(tree) = symbols::parse(Lang::Kotlin, text) else { return Vec::new() };
    let Some(node) = expression_node(Lang::Kotlin, tree.root_node(), text, range) else { return Vec::new() };
    let finder = super::catches::Finder { classes, own: text };
    let Some(ty) = super::types::declared(&finder, Lang::Kotlin, node, text) else { return Vec::new() };
    let nullable = ty.ends_with('?');
    let name = ty.trim_end_matches('?').split('<').next().unwrap_or_default().rsplit('.').next().unwrap_or_default().to_owned();
    let mut files = vec![text.to_owned()];
    files.extend(classes(&name));
    let mut out = Vec::new();
    for file in &files {
        let lang = super::catches::lang_of(file);
        let Some(tree) = symbols::parse(lang, file) else { continue };
        let Some(class) = declared_class(tree.root_node(), file, &name) else { continue };
        let head = &file[class.start_byte()..class.child_by_field_name("body").or_else(|| class_body(class)).map_or(class.end_byte(), |b| b.start_byte())];
        if class.kind() == "enum_declaration" || head.split_whitespace().any(|w| w == "enum") {
            let mut stack = vec![class];
            while let Some(n) = stack.pop() {
                if matches!(n.kind(), "enum_entry" | "enum_constant") {
                    let entry = n.child_by_field_name("name").or_else(|| n.named_child(0)).filter(|e| matches!(e.kind(), "simple_identifier" | "identifier"));
                    if let Some(e) = entry {
                        out.push(format!("{name}.{}", &file[e.byte_range()]));
                    }
                    continue;
                }
                let mut c = n.walk();
                let children: Vec<Node> = n.named_children(&mut c).collect();
                stack.extend(children.into_iter().rev());
            }
        } else if head.split_whitespace().any(|w| w == "sealed") {
            let mut seen = Vec::new();
            for sub_file in std::iter::once(text.to_owned()).chain(files.iter().skip(1).cloned()).chain(subtypes(&name)) {
                let Some(tree) = symbols::parse(Lang::Kotlin, &sub_file) else { continue };
                let mut stack = vec![tree.root_node()];
                while let Some(n) = stack.pop() {
                    let mut c = n.walk();
                    let children: Vec<Node> = n.named_children(&mut c).collect();
                    if matches!(n.kind(), "class_declaration" | "object_declaration") && extends(n, &sub_file, &name) {
                        if let Some(sub) = class_name(n, &sub_file) {
                            // Nested in the sealed class: `Outer.Sub`.
                            let outer = enclosing_names(n, &sub_file);
                            let shown = if outer.is_empty() { sub.to_owned() } else { format!("{}.{sub}", outer.join(".")) };
                            if !seen.contains(&shown) {
                                seen.push(shown.clone());
                                out.push(if symbols::is_kotlin_object(n, &sub_file) { shown } else { format!("is {shown}") });
                            }
                        }
                    }
                    stack.extend(children.into_iter().rev());
                }
            }
        }
        break;
    }
    if !out.is_empty() && nullable {
        out.push("null".into());
    }
    out
}

fn class_body(class: Node) -> Option<Node> {
    let mut c = class.walk();
    class.named_children(&mut c).find(|b| matches!(b.kind(), "class_body" | "enum_class_body"))
}

fn class_name<'t>(node: Node, text: &'t str) -> Option<&'t str> {
    let name = node.child_by_field_name("name").or_else(|| {
        let mut c = node.walk();
        node.named_children(&mut c).find(|n| matches!(n.kind(), "type_identifier" | "simple_identifier"))
    })?;
    Some(&text[name.byte_range()])
}

fn declared_class<'t>(root: Node<'t>, text: &str, name: &str) -> Option<Node<'t>> {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if matches!(n.kind(), "class_declaration" | "enum_declaration" | "interface_declaration") && class_name(n, text) == Some(name) {
            return Some(n);
        }
        let mut c = n.walk();
        stack.extend(n.named_children(&mut c));
    }
    None
}

/// Whether a Kotlin class or object names `name` among its supertypes.
fn extends(class: Node, text: &str, name: &str) -> bool {
    let mut c = class.walk();
    class.named_children(&mut c).filter(|d| d.kind().starts_with("delegation_specifier")).any(|d| {
        let s = &text[d.byte_range()];
        s.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).any(|w| w == name || w.ends_with(&format!(".{name}")))
    })
}

/// The names of the classes a declaration is nested in, outermost first.
fn enclosing_names(node: Node, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut n = node.parent();
    while let Some(p) = n {
        if matches!(p.kind(), "class_declaration" | "object_declaration") {
            if let Some(name) = class_name(p, text) {
                out.insert(0, name.to_owned());
            }
        }
        n = p.parent();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::imports::ImportStyle;
    use crate::domain::surround::{surround_lines_moving, Surrounder};

    fn surround(lang: Lang, surrounder: Surrounder, text: &str, from: &str, to: &str) -> String {
        let style = if lang == Lang::Kotlin { ImportStyle::Kotlin } else { ImportStyle::Java };
        let start = text.find(from).unwrap();
        let start = line_start(text, start);
        let end = text.find(to).unwrap() + to.len() + 1;
        let defaults = crate::domain::surround::moves_declarations(style, surrounder).unwrap();
        let out = declarations_out(lang, text, start..end, defaults).expect("declarations to move");
        let done = surround_lines_moving(style, surrounder, text, start..end, "    ", &out);
        let mut result = text.to_owned();
        result.replace_range(done.range.clone(), &done.text);
        result
    }

    #[test]
    fn moves_kotlin_declarations_out() {
        // IntelliJ's surroundWith/tryCatch/moveDeclarationsOut.kt.
        let text = "fun foo() {\n    val a = \"aaa\"\n    val b = \"aaa\"\n\n    a.charAt(1)\n    b.charAt(1)\n}\n";
        assert_eq!(
            surround(Lang::Kotlin, Surrounder::TryCatch, text, "val a", "val b = \"aaa\""),
            "fun foo() {\n    val a: String\n    val b = try {\n        a = \"aaa\"\n        \"aaa\"\n    } catch (e: Exception) {\n        throw e\n    }\n\n    a.charAt(1)\n    b.charAt(1)\n}\n"
        );
        // if/moveDeclarationsOut/var/defaultValue: defaults for `var`s.
        let text = "fun foo() {\n    var a: Int = 1\n    var c: Boolean = true\n    var g: Float = 1\n    a = 2\n    c = false\n    g = 2\n}\n";
        assert_eq!(
            surround(Lang::Kotlin, Surrounder::If, text, "var a", "var g: Float = 1"),
            "fun foo() {\n    var a: Int = 0\n    var c: Boolean = false\n    var g: Float = if () {\n        a = 1\n        c = true\n        1\n    }\n    a = 2\n    c = false\n    g = 2\n}\n"
        );
        // functionLiteral/moveDeclarationsOutWithNonDeclarationLastStatement.kt,
        // and a local function used after (if/moveDeclarationsOut/function).
        let text = "fun foo() {\n    val a = \"aaa\"\n    fun test() {}\n    boo(\"a\")\n\n    a.get(1)\n    test()\n}\n";
        assert_eq!(
            surround(Lang::Kotlin, Surrounder::Run, text, "val a", "boo(\"a\")"),
            "fun foo() {\n    val a: String\n    fun test() {}\n    run {\n        a = \"aaa\"\n        boo(\"a\")\n    }\n\n    a.get(1)\n    test()\n}\n"
        );
        // Nothing used after: nothing moves.
        let text = "fun foo() {\n    val a = 1\n    println(a)\n}\n";
        assert_eq!(declarations_out(Lang::Kotlin, text, text.find("    val").unwrap()..text.find("}\n").unwrap(), true), None);
    }

    #[test]
    fn moves_java_declarations_out() {
        let text = "class A {\n    void f() {\n        int a = 1, b;\n        final String s = \"x\";\n        int[] xs = {1, 2};\n        g();\n        use(a, s, xs);\n    }\n}\n";
        assert_eq!(
            surround(Lang::Java, Surrounder::If, text, "int a", "g();"),
            "class A {\n    void f() {\n        int a = 0, b;\n        final String s;\n        int[] xs = null;\n        if () {\n            a = 1;\n            s = \"x\";\n            xs = new int[]{1, 2};\n            g();\n        }\n        use(a, s, xs);\n    }\n}\n"
        );
        // No default values for these surrounders.
        let text = "class A {\n    void f() {\n        var n = 5;\n        g();\n        use(n);\n    }\n}\n";
        assert_eq!(
            surround(Lang::Java, Surrounder::TryFinally, text, "var n", "g();"),
            "class A {\n    void f() {\n        int n;\n        try {\n            n = 5;\n            g();\n        } finally {\n            \n        }\n        use(n);\n    }\n}\n"
        );
    }

    #[test]
    fn statements_only_in_code_blocks() {
        let at = |text: &str, word: &str| crate::domain::surround::lines_of(text, text.find(word).unwrap()..text.find(word).unwrap());
        let kt = "class A {\n    val a = 1\n    fun f() {\n        g()\n        list.forEach {\n            h(it)\n        }\n    }\n}\nval top = 1\n";
        assert!(!surrounds_statements(Lang::Kotlin, kt, at(kt, "val a"), false));
        assert!(surrounds_statements(Lang::Kotlin, kt, at(kt, "g()"), false));
        assert!(surrounds_statements(Lang::Kotlin, kt, at(kt, "h(it)"), false));
        assert!(!surrounds_statements(Lang::Kotlin, kt, at(kt, "val top"), false));
        assert!(surrounds_statements(Lang::Kotlin, "plugins {\n}\nprintln(1)\n", 12..22, true));
        let java = "class A {\n    int a = 1;\n    void f() {\n        g();\n    }\n    static {\n        h();\n    }\n}\n";
        assert!(!surrounds_statements(Lang::Java, java, at(java, "int a"), false));
        assert!(surrounds_statements(Lang::Java, java, at(java, "g();"), false));
        assert!(surrounds_statements(Lang::Java, java, at(java, "h();"), false));
        // A block or a call cut in two.
        let java = "class C {\n  void f() {\n    if (a) {\n      g(1,\n        \")\"); // }\n    }\n  }\n}\n";
        let from_to = |from: &str, to: &str| java.find(from).unwrap()..java.find(to).unwrap() + to.len();
        assert!(surrounds_statements(Lang::Java, java, from_to("if (a)", "// }\n    }"), false));
        assert!(surrounds_statements(Lang::Java, java, from_to("      g(1", "// }"), false));
        assert!(!surrounds_statements(Lang::Java, java, from_to("      g(1", "// }\n    }"), false));
        assert!(!surrounds_statements(Lang::Java, java, from_to("if (a)", "g(1,"), false));
        let kt = "fun f() {\n    println(\"${a}\")\n}\n";
        assert!(surrounds_statements(Lang::Kotlin, kt, at(kt, "println"), false));
    }

    #[test]
    fn knows_expression_contexts() {
        let at = |text: &str, what: &str| {
            let start = text.find(what).unwrap();
            start..start + what.len()
        };
        let text = "fun foo(x: Boolean, s: String) {\n    x || s.isEmpty()\n    val a = s\n    s.length + 1\n}\n";
        let c = expression_context(Lang::Kotlin, text, at(text, "x || s.isEmpty()")).unwrap();
        assert_eq!((c.ty.as_deref(), c.statement.is_some(), c.parenthesize), (Some("Boolean"), true, false));
        let c = expression_context(Lang::Kotlin, text, at(text, "x ||").start..at(text, "x ||").start + 1).unwrap();
        assert_eq!((c.ty.as_deref(), c.statement.is_some(), c.parenthesize), (Some("Boolean"), false, true));
        let c = expression_context(Lang::Kotlin, text, text.rfind("= s").unwrap() + 2..text.rfind("= s").unwrap() + 3).unwrap();
        assert_eq!((c.ty.as_deref(), c.statement.is_some(), c.parenthesize), (Some("String"), false, false));
        assert_eq!(expression_context(Lang::Kotlin, text, at(text, "|| s")), None);

        let text = "class A {\n    void f(String s, int n) {\n        s.isEmpty();\n        foo(s).trim();\n        int m = n + 1;\n    }\n}\n";
        let c = expression_context(Lang::Java, text, at(text, "s.isEmpty()")).unwrap();
        assert_eq!(c.statement.map(|r| &text[r]), Some("s.isEmpty();"));
        let c = expression_context(Lang::Java, text, at(text, "foo(s)")).unwrap();
        assert_eq!((c.statement, c.enclosing.map(|r| &text[r])), (None, Some("foo(s).trim();")));
        let c = expression_context(Lang::Java, text, at(text, "n + 1")).unwrap();
        assert_eq!((c.ty, c.enclosing, c.parenthesize), (None, None, true));
        let c = expression_context(Lang::Java, text, text.rfind("n + 1").unwrap()..text.rfind("n + 1").unwrap() + 1).unwrap();
        assert_eq!(c.ty.as_deref(), Some("int"));
    }

    #[test]
    fn lists_when_branches() {
        let none = |_: &str| Vec::new();
        // when/enum.kt (entries separated properly).
        let text = "enum class MyEnum {\n    FIRST, SECOND\n}\n\nfun foo() {\n    val a = MyEnum.FIRST\n    a\n}\n";
        let at = text.rfind("a\n").unwrap();
        assert_eq!(when_branches(text, at..at + 1, &none, &none), ["MyEnum.FIRST", "MyEnum.SECOND"]);
        let text = "sealed class Shape {\n    class Circle(val r: Int) : Shape()\n    object Empty : Shape()\n}\nclass Square : Shape()\n\nfun foo(s: Shape?) {\n    s\n}\n";
        let at = text.rfind("s\n").unwrap();
        assert_eq!(when_branches(text, at..at + 1, &none, &none), ["is Shape.Circle", "Shape.Empty", "is Square", "null"]);
        // A class elsewhere: found through the lookups.
        // (a license header's `;` doesn't make it Java).
        let color = "/*\n * Licensed under the Apache License (the \"License\");\n */\npackage a\n\nenum class Color {\n    RED,\n    GREEN,\n}\n".to_owned();
        let classes = move |n: &str| if n == "Color" { vec![color.clone()] } else { Vec::new() };
        let text = "fun f(c: Color) {\n    c\n}\n";
        let at = text.rfind("c\n").unwrap();
        assert_eq!(when_branches(text, at..at + 1, &classes, &none), ["Color.RED", "Color.GREEN"]);
        let text = "fun f(n: Int) {\n    n\n}\n";
        let at = text.rfind("n\n").unwrap();
        assert!(when_branches(text, at..at + 1, &none, &none).is_empty());
    }

    #[test]
    fn guesses_container_elements() {
        let text = "class A {\n  void f(List<Dog> dogs) {\n    List pets = new ArrayList();\n    pets.add(new Cat());\n    Dog d = new Dog();\n    pets.add(0, d);\n    pets.add(3);\n    use(pets.get(0)); use(dogs.get(0)); use(pets.size());\n  }\n}";
        let cast = |expr: &str| {
            let at = text.find(expr).unwrap();
            container_types(text, at..at + expr.len(), &|_| Vec::new())
        };
        assert_eq!(cast("pets.get(0)"), vec!["Cat".to_owned(), "Dog".into()]);
        assert_eq!(cast("dogs.get(0)"), vec!["Dog".to_owned()]);
        assert!(cast("pets.size()").is_empty());
    }

    #[test]
    fn guesses_cast_types() {
        let guess = |text: &str, nth: usize| {
            let at = text.match_indices("o.x").nth(nth).unwrap().0;
            expression_context(Lang::Java, text, at..at + 1).unwrap().cast_types
        };
        let text = "class A {\n    void f(Object o) {\n        if (o instanceof String && ok) {\n            o.x();\n        } else {\n            o.x();\n        }\n        if (!(o instanceof Integer)) return;\n        o.x();\n    }\n}\n";
        assert_eq!(guess(text, 0), ["String"]);
        assert!(guess(text, 1).is_empty());
        assert_eq!(guess(text, 2), ["Integer"]);
        let text = "class A {\n    boolean f(Object o) {\n        return o instanceof Number && o.x() > 0;\n    }\n}\n";
        assert_eq!(guess(text, 0), ["Number"]);
    }
}
