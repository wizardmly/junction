//! Junction: which syntax nodes fold in Kotlin and Java, the way IntelliJ's
//! folding builders pick them (`KotlinFoldingBuilder.needFolding` /
//! `getRangeToFold`; `JavaFrontendFoldings` / `JavaBackendFoldings`):
//! bodies, lambdas, comments, multi-line strings, argument lists, not every
//! node that spans lines; XML folds its elements and comments
//! (`XmlCodeFoldingBuilder`). Without this a function's statements, one argument
//! or a property declaration folded too (most of them keeping their first and
//! last line, with no placeholder), Collapse picked those over the enclosing
//! body, and Expand to Level counted them as levels. Other languages keep
//! folding every node of three lines or more.

use tree_sitter::Node;

/// Whether `language` folds by these rules rather than by every node.
pub(crate) fn has_rules(language: &str) -> bool {
    matches!(language, "kotlin" | "java" | "xml")
}

/// The fewest rows past its first a fold of `language` spans. IntelliJ's
/// builders fold anything that takes a line break (`fun f() {` and `}`,
/// two imports, `<activity` and its last attribute with `/>`); a two-line
/// fold that collapses into no placeholder is dropped later, as it would
/// hide nothing. Other languages keep folds of three lines or more.
pub(crate) fn min_extra_rows(language: &str) -> usize {
    if has_rules(language) { 1 } else { 2 }
}

/// The rows `node` folds over (first and last), or `None` when it doesn't
/// fold. Only for a language that [`has_rules`].
pub(crate) fn fold_rows(language: &str, node: Node) -> Option<(usize, usize)> {
    match language {
        "kotlin" => kotlin(node),
        "java" => java(node),
        "xml" => xml(node),
        _ => None,
    }
}

/// The row of a node's last character. A node that takes its line break
/// with it (Kotlin's declarations do) ends at column 0 of the next row,
/// which is not part of it: folding to there hid the closing brace and kept
/// the blank line after it in view.
pub(crate) fn last_row(node: Node) -> usize {
    let end = node.end_position();
    if end.column == 0 && end.row > node.start_position().row {
        end.row - 1
    } else {
        end.row
    }
}

fn whole(node: Node) -> Option<(usize, usize)> {
    Some((node.start_position().row, last_row(node)))
}

fn children<'a>(node: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    (0..node.child_count()).filter_map(move |i| node.child(i as u32))
}

/// From a node's first `{` to the `}` that closes it, both its own tokens
/// (`try { }`, `catch (e) { }`, `init { }`, `when (x) { }`).
fn braces(node: Node) -> Option<(usize, usize)> {
    let open = children(node).find(|c| c.kind() == "{")?;
    let close = children(node).find(|c| c.kind() == "}" && c.start_byte() > open.start_byte())?;
    Some((open.start_position().row, close.start_position().row))
}

fn starts_with_brace(node: Node) -> bool {
    node.child(0).is_some_and(|c| c.kind() == "{")
}

fn kotlin(node: Node) -> Option<(usize, usize)> {
    match node.kind() {
        // IMPORT_LIST, BLOCK_COMMENT / KDOC, CLASS_BODY, FUNCTION_LITERAL,
        // PRIMARY_CONSTRUCTOR, STRING_TEMPLATE.
        "import_list" | "multiline_comment" | "class_body" | "enum_class_body" | "lambda_literal"
        | "primary_constructor" | "string_literal" => whole(node),
        // A BLOCK outside a lambda: a `{ }` function, getter or setter body,
        // and the bodies of `if`, `else`, `for`, `while`.
        "function_body" | "control_structure_body" if starts_with_brace(node) => whole(node),
        "anonymous_initializer" | "secondary_constructor" | "try_expression" | "catch_block" | "finally_block"
        | "when_expression" => braces(node),
        // A call with two arguments or more, a trailing lambda being one
        // (`shouldFoldCall`), and an annotation's arguments: from `(` to `)`.
        "value_arguments" => {
            let parent = node.parent()?;
            let call = parent.kind() == "call_suffix"
                && children(node).filter(|c| c.kind() == "value_argument").count()
                    + usize::from(children(parent).any(|c| c.kind() == "annotated_lambda"))
                    >= 2;
            let annotation = parent.kind() == "constructor_invocation" && is_in_annotation(parent);
            (call || annotation).then(|| whole(node)).flatten()
        }
        "function_declaration" => expression_body(node),
        _ => None,
    }
}

fn is_in_annotation(node: Node) -> bool {
    let mut at = node.parent();
    while let Some(n) = at {
        match n.kind() {
            "annotation" => return true,
            "modifiers" | "class_declaration" | "function_declaration" | "source_file" => return false,
            _ => at = n.parent(),
        }
    }
    false
}

/// A `fun` with an expression body folds from the last line break before
/// the body to its end: the row of `=` when the body starts a line, the row
/// before `=` when `=` does, the parameter list when it spans lines, or the
/// body's row when it is `fun`'s.
fn expression_body(node: Node) -> Option<(usize, usize)> {
    let body = children(node).find(|c| c.kind() == "function_body")?;
    if starts_with_brace(body) {
        return None;
    }
    let equals = children(body).find(|c| c.kind() == "=")?;
    let expression = children(body).find(|c| c.is_named())?;
    let fun_row = children(node).find(|c| c.kind() == "fun")?.start_position().row;
    let body_row = expression.start_position().row;
    let eq_row = equals.start_position().row;
    let end = last_row(node);
    let start = if body_row == fun_row {
        body_row
    } else if body_row > eq_row {
        eq_row
    } else if let Some(before) = body.prev_sibling().filter(|p| p.end_position().row < eq_row) {
        before.end_position().row
    } else if let Some(params) = children(node)
        .find(|c| c.kind() == "function_value_parameters")
        .filter(|p| p.end_position().row > p.start_position().row)
    {
        params.start_position().row
    } else {
        fun_row
    };
    Some((start, end))
}

fn java(node: Node) -> Option<(usize, usize)> {
    match node.kind() {
        "block_comment" | "annotation_argument_list" | "constructor_body" => whole(node),
        // Text blocks only: an ordinary string can't span lines.
        "string_literal" => whole(node),
        // Method, constructor, initializer and lambda bodies, and the blocks
        // of control flow that hold a statement (`visitCodeBlock`); a
        // `switch` body is a code block too.
        "block" | "switch_block" => {
            let parent = node.parent()?.kind();
            let body = matches!(parent, "method_declaration" | "static_initializer" | "lambda_expression" | "class_body" | "enum_body_declarations");
            (body || node.named_child_count() > 0).then(|| whole(node)).flatten()
        }
        // A class body, except the file's only top-level class
        // (`addFrontendFoldsForClass`); anonymous classes fold too.
        "class_body" | "interface_body" | "enum_body" | "annotation_type_body" => {
            let declaration = node.parent()?;
            let top = declaration.parent()?;
            let only = top.kind() == "program"
                && children(top).filter(|c| c.kind().ends_with("_declaration") && !matches!(c.kind(), "package_declaration" | "import_declaration" | "module_declaration")).count() == 1;
            (!only).then(|| whole(node)).flatten()
        }
        // A record's header (`PsiRecordHeader`).
        "formal_parameters" if node.parent().is_some_and(|p| p.kind() == "record_declaration") => whole(node),
        _ => None,
    }
}

/// Elements and comments (`XmlCodeFoldingBuilder.doAddForChildren`), the
/// prolog's comments too. Not the `content` between the tags or its runs of
/// text, nor the prolog itself.
fn xml(node: Node) -> Option<(usize, usize)> {
    match node.kind() {
        "element" | "Comment" => whole(node),
        _ => None,
    }
}
