//! Kotlin's `@Deprecated(…, ReplaceWith("…"))`: a use of what is deprecated
//! rewritten as the annotation says (`DeprecatedSymbolUsageFix`). The
//! arguments go where the pattern names the parameters and the receiver
//! where it says `this`. What the rewrite would run twice, or not at all,
//! is first put in a local variable, and `a?.old()` that can't become
//! `a?.new()` goes into `a?.let { … }` (`CodeInliner`). Where neither can
//! be done, no rewrite is offered. The use's comments stay: with the
//! argument they are next to, or before the rewrite.

use super::symbols::NodeAt;
use std::ops::Range;

use tree_sitter::Node;

use super::deprecated_uses::{declaration, kotlin_target, string_value};
use super::extract_method::{children, descendants};
use super::kotlin_signature::{arguments, closing, find_top, split};
use super::lang::Lang;
use super::nav::{is_word_char, position};
use super::store::{FileEntry, ProjectIndex};
use super::symbols::{self, Symbol, SymbolKind};

/// The edit that takes the deprecated use away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replace {
    pub title: String,
    pub range: Range<usize>,
    pub text: String,
    /// The annotation's `imports`.
    pub imports: Vec<String>,
    pub caret: usize,
    /// The deprecated declaration: its file, line and column.
    pub declared: (String, u32, u32),
    /// Its name.
    pub name: String,
    /// How IntelliJ names it: `old(Int)`.
    pub signature: String,
}

impl Replace {
    pub fn everywhere_title(&self) -> String {
        format!("Replace usages of '{}' in whole project", self.signature)
    }
}

/// A parameter of a declaration.
struct Parameter {
    name: String,
    /// The type, as written.
    ty: String,
    default: Option<String>,
    vararg: bool,
}

/// What a parameter stands for at the use.
#[derive(Clone)]
struct Value {
    text: String,
    /// The parameter's default: the use passes nothing.
    defaulted: bool,
    /// Passed after the parentheses.
    trailing: bool,
    /// Passed by name.
    named: bool,
    /// Nothing happens when it is evaluated, however often.
    pure: bool,
    /// It stays whole next to any operator.
    atomic: bool,
    /// The arguments a `vararg` takes, `*` before those spread.
    items: Vec<String>,
    /// Where the use writes it: the order it is evaluated in.
    at: usize,
    comments: Comments,
}

/// The comments next to an argument.
#[derive(Clone, Default)]
struct Comments {
    /// `/* … */` before and after it, with the space between.
    before: String,
    after: String,
    /// `// …`, which ends its line.
    line: Vec<String>,
}

/// How a name is used.
struct Use<'t> {
    /// What is replaced: the call, or the name with what it is on.
    node: Node<'t>,
    receiver: Option<Node<'t>>,
    /// `?.` before the name.
    safe: bool,
    call: Option<Node<'t>>,
    /// The `b` of `a old b`.
    infix: Option<Node<'t>>,
    /// The name is written to.
    written: bool,
    /// A type's name in a type.
    ty: bool,
    /// The name of a `::name`.
    reference: bool,
}

/// What to replace the deprecated name at `caret` of the Kotlin file at
/// `path` with.
pub fn replace_with(index: &ProjectIndex, path: &str, text: &str, caret: usize) -> Option<Replace> {
    let start = text.get(..caret)?.char_indices().rev().take_while(|(_, c)| is_word_char(*c)).last().map_or(caret, |(i, _)| i);
    let end = caret + text[caret..].find(|c| !is_word_char(c)).unwrap_or(text.len() - caret);
    if start == end {
        return None;
    }
    let tree = symbols::parse(Lang::Kotlin, text)?;
    let name = tree.root_node().node_at(start, end).filter(|n| n.byte_range() == (start..end))?;
    let used = used(name, text)?;
    let property = !used.called() && !used.ty && !used.reference;
    let (file, entry, symbol) = kotlin_target(index, path, text, &(start..end), property)?;
    let source = index.read_text(&file)?;
    let declared = symbols::parse(Lang::Kotlin, &source)?;
    let (node, modifiers) = declaration(&declared, &source, symbol)?;
    let (pattern, imports) = annotated(modifiers)?;
    let parameters = if used.called() { parameters(node, &source)? } else { Vec::new() };
    // What the pattern can't be given: the types the use chose.
    let generics: Vec<&str> = children(node).into_iter().filter(|c| c.kind() == "type_parameters").flat_map(children).filter_map(|p| children(p).into_iter().find(|c| c.kind() == "type_identifier")).map(|n| &source[n.byte_range()]).collect();
    if !used.ty && pattern.split(|c: char| !is_word_char(c)).any(|word| generics.contains(&word)) {
        return None;
    }
    let Rewritten { text: mut new, caret, mut before } = rewrite(index, &used, text, &parameters, &pattern, entry, symbol)?;
    let mut range = used.node.byte_range();
    let mut caret = range.start + caret;
    // A comment the rewrite has no place for goes in front of it.
    let mut blocks = String::new();
    for comment in lost_comments(used.node, text, &before, &new) {
        if comment.starts_with("//") {
            before.push(comment.to_owned());
        } else {
            blocks.push_str(comment);
        }
    }
    caret += blocks.len();
    new.insert_str(0, &blocks);
    // What runs first goes on lines of its own before the statement.
    if !before.is_empty() {
        let statement = statement_start(used.node, text)?;
        let line = text[..statement].rfind('\n').map_or(0, |i| i + 1);
        let indent = &text[line..statement];
        let mut lines: String = before.iter().map(|statement| format!("{statement}\n{indent}")).collect();
        caret += lines.len() - (range.start - statement);
        caret += range.start - statement;
        lines.push_str(&text[statement..range.start]);
        new.insert_str(0, &lines);
        range.start = statement;
    }
    let signature = signature(node, &source, symbol, &used);
    let (declared, name) = ((file, symbol.line, symbol.col), symbol.name.clone());
    Some(Replace { title: format!("Replace with '{pattern}'"), range, text: new, imports, caret, declared, name, signature })
}

/// Where the statement that evaluates `node` first of all starts: lines can
/// go before it and nothing changes its order. It has to be in a block and
/// start its own line.
fn statement_start(node: Node, text: &str) -> Option<usize> {
    let mut at = node;
    let statement = loop {
        let parent = at.parent()?;
        if parent.kind() == "statements" {
            break at;
        }
        let first = parent.start_byte() == at.start_byte();
        let value = match parent.kind() {
            // `val x = …`, `return …`, `x = …`.
            "property_declaration" => all(parent).iter().position(|c| c.kind() == "=").is_some_and(|equals| all(parent).get(equals + 1) == Some(&at)),
            "jump_expression" => true,
            "assignment" => parent.named_child(0).is_some_and(|left| left != at && left.kind() == "directly_assignable_expression" && left.named_child_count() == 1) && all(parent).iter().any(|c| c.kind() == "="),
            // The first argument of a call of a plain name.
            "value_argument" => parent.parent().is_some_and(|list| {
                list.named_child(0) == Some(parent) && list.parent().is_some_and(|suffix| suffix.kind() == "call_suffix" && suffix.parent().and_then(|call| call.child(0)).is_some_and(|callee| callee.kind() == "simple_identifier"))
            }),
            _ => false,
        };
        at = match parent.kind() {
            _ if first || value => parent,
            // On the way from a first argument to its call.
            "value_arguments" | "call_suffix" => parent,
            "call_expression" if at.kind() == "call_suffix" => parent,
            _ => return None,
        };
    };
    let start = statement.start_byte();
    let line = text[..start].rfind('\n').map_or(0, |i| i + 1);
    text[line..start].trim().is_empty().then_some(start)
}

/// The declaration as IntelliJ's "in whole project" action renders it: a
/// function's name and parameter types, a property's name and type.
fn signature(node: Node, source: &str, symbol: &Symbol, used: &Use) -> String {
    let name = &symbol.name;
    if symbol.kind.is_type() || used.ty {
        return name.clone();
    }
    let receiver = symbol.supers.iter().find_map(|s| s.strip_prefix(symbols::EXTENDS)).map(|class| format!("{class}.")).unwrap_or_default();
    if used.called() {
        let types: Vec<String> = parameters(node, source).unwrap_or_default().into_iter().map(|p| if p.vararg { format!("vararg {}", p.ty) } else { p.ty }).collect();
        return format!("{receiver}{name}({})", types.join(", "));
    }
    let ty = children(node).into_iter().find(|c| c.kind() == "variable_declaration").and_then(|v| v.named_child(1)).map(|t| format!(": {}", &source[t.byte_range()]));
    format!("{receiver}{name}{}", ty.unwrap_or_default())
}

/// The project's Kotlin files that write `word`, with their texts.
pub fn files_writing(index: &ProjectIndex, word: &str) -> Vec<(String, String)> {
    let listed = super::word_search::search(&index.root, &[word], true, super::word_search::Print::Files, &["kt", "kts"]);
    listed.lines().filter_map(|path| Some((path.to_owned(), std::fs::read_to_string(index.root.join(path)).ok()?))).collect()
}

/// Every use in `files` of what `first` replaces, rewritten (IntelliJ's
/// "Replace usages of … in whole project"): the new text of each file that
/// changes. An import of it that nothing needs any more goes.
pub fn replace_everywhere(index: &ProjectIndex, files: &[(String, String)], first: &Replace) -> Vec<(String, String)> {
    let (declaring, line, col) = &first.declared;
    let name = first.name.as_str();
    // The names a file imports it by.
    let imported_as = index.read_text(declaring).and_then(|source| {
        let package = crate::domain::imports::header(&source).package;
        let entry = index.file(declaring)?;
        let symbol = entry.symbols.iter().find(|s| (s.line, s.col) == (*line, *col))?;
        let names = [(!package.is_empty()).then_some(package.as_str()), symbol.container.as_deref(), Some(name)];
        Some(names.into_iter().flatten().collect::<Vec<_>>().join("."))
    });
    files
        .iter()
        .filter_map(|(path, original)| {
            let here = |text: &str| -> Vec<Replace> {
                word_starts(text, name)
                    .filter(|&at| path != declaring || position(text, at) != (*line, *col))
                    .filter_map(|at| replace_with(index, path, text, at))
                    .filter(|r| r.declared == first.declared)
                    .collect()
            };
            let mut found = here(original);
            let mut left = found.len();
            if left == 0 {
                return None;
            }
            let mut text = original.clone();
            let mut imports: Vec<String> = Vec::new();
            // A use inside another's arguments goes first, the outer one
            // in the next round.
            while left > 0 && !found.is_empty() {
                found.sort_by_key(|r| r.range.len());
                let mut chosen: Vec<Replace> = Vec::new();
                for r in found {
                    if chosen.len() < left && chosen.iter().all(|c| r.range.end <= c.range.start || c.range.end <= r.range.start) {
                        chosen.push(r);
                    }
                }
                chosen.sort_by_key(|r| std::cmp::Reverse(r.range.start));
                left -= chosen.len();
                for r in chosen {
                    text.replace_range(r.range, &r.text);
                    imports.extend(r.imports);
                }
                found = if left > 0 { here(&text) } else { Vec::new() };
            }
            add_imports(&mut text, &imports);
            if let Some(qualified) = &imported_as {
                remove_unneeded_import(&mut text, qualified, name);
            }
            (text != *original).then(|| (path.clone(), text))
        })
        .collect()
}

/// Where `word` starts as a whole word.
fn word_starts<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(word).map(|(at, _)| at).filter(move |&at| !text[..at].chars().next_back().is_some_and(is_word_char) && !text[at + word.len()..].starts_with(is_word_char))
}

fn add_imports(text: &mut String, imports: &[String]) {
    use crate::domain::imports::{header, implicit_packages, import_edit, is_visible, ImportStyle};
    for qualified in imports {
        let h = header(text);
        let imported: Vec<String> = h.imports.iter().map(|(_, q)| q.clone()).chain(h.wildcards.iter().map(|w| format!("{w}.*"))).collect();
        if !is_visible(qualified, Some(&h.package), &imported, &implicit_packages(ImportStyle::Kotlin)) {
            let (at, line) = import_edit(ImportStyle::Kotlin, text, qualified);
            text.insert_str(at, &line);
        }
    }
}

/// Takes `import qualified` out of `text` when `name` is written nowhere
/// else in its code.
fn remove_unneeded_import(text: &mut String, qualified: &str, name: &str) {
    let written = |line: &str| {
        let line = line.trim_start();
        !["import ", "//", "*", "/*"].iter().any(|start| line.starts_with(start)) && word_starts(line, name).next().is_some()
    };
    if text.lines().any(written) {
        return;
    }
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim().strip_prefix("import ").is_some_and(|imported| imported.trim() == qualified) {
            let end = at + line.len();
            text.replace_range(at..end, "");
            return;
        }
        at += line.len();
    }
}

/// How `name` is used, in a way that can be rewritten.
fn used<'t>(name: Node<'t>, text: &str) -> Option<Use<'t>> {
    // An `import` names it without using it.
    if std::iter::successors(name.parent(), Node::parent).any(|n| matches!(n.kind(), "import_header" | "package_header")) {
        return None;
    }
    let parent = name.parent()?;
    let mut used = Use { node: name, receiver: None, safe: false, call: None, infix: None, written: false, ty: false, reference: false };
    match (name.kind(), parent.kind()) {
        ("type_identifier", _) => {
            // `Old<T>`, not `a.Old`, whose qualifier would be left.
            if parent.kind() != "user_type" || children(parent).iter().filter(|c| c.kind() == "type_identifier").count() != 1 {
                return None;
            }
            used.ty = true;
            used.node = parent;
            return Some(used);
        }
        ("simple_identifier", "navigation_suffix") => {
            let navigation = parent.parent()?;
            used.node = navigation;
            used.receiver = navigation.child(0);
            used.safe = text[parent.byte_range()].starts_with("?.");
            if text[parent.byte_range()].starts_with("::") {
                used.node = name;
                used.receiver = None;
                used.reference = true;
                return Some(used);
            }
            match navigation.kind() {
                "navigation_expression" => {}
                "directly_assignable_expression" => used.written = true,
                _ => return None,
            }
        }
        ("simple_identifier", "infix_expression") => {
            let parts: Vec<Node> = children(parent).into_iter().filter(|c| !is_comment(*c)).collect();
            // `a old b`, not an `old` on either side.
            if let [left, operator, right] = parts[..]
                && operator == name
            {
                used.node = parent;
                used.receiver = Some(left);
                used.infix = Some(right);
                return Some(used);
            }
        }
        ("simple_identifier", "directly_assignable_expression") => used.written = true,
        ("simple_identifier", "callable_reference") => used.reference = true,
        ("simple_identifier", _) => {}
        _ => return None,
    }
    let outer = used.node;
    if let Some(call) = outer.parent().filter(|p| p.kind() == "call_expression" && p.child(0) == Some(outer)) {
        used.node = call;
        used.call = Some(call);
    }
    Some(used)
}

impl Use<'_> {
    /// Whether the name is a function that is called.
    fn called(&self) -> bool {
        self.call.is_some() || self.infix.is_some()
    }
}

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "multiline_comment")
}

/// The comments of `node` that neither `before` nor `new` has.
fn lost_comments<'a>(node: Node, text: &'a str, before: &[String], new: &str) -> Vec<&'a str> {
    let written: Vec<&str> = descendants(node).into_iter().filter(|n| is_comment(*n)).map(|n| text[n.byte_range()].trim_end()).collect();
    let kept = format!("{}\n{new}", before.join("\n"));
    let mut lost: Vec<&str> = Vec::new();
    for (i, comment) in written.iter().enumerate() {
        // The same comment can be written more than once.
        if written[..i].iter().filter(|c| *c == comment).count() >= kept.matches(comment).count() {
            lost.push(comment);
        }
    }
    lost
}

/// The pattern and the imports of the `ReplaceWith` in a declaration's
/// modifiers.
fn annotated(modifiers: &str) -> Option<(String, Vec<String>)> {
    let at = modifiers.find("@Deprecated")?;
    let open = at + modifiers[at..].find('(')?;
    let of_deprecated = arguments(modifiers, open + 1..closing(modifiers, open)?);
    let (_, value) = of_deprecated.iter().find(|(name, _)| name.as_deref() == Some("replaceWith")).or_else(|| of_deprecated.get(1).filter(|(name, _)| name.is_none()))?;
    let value = &modifiers[value.clone()];
    let open = value.find('(').filter(|at| value[..*at].trim_end().ends_with("ReplaceWith"))?;
    let of_replace = arguments(value, open + 1..closing(value, open)?);
    let (_, expression) = of_replace.iter().find(|(name, _)| name.as_deref() == Some("expression")).or_else(|| of_replace.first().filter(|(name, _)| name.is_none()))?;
    let expression = string_value(&value[expression.clone()])?;
    let mut imports = Vec::new();
    for (name, range) in &of_replace {
        let written = &value[range.clone()];
        match name.as_deref() {
            Some("imports") => {
                let list = written.trim_start_matches("arrayOf").trim_start_matches(['[', '(']).trim_end_matches([']', ')']);
                imports.extend(split(list).into_iter().filter_map(string_value));
            }
            // `vararg val imports`.
            None if written != &value[of_replace[0].1.clone()] => imports.extend(string_value(written)),
            _ => {}
        }
    }
    let expression = expression.trim().to_owned();
    (!expression.is_empty()).then_some((expression, imports))
}

/// The parameters of a function, or of a class's primary constructor.
fn parameters(node: Node, text: &str) -> Option<Vec<Parameter>> {
    let list = match node.kind() {
        "class_declaration" => match children(node).into_iter().find(|c| c.kind() == "primary_constructor") {
            Some(constructor) => constructor,
            None => return Some(Vec::new()),
        },
        "function_declaration" | "secondary_constructor" => children(node).into_iter().find(|c| c.kind() == "function_value_parameters")?,
        _ => return None,
    };
    // The grammar leaves defaults outside the parameters: read the text.
    let written = &text[list.byte_range()];
    let open = written.find('(')?;
    let close = written.rfind(')')?;
    split(&written[open + 1..close]).into_iter().map(parameter).collect()
}

/// `@Ann vararg val name: Type = default`.
fn parameter(written: &str) -> Option<Parameter> {
    let colon = find_top(written, &(0..written.len()), ":")?;
    let end = find_top(written, &(colon..written.len()), "=");
    let mut words = written[..colon].split_whitespace().rev();
    let name = words.next()?.trim_matches('`').to_owned();
    let vararg = words.any(|w| w == "vararg");
    let ty = written[colon + 1..end.unwrap_or(written.len())].trim().to_owned();
    let default = end.map(|at| written[at + 1..].trim().to_owned());
    Some(Parameter { name, ty, default, vararg })
}

/// The node's children, the punctuation too.
fn all(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// Kinds of expression that nothing can take apart.
fn atomic(node: Node) -> bool {
    let kind = node.kind();
    kind.ends_with("_literal") || matches!(kind, "simple_identifier" | "call_expression" | "navigation_expression" | "indexing_expression" | "parenthesized_expression" | "this_expression" | "callable_reference" | "null")
}

/// Whether evaluating `node` does nothing but give its value.
fn pure(node: Node) -> bool {
    match node.kind() {
        "call_expression" | "indexing_expression" | "assignment" => false,
        "postfix_expression" => false,
        "lambda_literal" | "anonymous_function" => true,
        _ => {
            let mut cursor = node.walk();
            let pure = node.children(&mut cursor).all(pure);
            pure
        }
    }
}

/// The expression `text` is, when it parses as one.
fn value_of(text: &str) -> Option<(bool, bool)> {
    let source = format!("val x = {text}\n");
    let tree = symbols::parse(Lang::Kotlin, &source)?;
    if tree.root_node().has_error() {
        return None;
    }
    let node = expression(tree.root_node())?;
    Some((pure(node), atomic(node)))
}

/// The value of the `val x = …` that `root` holds.
fn expression(root: Node) -> Option<Node> {
    let property = root.child(0).filter(|n| n.kind() == "property_declaration")?;
    let parts = all(property);
    let equals = parts.iter().position(|c| c.kind() == "=")?;
    parts.get(equals + 1).copied()
}

/// What each parameter stands for: the call's arguments, then defaults.
fn values(call: Node, text: &str, parameters: &[Parameter]) -> Option<Vec<Value>> {
    if call.kind() == "infix_expression" {
        let parts = children(call);
        let at = parts.iter().rposition(|c| !is_comment(*c))?;
        let mut value = argument_value(parts[at], text, false);
        for comment in parts[..at].iter().rev().take_while(|c| c.kind() == "multiline_comment") {
            value.comments.before.insert_str(0, &format!("{} ", &text[comment.byte_range()]));
        }
        return (parameters.len() == 1).then(|| vec![value]);
    }
    let suffix = children(call).into_iter().find(|c| c.kind() == "call_suffix")?;
    let mut given: Vec<Option<Value>> = vec![None; parameters.len()];
    let mut next = 0;
    for part in children(suffix) {
        match part.kind() {
            "value_arguments" => {
                // A comment goes with the argument it is next to: the one
                // before it on its line, else the next.
                let mut leading = Comments::default();
                // The last argument's parameter and the row it ends on.
                let mut last: Option<(usize, usize)> = None;
                let mut comma = false;
                for argument in all(part) {
                    comma |= argument.kind() == ",";
                    if is_comment(argument) {
                        let comment = text[argument.byte_range()].trim_end();
                        let line = argument.kind() == "line_comment";
                        let ix = last.filter(|(_, row)| *row == argument.start_position().row && (line || !comma)).map(|(ix, _)| ix);
                        let space = if text[..argument.start_byte()].ends_with(char::is_whitespace) { " " } else { "" };
                        match ix.and_then(|ix| given[ix].as_mut()) {
                            Some(value) if line => value.comments.line.push(comment.to_owned()),
                            Some(value) => value.comments.after.push_str(&format!("{space}{comment}")),
                            None if line => leading.line.push(comment.to_owned()),
                            None => leading.before.push_str(&format!("{comment} ")),
                        }
                    }
                    if argument.kind() != "value_argument" {
                        continue;
                    }
                    let parts = all(argument);
                    let named = parts.len() > 2 && parts[1].kind() == "=";
                    let value = *parts.last()?;
                    let ix = if named { parameters.iter().position(|p| p.name == text[parts[0].byte_range()].trim_matches('`'))? } else { next };
                    let parameter = parameters.get(ix)?;
                    let mut value = argument_value(value, text, named);
                    value.comments = std::mem::take(&mut leading);
                    last = Some((ix, argument.end_position().row));
                    comma = false;
                    match &mut given[ix] {
                        Some(before) if parameter.vararg => {
                            before.text = format!("{}, {}", before.text, value.text);
                            before.items.extend(value.items);
                            before.pure &= value.pure;
                            before.comments.after.push_str(&value.comments.before);
                            before.comments.after.push_str(&value.comments.after);
                            before.comments.line.extend(value.comments.line);
                        }
                        Some(_) => return None,
                        none => *none = Some(value),
                    }
                    next = if parameter.vararg && !named { ix } else { ix + 1 };
                }
            }
            "annotated_lambda" => {
                let slot = given.last_mut()?;
                if slot.is_some() {
                    return None;
                }
                let written = &text[part.byte_range()];
                *slot = Some(Value { text: written.to_owned(), defaulted: false, trailing: true, named: false, pure: true, atomic: true, items: Vec::new(), at: part.start_byte(), comments: Comments::default() });
            }
            // Explicit type arguments would be lost.
            "type_arguments" => return None,
            _ => {}
        }
    }
    let mut out: Vec<Value> = Vec::new();
    for (parameter, given) in parameters.iter().zip(given) {
        let value = match (given, &parameter.default) {
            (Some(value), _) => value,
            (None, Some(default)) => {
                let texts: Vec<&str> = out.iter().map(|v| v.text.as_str()).collect();
                let (text, named) = substitute_words(default, &parameters[..out.len()], &texts);
                // An argument written twice would run twice.
                if named.iter().any(|ix| !out[*ix].pure) {
                    return None;
                }
                let (pure, atomic) = value_of(&text)?;
                Value { text, defaulted: true, trailing: false, named: false, pure, atomic, items: Vec::new(), at: 0, comments: Comments::default() }
            }
            (None, None) if parameter.vararg => Value { text: String::new(), defaulted: true, trailing: false, named: false, pure: true, atomic: true, items: Vec::new(), at: 0, comments: Comments::default() },
            _ => return None,
        };
        out.push(value);
    }
    // A `vararg` given as one array.
    for (parameter, value) in parameters.iter().zip(&mut out) {
        if parameter.vararg && !value.items.is_empty() {
            value.text = match &value.items[..] {
                [one] if one.starts_with('*') => one[1..].to_owned(),
                items => format!("{}({})", array_of(&parameter.ty), items.join(", ")),
            };
            value.atomic = true;
        }
    }
    Some(out)
}

/// The value of an argument the use writes.
fn argument_value(node: Node, text: &str, named: bool) -> Value {
    let written = &text[node.byte_range()];
    Value { text: written.to_owned(), defaulted: false, trailing: false, named, pure: pure(node), atomic: atomic(node), items: vec![written.to_owned()], at: node.start_byte(), comments: Comments::default() }
}

/// The function that makes the array of a `vararg` of `ty`.
fn array_of(ty: &str) -> &'static str {
    match ty {
        "Int" => "intArrayOf",
        "Long" => "longArrayOf",
        "Short" => "shortArrayOf",
        "Byte" => "byteArrayOf",
        "Char" => "charArrayOf",
        "Float" => "floatArrayOf",
        "Double" => "doubleArrayOf",
        "Boolean" => "booleanArrayOf",
        _ => "arrayOf",
    }
}

/// `written` with the parameters it names filled in, and which those are.
fn substitute_words(written: &str, parameters: &[Parameter], values: &[&str]) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut found = Vec::new();
    let (mut quoted, mut word_from) = (false, None);
    let mut push = |out: &mut String, from: usize, to: usize| {
        let word = &written[from..to];
        let member = written[..from].trim_end().ends_with('.');
        match parameters.iter().position(|p| p.name == word).filter(|ix| !member && *ix < values.len()) {
            Some(ix) => {
                out.push_str(values[ix]);
                found.push(ix);
            }
            None => out.push_str(word),
        }
    };
    for (i, c) in written.char_indices() {
        if !quoted && is_word_char(c) {
            word_from.get_or_insert(i);
            continue;
        }
        if let Some(from) = word_from.take() {
            push(&mut out, from, i);
        }
        quoted ^= c == '"';
        out.push(c);
    }
    if let Some(from) = word_from {
        push(&mut out, from, written.len());
    }
    (out, found)
}

/// The pattern being filled in.
struct Fill<'a> {
    pattern: &'a str,
    parameters: &'a [Parameter],
    values: Vec<Value>,
    /// The use's receiver, written before a `.`.
    receiver: Option<&'a str>,
    /// It without the brackets that takes, where none are needed.
    bare_receiver: Option<&'a str>,
    /// Where the pattern first names each parameter: where its comments go.
    first: Vec<usize>,
    /// The indent of the use's line.
    indent: &'a str,
    /// `.` or `?.`, and where the pattern's names that go on the receiver
    /// start.
    dot: &'static str,
    on_receiver: Vec<usize>,
    /// The pattern's outermost call, and the parameters of the function it
    /// calls.
    outer: Option<usize>,
    called: Vec<Parameter>,
}

impl Fill<'_> {
    /// The parameter the name at `node` is, not a member or a label.
    fn parameter(&self, node: Node) -> Option<usize> {
        if !matches!(node.kind(), "simple_identifier" | "interpolated_identifier") {
            return None;
        }
        let parent = node.parent()?;
        if parent.kind() == "navigation_suffix" || parent.kind() == "value_argument" && parent.child(0) == Some(node) && parent.child_count() > 2 {
            return None;
        }
        let name = self.pattern[node.byte_range()].trim_matches('`');
        self.parameters.iter().position(|p| p.name == name)
    }

    fn render(&self, node: Node) -> String {
        if node.kind() == "simple_identifier" && self.on_receiver.contains(&node.start_byte()) {
            let name = &self.pattern[node.byte_range()];
            return format!("{}{}{name}", self.receiver.unwrap_or_default(), self.dot);
        }
        if let Some(ix) = self.parameter(node) {
            let value = &self.values[ix];
            let parent = node.parent().map(|p| p.kind());
            let rendered = match parent {
                // `"$x"` needs braces for more than a name.
                _ if node.kind() == "interpolated_identifier" && !value.text.chars().all(is_word_char) => format!("{{{}}}", value.text),
                Some("value_argument" | "property_declaration") => value.text.clone(),
                _ if value.atomic => value.text.clone(),
                _ => format!("({})", value.text),
            };
            // Only at the first of the places a parameter is written.
            if node.kind() == "interpolated_identifier" || self.first[ix] != node.start_byte() {
                return rendered;
            }
            return format!("{}{rendered}{}", value.comments.before, value.comments.after);
        }
        match node.kind() {
            "this_expression" => {
                let argument = node.parent().is_some_and(|p| p.kind() == "value_argument");
                let receiver = self.bare_receiver.filter(|_| argument).or(self.receiver);
                receiver.map_or_else(|| self.pattern[node.byte_range()].to_owned(), str::to_owned)
            }
            // `this.a` with nothing on the use: `a`.
            "navigation_expression" if self.receiver.is_none() && node.child(0).is_some_and(|c| c.kind() == "this_expression" && &self.pattern[c.byte_range()] == "this") => {
                node.child(1).map_or_else(String::new, |suffix| self.pattern[suffix.byte_range()].trim_start_matches(['?', '.']).to_owned())
            }
            "call_expression" => self.call(node),
            // `*p` of a `vararg`: its arguments.
            "spread_expression" => match node.named_child(0).and_then(|c| self.parameter(c)).filter(|ix| self.parameters[*ix].vararg) {
                Some(ix) => self.values[ix].items.join(", "),
                None => self.parts(node),
            },
            _ => self.parts(node),
        }
    }

    /// The pattern's `new(x)` on the receiver written `a new x`, and where
    /// the name is.
    fn infix(&self, call: Node) -> Option<(String, usize)> {
        let receiver = self.bare_receiver.or(self.receiver)?;
        let [callee, suffix] = children(call)[..] else { return None };
        let name = match callee.kind() {
            "simple_identifier" if self.on_receiver.contains(&callee.start_byte()) => &self.pattern[callee.byte_range()],
            "navigation_expression" if callee.child(0).is_some_and(|c| &self.pattern[c.byte_range()] == "this") => self.pattern[callee.child(1)?.byte_range()].strip_prefix('.')?,
            _ => return None,
        };
        let [list] = children(suffix)[..] else { return None };
        let [argument] = children(list)[..] else { return None };
        if list.kind() != "value_arguments" || all(argument).len() != 1 {
            return None;
        }
        let mut value = self.render(argument);
        // What binds no tighter than `new` would be split by it.
        let source = format!("val x = {value}\n");
        let tree = symbols::parse(Lang::Kotlin, &source)?;
        let loose = ["infix_expression", "elvis_expression", "check_expression", "comparison_expression", "equality_expression", "conjunction_expression", "disjunction_expression", "if_expression"];
        if expression(tree.root_node()).is_none_or(|node| loose.contains(&node.kind())) {
            value = format!("({value})");
        }
        Some((format!("{receiver} {name} {value}"), receiver.len() + 1))
    }

    /// The node's text, its children filled in.
    fn parts(&self, node: Node) -> String {
        let mut out = String::new();
        let mut at = node.start_byte();
        for child in children(node) {
            out.push_str(&self.pattern[at..child.start_byte()]);
            out.push_str(&self.render(child));
            at = child.end_byte();
        }
        out.push_str(&self.pattern[at..node.end_byte()]);
        out
    }

    /// A call of the pattern: an argument that was passed after the
    /// parentheses stays there, and those that the use left to a default
    /// the new function has too are left to it.
    fn call(&self, node: Node) -> String {
        let [callee, suffix] = children(node)[..] else { return self.parts(node) };
        let parts = children(suffix);
        let Some(list) = parts.iter().find(|p| p.kind() == "value_arguments") else { return self.parts(node) };
        let written: Vec<Node> = children(*list).into_iter().filter(|c| c.kind() == "value_argument").collect();
        let reference = |argument: &Node| {
            let parts = all(*argument);
            let value = *parts.last()?;
            Some((self.parameter(value)?, parts.len() > 2))
        };
        let outer = self.outer == Some(node.id());
        let trailing = written.last().and_then(|last| reference(last)).filter(|(ix, _)| {
            // Where the new function takes it last.
            self.values[*ix].trailing && !parts.iter().any(|p| p.kind() == "annotated_lambda") && (!outer || self.called.is_empty() || written.len() == self.called.len() || written.len() > self.called.len())
        });
        let mut arguments: Vec<String> = Vec::new();
        // The `// …` that ends each argument's line.
        let mut ends: Vec<Vec<String>> = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        // Arguments after one left out or named are passed by name.
        let mut dropped = false;
        let mut changed = trailing.is_some();
        for (position, argument) in written.iter().enumerate() {
            if trailing.is_some() && position + 1 == written.len() {
                break;
            }
            let found = reference(argument);
            let spread = all(*argument).last().filter(|v| v.kind() == "spread_expression").and_then(|v| v.named_child(0)).and_then(|v| self.parameter(v));
            let new = self.called.get(position).filter(|_| outer);
            if let Some(ix) = found.filter(|(_, named)| !named).map(|(ix, _)| ix).or(spread) {
                let value = &self.values[ix];
                let default = new.and_then(|p| p.default.as_deref()).map(|d| {
                    let before: Vec<&str> = taken.iter().map(String::as_str).collect();
                    substitute_words(d, &self.called[..before.len()], &before).0
                });
                if value.defaulted && (value.text.is_empty() || default.as_deref() == Some(value.text.as_str())) {
                    taken.push(value.text.clone());
                    dropped = true;
                    changed = true;
                    continue;
                }
            }
            let rendered = self.render(*argument);
            taken.push(rendered.clone());
            let comments = found.map(|(ix, _)| ix).or(spread).map_or_else(Vec::new, |ix| self.values[ix].comments.line.clone());
            changed |= !comments.is_empty();
            ends.push(comments);
            let named = found.is_some_and(|(ix, already)| !already && self.values[ix].named);
            let plain = children(*argument).len() == 1 && spread.is_none();
            let by_name = arguments.iter().any(|a| a.contains(" = "));
            arguments.push(match new.map(|p| p.name.as_str()) {
                Some(name) if plain && (named || dropped || by_name) => {
                    changed = true;
                    format!("{name} = {rendered}")
                }
                _ => rendered,
            });
        }
        // As the pattern has it, with its line breaks.
        if !changed {
            return self.parts(node);
        }
        let mut out = self.render(callee);
        out.extend(parts.iter().filter(|p| p.kind() == "type_arguments").map(|p| &self.pattern[p.byte_range()]));
        let lambdas: Vec<String> = parts.iter().filter(|p| p.kind() == "annotated_lambda").map(|p| self.render(*p)).chain(trailing.map(|(ix, _)| self.values[ix].text.clone())).collect();
        if ends.iter().any(|lines| !lines.is_empty()) {
            // A line each, so that a `// …` ends nothing but its own.
            out.push_str("(\n");
            for (i, (argument, lines)) in arguments.iter().zip(&ends).enumerate() {
                out.push_str(&format!("{}    {argument}", self.indent));
                if i + 1 < arguments.len() {
                    out.push(',');
                }
                for line in lines {
                    out.push(' ');
                    out.push_str(line);
                }
                out.push('\n');
            }
            out.push_str(self.indent);
            out.push(')');
        } else if !arguments.is_empty() || lambdas.is_empty() {
            out.push('(');
            out.push_str(&arguments.join(", "));
            out.push(')');
        }
        for lambda in lambdas {
            out.push(' ');
            out.push_str(&lambda);
        }
        out
    }
}

/// The names a new local variable mustn't take: those written on their own
/// in the function around the use, and in the pattern.
struct Taken(Vec<String>);

impl Taken {
    fn around(node: Node, text: &str, pattern: &str, parameters: &[Parameter]) -> Taken {
        let scope = std::iter::successors(Some(node), |n| n.parent()).filter(|n| n.kind() == "function_declaration").last();
        let scope = scope.unwrap_or_else(|| std::iter::successors(Some(node), |n| n.parent()).last().unwrap_or(node));
        // The pattern's parameters are filled in, so free to be used.
        let mut names: Vec<String> = pattern.split(|c: char| !is_word_char(c)).filter(|word| !parameters.iter().any(|p| p.name == *word)).map(str::to_owned).collect();
        let mut stack = vec![scope];
        while let Some(node) = stack.pop() {
            // Not a member, a function called, nor the name of a named
            // argument.
            let label = node.parent().is_some_and(|p| p.kind() == "value_argument" && p.child(0) == Some(node) && p.child_count() > 2);
            let other = node.parent().is_some_and(|p| p.kind() == "navigation_suffix" || p.kind() == "call_expression" && p.child(0) == Some(node));
            if node.kind() == "simple_identifier" && !label && !other {
                names.push(text[node.byte_range()].to_owned());
            }
            stack.extend(children(node));
        }
        Taken(names)
    }

    /// `name`, numbered when it is taken, and taken from now on.
    fn free(&mut self, name: &str) -> String {
        let mut free = name.to_owned();
        let mut number = 0;
        while self.0.contains(&free) {
            number += 1;
            free = format!("{name}{number}");
        }
        self.0.push(free.clone());
        free
    }
}

/// The name for the value of `node`: what made it, else `t`.
fn value_name(node: Node, text: &str) -> String {
    let named = |n: Node| match n.kind() {
        "simple_identifier" => Some(text[n.byte_range()].to_owned()),
        "navigation_expression" => n.named_child(1).map(|suffix| text[suffix.byte_range()].trim_start_matches(['?', '.', ' ', '\n']).to_owned()),
        _ => None,
    };
    let name = match node.kind() {
        "call_expression" => node.child(0).and_then(named),
        _ => named(node),
    };
    crate::domain::name_suggestions::of_callee(name.as_deref().unwrap_or("t"))
}

/// The filled in pattern.
struct Rewritten {
    text: String,
    /// Where its name is.
    caret: usize,
    /// The statements that go before the use's.
    before: Vec<String>,
}

fn rewrite(index: &ProjectIndex, used: &Use, text: &str, parameters: &[Parameter], pattern: &str, entry: &FileEntry, symbol: &Symbol) -> Option<Rewritten> {
    let source = format!("val x = {pattern}\n");
    let tree = symbols::parse(Lang::Kotlin, &source)?;
    if tree.root_node().has_error() {
        return None;
    }
    let root = expression(tree.root_node())?;
    // With the `/* … */` after it.
    let receiver = used.receiver.map(|r| {
        let after = std::iter::successors(r.next_sibling(), Node::next_sibling).take_while(|n| n.kind() == "multiline_comment");
        &text[r.start_byte()..after.last().map_or(r.end_byte(), |n| n.end_byte())]
    });
    // The left of `a + b old c` needs brackets before a `.`.
    let bracketed = used.receiver.filter(|r| used.infix.is_some() && !atomic(*r)).and(receiver).map(|r| format!("({r})"));
    let dotted = |s: &str| s.split('.').all(|part| !part.is_empty() && part.chars().all(is_word_char));
    // A class by another name, whether a type or a constructor call.
    if used.ty || symbol.kind.is_type() && dotted(pattern) {
        if !dotted(pattern) || used.receiver.is_some() {
            return None;
        }
        let rest = match used.call {
            Some(call) => &text[call.child(0).map_or(call.end_byte(), |c| c.end_byte())..call.end_byte()],
            None => &text[used.node.child(0).map_or(used.node.end_byte(), |c| c.end_byte())..used.node.end_byte()],
        };
        // `Old<A, B>` to a class with another number of type parameters:
        // they are left to be inferred, which only a call can.
        let rest = match rest.strip_prefix('<').and_then(|_| closing_angle(rest)) {
            Some(close) => {
                let given = split(&rest[1..close]).len();
                match type_parameters_of(index, pattern.rsplit('.').next().unwrap_or(pattern)) {
                    Some(count) if count == given => rest.to_owned(),
                    Some(count) if count == 0 || used.call.is_some() => rest[close + 1..].to_owned(),
                    None => rest.to_owned(),
                    _ => return None,
                }
            }
            None => rest.to_owned(),
        };
        return Some(Rewritten { text: format!("{pattern}{rest}"), caret: 0, before: Vec::new() });
    }
    // `::old`: the new name, when the pattern only passes on to it.
    if used.reference {
        let name = match root.kind() {
            "simple_identifier" => root,
            "call_expression" if root.child(1).is_some_and(|c| &source[c.byte_range()] == "()") => root.child(0).filter(|c| c.kind() == "simple_identifier")?,
            _ => return None,
        };
        return Some(Rewritten { text: source[name.byte_range()].to_owned(), caret: 0, before: Vec::new() });
    }
    if used.written && !matches!(root.kind(), "simple_identifier" | "navigation_expression") {
        return None;
    }
    let values = match used.call.or(used.infix.map(|_| used.node)) {
        Some(call) => values(call, text, parameters)?,
        None => Vec::new(),
    };
    let dot = if used.safe { "?." } else { "." };
    let start = used.node.start_byte();
    let line = &text[text[..start].rfind('\n').map_or(0, |i| i + 1)..start];
    let indent = &line[..line.len() - line.trim_start().len()];
    let bare_receiver = bracketed.as_ref().and(receiver);
    let mut fill = Fill { pattern: &source, parameters, values, receiver: bracketed.as_deref().or(receiver), bare_receiver, first: vec![usize::MAX; parameters.len()], indent, dot, on_receiver: Vec::new(), outer: None, called: Vec::new() };
    // The first name of the pattern.
    let mut head = root;
    while let Some(first) = head.child(0) {
        head = first;
    }
    // How often the pattern names each parameter, and `this`.
    let mut counts = vec![0usize; parameters.len()];
    let (mut this, mut bare_this) = (0, false);
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(ix) = fill.parameter(node) {
            counts[ix] += 1;
            if node.kind() == "simple_identifier" {
                fill.first[ix] = fill.first[ix].min(node.start_byte());
            }
        } else if node.kind() == "simple_identifier" && receiver.is_some() {
            let parent = node.parent()?;
            let label = parent.kind() == "value_argument" && parent.child(0) == Some(node) && parent.child_count() > 2;
            if !label && !matches!(parent.kind(), "navigation_suffix" | "variable_declaration") && on_receiver(index, &source[node.byte_range()], node == head, entry, symbol) {
                fill.on_receiver.push(node.start_byte());
            }
        }
        if node.kind() == "this_expression" {
            this += 1;
            bare_this |= node.parent().is_none_or(|p| p.kind() != "navigation_expression");
        }
        stack.extend(children(node));
    }
    if used.receiver.is_none() && bare_this {
        // Which receiver is meant isn't told by `this`.
        return None;
    }
    // `a?.old()` that isn't simply `a?.new()`.
    let safe_let = used.safe && (this > 0 || fill.on_receiver != [head.start_byte()]);
    if safe_let && used.written {
        return None;
    }
    let mut taken = Taken::around(used.node, text, &source, parameters);
    let mut before: Vec<String> = Vec::new();
    // What `a?.let { … }` calls the receiver, when not `it`.
    let mut lambda_name = None;
    let receiver_name;
    if let Some(node) = used.receiver {
        let uses = this + fill.on_receiver.len();
        let written = receiver.unwrap_or_default();
        if safe_let {
            let it = |s: &str| word_starts(s, "it").next().is_some();
            let name = if it(&source) || it(written) || fill.values.iter().any(|v| it(&v.text)) { taken.free(&value_name(node, text)) } else { "it".to_owned() };
            lambda_name = Some(name.clone());
            receiver_name = name;
            fill.receiver = Some(&receiver_name);
            fill.bare_receiver = None;
            fill.dot = ".";
        } else if uses != 1 && !pure(node) {
            // Run once, as before the rewrite.
            if uses == 0 {
                before.push(written.to_owned());
            } else {
                receiver_name = taken.free(&value_name(node, text));
                before.push(format!("val {receiver_name} = {written}"));
                fill.receiver = Some(&receiver_name);
                fill.bare_receiver = None;
            }
        }
    }
    // The same for the arguments, in the order the use evaluates them.
    let mut arguments: Vec<(usize, String)> = Vec::new();
    for ((value, count), parameter) in fill.values.iter_mut().zip(&counts).zip(parameters) {
        if value.pure || *count == 1 {
            continue;
        }
        // Behind `?.` they only run when there is a receiver.
        if value.defaulted || parameter.vararg || used.safe {
            return None;
        }
        // Its comments go where it is evaluated.
        let comments = std::mem::take(&mut value.comments);
        let line: String = comments.line.iter().map(|c| format!(" {c}")).collect();
        let written = format!("{}{}{}{line}", comments.before, value.text, comments.after);
        if *count == 0 {
            arguments.push((value.at, written));
        } else {
            let name = taken.free(&parameter.name);
            arguments.push((value.at, format!("val {name} = {written}")));
            (value.text, value.pure, value.atomic) = (name, true, true);
        }
    }
    arguments.sort_by_key(|(at, _)| *at);
    before.extend(arguments.into_iter().map(|(_, statement)| statement));
    // The call whose arguments are the new function's.
    let call = (root.kind() == "call_expression").then_some(root);
    fill.outer = call.map(|c| c.id());
    let (parameters_of_new, infix) = call.and_then(|call| called(index, &source, call, entry, symbol)).unwrap_or_default();
    fill.called = parameters_of_new;
    // `a old b` stays `a new b` where the new function is `infix`.
    let kept = call.filter(|_| used.infix.is_some() && infix).and_then(|call| fill.infix(call));
    let mut filled = kept.as_ref().map_or_else(|| fill.render(root), |(filled, _)| filled.clone());
    // The pattern's own comment.
    filled.push_str(source[root.end_byte()..].trim_end());
    let mut caret = match kept {
        Some((_, name)) => name,
        None => fill.receiver.filter(|_| fill.on_receiver.contains(&head.start_byte())).map_or(0, |r| r.len() + fill.dot.len()),
    };
    if let (Some(name), Some(receiver)) = (lambda_name, receiver) {
        let parameter = if name == "it" { String::new() } else { format!("{name} -> ") };
        let open = format!("{receiver}?.let {{ {parameter}");
        caret += open.len();
        filled = format!("{open}{filled} }}");
    }
    Some(Rewritten { text: filled, caret, before })
}

/// Where the `>` of the `<` that `text` starts with is.
fn closing_angle(text: &str) -> Option<usize> {
    let (mut depth, mut before) = (0, ' ');
    for (i, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' if before != '-' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        before = c;
    }
    None
}

/// How many type parameters the project's class `name` has.
fn type_parameters_of(index: &ProjectIndex, name: &str) -> Option<usize> {
    index.symbols_named(name).filter(|(_, e, s)| e.lang == Lang::Kotlin && s.kind.is_type()).find_map(|(path, _, s)| {
        let text = index.read_text(path)?;
        let tree = symbols::parse(Lang::Kotlin, &text)?;
        let (node, _) = declaration(&tree, &text, s)?;
        let list = children(node).into_iter().find(|c| c.kind() == "type_parameters");
        Some(list.map_or(0, |list| children(list).iter().filter(|c| c.kind() == "type_parameter").count()))
    })
}

/// The parameters of the function that the pattern's call means, and
/// whether it is `infix`.
fn called(index: &ProjectIndex, source: &str, call: Node, entry: &FileEntry, symbol: &Symbol) -> Option<(Vec<Parameter>, bool)> {
    let callee = call.child(0)?;
    let name = match callee.kind() {
        "navigation_expression" => &source[callee.child(1)?.byte_range()].trim_start_matches(['?', '.']),
        _ => &source[callee.byte_range()],
    };
    let passed = children(call.child(1)?).into_iter().filter(|c| c.kind() == "value_arguments").flat_map(|c| children(c)).filter(|c| c.kind() == "value_argument").count();
    let mut found = index.symbols_named(name).filter(|(_, e, s)| e.lang == entry.lang && s.kind.is_callable() && s.container == symbol.container && !s.deprecated);
    found.find_map(|(path, _, s)| {
        let text = index.read_text(path)?;
        let tree = symbols::parse(Lang::Kotlin, &text)?;
        let (node, modifiers) = declaration(&tree, &text, s)?;
        let infix = word_starts(modifiers, "infix").next().is_some();
        parameters(node, &text).filter(|p| p.len() >= passed).map(|p| (p, infix))
    })
}

/// Whether `name`, unqualified in a pattern, means something of what the
/// deprecated declaration is on; `first` is the pattern's first name, the
/// only one taken for that when nothing is known of it.
fn on_receiver(index: &ProjectIndex, name: &str, first: bool, entry: &FileEntry, symbol: &Symbol) -> bool {
    let extended = |s: &Symbol| s.supers.iter().find_map(|x| x.strip_prefix(symbols::EXTENDS)).map(str::to_owned);
    let class = extended(symbol).or_else(|| symbol.container.clone());
    // A top-level function is on nothing.
    let Some(class) = class else { return false };
    let class = class.rsplit('.').next().unwrap_or_default();
    let mut named = index.symbols_named(name).filter(|(_, e, _)| matches!(e.lang, Lang::Kotlin | Lang::Java) || e.lang == entry.lang).peekable();
    if named.peek().is_none() {
        // Unknown, as the standard library's can be: a member or extension
        // unless it is a type or a package.
        return first && name.starts_with(|c: char| c.is_lowercase()) && !matches!(name, "kotlin" | "java" | "javax" | "android" | "androidx" | "com" | "org");
    }
    named.any(|(_, _, s)| {
        let member = s.container.as_deref().is_some_and(|c| c.rsplit('.').next() == Some(class)) && symbol.kind != SymbolKind::Constructor;
        s.kind == SymbolKind::EnumMember && member || !s.kind.is_type() && (member || extended(s).is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    const OLD: &str = "package a\n\nclass Box {\n    var next: Box? = null\n    fun size(a: Int = 0, b: Int = 0) = 0\n    @Deprecated(\"\", ReplaceWith(\"size(b, a)\"))\n    fun measure(a: Int = 0, b: Int = 0) = 0\n\n    fun get(): Int = 0\n    @Deprecated(\"\", ReplaceWith(\"wrap(get())\"))\n    fun wrapped() = 0\n    fun wrap(x: Int) = x\n\n    @Deprecated(\"\", ReplaceWith(\"both(x, x)\"))\n    fun twice(x: Int) = 0\n    fun both(x: Int, y: Int) = 0\n}\n\n@Deprecated(\"\", ReplaceWith(\"sum(*values)\", \"a.math.sum\"))\nfun total(vararg values: Int) = 0\n\nfun make() = Box()\n\n@Deprecated(\"\", ReplaceWith(\"Box\"))\nclass Crate<T>\n";

    /// The line `line` with the caret at `|`, after the fix.
    fn fixed(line: &str) -> Option<String> {
        fixed_in(OLD, line)
    }

    fn fixed_in(declared: &str, line: &str) -> Option<String> {
        let caret = line.find('|').unwrap();
        let body = format!("package a\n\nfun use(box: Box, other: Box?, n: Int) {{\n    {}\n}}\n", line.replace('|', ""));
        let at = body.find("    ").unwrap() + 4 + caret;
        // A directory per line: the tests run side by side.
        let folder = format!("repl{}", line.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into())));
        let (old, using) = (format!("{folder}/Old.kt"), format!("{folder}/Use.kt"));
        let (dir, index) = project(&[(&old, declared), (&using, &body)]);
        let found = replace_with(&index, &using, &body, at);
        std::fs::remove_dir_all(&dir).ok();
        let found = found?;
        let mut out = body.clone();
        out.replace_range(found.range, &found.text);
        let lines: Vec<&str> = out.lines().skip(3).map(str::trim).take_while(|line| *line != "}").collect();
        Some(lines.join("; "))
    }

    #[test]
    fn replaces_calls_as_the_annotation_says() {
        let of = |line: &str| fixed(line).unwrap_or_default();
        assert_eq!(of("box.meas|ure(1, 2)"), "box.size(2, 1)");
        assert_eq!(of("other?.meas|ure(b = 2, a = 1)"), "other?.size(a = 2, b = 1)");
        // What the call left to the defaults is left to the new ones.
        assert_eq!(of("box.meas|ure()"), "box.size()");
        // Each member of the pattern goes on the receiver.
        assert_eq!(of("box.wrap|ped()"), "box.wrap(box.get())");
        assert_eq!(of("box.twi|ce(n)"), "box.both(n, n)");
        assert_eq!(of("tot|al(1, n)"), "sum(1, n)");
        assert_eq!(of("val c = Cra|te<Int>()"), "val c = Box()");
    }

    #[test]
    fn replaces_every_use_in_the_project() {
        let old = "package a\n\n@Deprecated(\"\", ReplaceWith(\"fresh(x)\", \"b.fresh\"))\nfun stale(x: Int) = x\n";
        let first = "package c\n\nimport a.stale\n\nfun one() = stale(stale(1))\n";
        let second = "package a\n\n// stale(0) stays\nfun two(n: Int) = stale(n) + other.stale(n)\n";
        let (dir, index) = project(&[("every/Old.kt", old), ("every/First.kt", first), ("every/Second.kt", second), ("every/New.kt", "package b\n\nfun fresh(x: Int) = x\n")]);
        let found = replace_with(&index, "every/First.kt", first, first.find("stale(stale").unwrap()).unwrap();
        assert_eq!(found.signature, "stale(Int)");
        let files = [("every/First.kt".to_owned(), first.to_owned()), ("every/Second.kt".to_owned(), second.to_owned()), ("every/Old.kt".to_owned(), old.to_owned())];
        let changed = replace_everywhere(&index, &files, &found);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            changed,
            [
                ("every/First.kt".to_owned(), "package c\n\nimport b.fresh\n\nfun one() = fresh(fresh(1))\n".to_owned()),
                ("every/Second.kt".to_owned(), "package a\n\nimport b.fresh\n\n// stale(0) stays\nfun two(n: Int) = fresh(n) + other.stale(n)\n".to_owned()),
            ]
        );
    }

    #[test]
    fn puts_what_would_run_twice_in_a_variable() {
        let of = |line: &str| fixed(line).unwrap_or_default();
        assert_eq!(of("box.twi|ce(box.get())"), "val x = box.get(); box.both(x, x)");
        assert_eq!(of("make().wrap|ped()"), "val make = make(); make.wrap(make.get())");
        assert_eq!(of("val x = box.twi|ce(box.get())"), "val x1 = box.get(); val x = box.both(x1, x1)");
        assert_eq!(of("println(box.twi|ce(box.get()))"), "val x = box.get(); println(box.both(x, x))");
        assert_eq!(of("return box.twi|ce(box.get()).toString()"), "val x = box.get(); return box.both(x, x).toString()");
    }

    #[test]
    fn wraps_a_safe_call_in_let() {
        let of = |line: &str| fixed(line).unwrap_or_default();
        assert_eq!(of("other?.wrap|ped()"), "other?.let { it.wrap(it.get()) }");
        // `it` is taken where the receiver reads it.
        assert_eq!(of("box.also { it.next?.wrap|ped() }"), "box.also { it.next?.let { next -> next.wrap(next.get()) } }");
        // The argument only runs when there is a receiver.
        assert_eq!(fixed("other?.twi|ce(box.get())"), None);
    }

    #[test]
    fn replaces_infix_calls() {
        let old = "package a\n\nclass Box {\n    @Deprecated(\"\", ReplaceWith(\"add(n)\"))\n    infix fun plus(n: Int) = n\n    infix fun add(n: Int) = n\n    @Deprecated(\"\", ReplaceWith(\"take(n)\"))\n    infix fun grab(n: Int) = n\n    fun take(n: Int) = n\n    @Deprecated(\"\", ReplaceWith(\"put(n, this)\"))\n    infix fun give(n: Int) = n\n}\n\nfun put(n: Int, to: Box) = n\n";
        let of = |line: &str| fixed_in(old, line).unwrap_or_default();
        assert_eq!(of("box pl|us 2"), "box add 2");
        assert_eq!(of("box pl|us (n + 1)"), "box add (n + 1)");
        assert_eq!(of("box gr|ab 2"), "box.take(2)");
        assert_eq!(of("box gi|ve n + 1"), "put(n + 1, box)");
        assert_eq!(of("box gr|ab /* b */ 2"), "box.take(/* b */ 2)");
        assert_eq!(of("box pl|us /* c */ 2"), "box add /* c */ 2");
    }

    #[test]
    fn replaces_a_class_in_a_typealias() {
        let line = "typealias Alias = Cra|te<Int>";
        assert_eq!(fixed(line).as_deref(), Some("typealias Alias = Box"));
    }

    #[test]
    fn keeps_the_comments() {
        let of = |line: &str| fixed(line).unwrap_or_default();
        assert_eq!(of("box/*r*/.meas|ure(1/*a*/, /* b */ 2)"), "box/*r*/.size(/* b */ 2, 1/*a*/)");
        assert_eq!(of("box.twi|ce(n /* once */)"), "box.both(n /* once */, n)");
        assert_eq!(of("box.twi|ce(box.get()/* c */)"), "val x = box.get()/* c */; box.both(x, x)");
        // A `// …` ends its argument's line.
        assert_eq!(of("box.meas|ure(\n        1, // one\n        2 // two\n    )"), "box.size(; 2, // two; 1 // one; )");
        // What has no argument left to go with goes in front.
        assert_eq!(of("box.wrap|ped(/* none */)"), "/* none */box.wrap(box.get())");
        assert_eq!(of("box.wrap|ped( // none\n    )"), "// none; box.wrap(box.get())");
    }

    #[test]
    fn leaves_what_would_run_twice_or_is_not_deprecated() {
        // Nothing can go before it without changing what runs first.
        assert_eq!(fixed("n + box.twi|ce(box.get())"), None);
        assert_eq!(fixed("if (n > 0) box.twi|ce(box.get())"), None);
        assert_eq!(fixed("run(); box.twi|ce(box.get())"), None);
        assert_eq!(fixed("box.si|ze()"), None);
    }
}
