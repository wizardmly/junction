//! Alt+Enter › Create function / member function / extension function
//! from a Kotlin call nothing resolves, as the Kotlin plugin's
//! `createFromUsage` does: parameter names and types from the arguments,
//! the return type from how the value is used, and the function placed
//! after the caller's declaration (`private` inside a class), in the
//! receiver's class, or as an extension when its source isn't the
//! project's.

use std::ops::Range;
use std::path::PathBuf;

use tree_sitter::Node;

use super::lang::Lang;
use super::store::ProjectIndex;
use super::symbols::{self, SymbolKind};
use super::{kotlin_signature as signature, kotlin_types};
use crate::domain::create_function as cf;
use crate::domain::imports::{self, ImportStyle};

/// One Alt+Enter item and its edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromUsage {
    /// `Create function 'load'`, `Create local variable 'count'`.
    pub title: String,
    /// The file the declaration goes into, relative to the root.
    pub path: String,
    /// Replaced in that file.
    pub range: Range<usize>,
    pub replacement: String,
    /// What to select within `replacement`.
    pub selection: Range<usize>,
    /// Classes the declaration names that the file must import.
    pub imports: Vec<String>,
    /// The class of another file it goes into, to place it again in the
    /// file's text as it is when applied.
    pub(super) into: Option<IntoClass>,
    /// `path` is a file to make, with `replacement` as its text.
    pub new_file: bool,
}

/// A class of another file, and what is written into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct IntoClass {
    pub(super) class: String,
    pub(super) line: u32,
    pub(super) companion: bool,
    pub(super) declared: Declared,
}

/// What a class gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Declared {
    Function(Signature),
    /// `val count: Int`, and what of it to select.
    Property(String, String),
    /// An enum class's entry, by name.
    EnumConstant(String),
}

impl FromUsage {
    /// The item for `source`, the target file's text now: it may have
    /// changed since the list was shown (unsaved edits saved). None when
    /// the class is no longer there; unchanged for the file of the call.
    pub fn placed_in(&self, source: &str) -> Option<FromUsage> {
        let Some(into) = self.into.as_ref() else { return Some(self.clone()) };
        let (range, replacement) = into_class(source, into)?;
        let selection = selected(&replacement, into.declared.selected())?;
        Some(FromUsage { range, replacement, selection, ..self.clone() })
    }
}

impl Declared {
    fn selected(&self) -> &str {
        match self {
            Declared::Function(_) => cf::BODY,
            Declared::Property(_, selected) | Declared::EnumConstant(selected) => selected,
        }
    }
}

/// The new function's signature, wherever it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Signature {
    name: String,
    parameters: Vec<(String, String)>,
    returns: Option<String>,
}

impl Signature {
    fn types(&self) -> impl Iterator<Item = &String> {
        self.parameters.iter().map(|(_, t)| t).chain(&self.returns)
    }
}

/// The call whose name is at `offset`: the name, its `call_expression`,
/// and what it is called on.
struct Call<'t> {
    name: String,
    start: usize,
    node: Node<'t>,
    receiver: Option<Node<'t>>,
}

fn call_at<'t>(root: Node<'t>, text: &str, offset: usize) -> Option<Call<'t>> {
    let call = crate::domain::import_function::call_at(text, offset)?;
    let name = root.descendant_for_byte_range(call.start, call.start + call.name.len()).filter(|n| n.kind() == "simple_identifier")?;
    let parent = name.parent()?;
    let (node, receiver) = match parent.kind() {
        "call_expression" if parent.child(0) == Some(name) => (parent, None),
        "navigation_suffix" => {
            let navigation = parent.parent()?;
            let node = navigation.parent().filter(|n| n.kind() == "call_expression" && n.child(0) == Some(navigation))?;
            (node, Some(navigation.child(0)?))
        }
        _ => return None,
    };
    Some(Call { name: call.name, start: call.start, node, receiver })
}

pub(super) fn child<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).find(|c| c.kind() == kind)
}

fn is_type_node(node: Node) -> bool {
    matches!(node.kind(), "user_type" | "nullable_type" | "function_type" | "parenthesized_type")
}

/// The type written on a function or variable declaration, after its
/// parameters or name.
fn written_type<'t>(node: Node<'t>, after: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    let mut seen = false;
    for c in node.children(&mut cursor) {
        if c.kind() == after {
            seen = true;
        } else if seen && is_type_node(c) {
            return Some(c);
        }
    }
    None
}

/// The arguments written between a call's parentheses, then a trailing
/// lambda: the name written, the range and whether it trails.
pub(super) fn arguments(call: Node, text: &str) -> Vec<(Option<String>, Range<usize>)> {
    let Some(suffix) = child(call, "call_suffix") else { return Vec::new() };
    let mut out = match child(suffix, "value_arguments") {
        Some(a) if a.end_byte() > a.start_byte() + 1 => signature::arguments(text, a.start_byte() + 1..a.end_byte() - 1),
        _ => Vec::new(),
    };
    if let Some(lambda) = child(suffix, "annotated_lambda") {
        out.push((None, lambda.byte_range()));
    }
    out
}

pub(super) struct Types<'a> {
    pub(super) index: &'a ProjectIndex,
    pub(super) text: &'a str,
    pub(super) imports: Vec<String>,
}

impl Types<'_> {
    /// The type of the expression at `range`, `Any` when it can't be told.
    pub(super) fn of(&mut self, range: Range<usize>) -> String {
        let value = &self.text[range.clone()];
        if value == "null" {
            return "Any?".to_owned();
        }
        if let Some(typed) = kotlin_types::type_of(self.index, self.text, range.clone()) {
            self.imports.extend(typed.imports);
            return typed.ty;
        }
        if value.starts_with('{') && value.ends_with('}') {
            return self.lambda(range);
        }
        "Any".to_owned()
    }

    /// `(Int) -> Unit` of `{ a: Int -> … }`.
    fn lambda(&mut self, range: Range<usize>) -> String {
        let inner = &self.text[range.start + 1..range.end - 1];
        let parameters = inner.split_once("->").map_or("", |(p, _)| p);
        let types: Vec<String> = signature::split(parameters)
            .into_iter()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| p.split_once(':').map_or("Any", |(_, t)| t.trim()).to_owned())
            .collect();
        format!("({}) -> Unit", types.join(", "))
    }

    /// The type the value of `node` is expected to have; None for a
    /// statement whose value goes unused.
    pub(super) fn expected(&mut self, node: Node) -> Option<String> {
        let text = self.text;
        let parent = node.parent()?;
        let any = || Some("Any".to_owned());
        let boolean = || Some("Boolean".to_owned());
        match parent.kind() {
            "parenthesized_expression" => self.expected(parent),
            "statements" | "control_structure_body" | "source_file" => None,
            "property_declaration" => child(parent, "variable_declaration").and_then(|v| written_type(v, "simple_identifier")).map_or_else(any, |t| Some(text[t.byte_range()].to_owned())),
            "assignment" => {
                let target = parent.child(0)?;
                let ty = kotlin_types::type_of(self.index, text, target.byte_range());
                ty.map_or_else(any, |t| {
                    self.imports.extend(t.imports);
                    Some(t.ty)
                })
            }
            "jump_expression" if text[parent.byte_range()].starts_with("return") => {
                let mut up = parent;
                while up.kind() != "function_declaration" {
                    up = up.parent()?;
                }
                written_type(up, "function_value_parameters").map(|t| text[t.byte_range()].to_owned()).filter(|t| t != "Unit")
            }
            "function_body" => parent.parent().and_then(|f| written_type(f, "function_value_parameters")).map_or_else(any, |t| Some(text[t.byte_range()].to_owned()).filter(|t| t != "Unit")),
            "interpolated_expression" => Some("String".to_owned()),
            "prefix_expression" if text[parent.byte_range()].starts_with('!') => boolean(),
            "conjunction_expression" | "disjunction_expression" => boolean(),
            "if_expression" | "while_statement" | "do_while_statement" if parent.child_by_field_name("condition") == Some(node) || text[parent.start_byte()..node.start_byte()].trim_end().ends_with('(') => boolean(),
            "value_argument" => self.parameter_of(parent).map_or_else(any, Some),
            _ => any(),
        }
    }

    /// The declared type of the parameter `argument` is passed to, when the
    /// callee's declarations agree.
    fn parameter_of(&mut self, argument: Node) -> Option<String> {
        let list = argument.parent().filter(|n| n.kind() == "value_arguments")?;
        let call = list.parent()?.parent().filter(|n| n.kind() == "call_expression")?;
        let callee = call.child(0)?;
        let name = match callee.kind() {
            "simple_identifier" => &self.text[callee.byte_range()],
            "navigation_expression" => {
                let suffix = child(callee, "navigation_suffix")?;
                self.text[suffix.byte_range()].trim_start_matches(['.', '?'])
            }
            _ => return None,
        };
        let written = signature::arguments(self.text, list.start_byte() + 1..list.end_byte() - 1);
        let at = written.iter().position(|(_, r)| argument.start_byte() <= r.start && r.end <= argument.end_byte())?;
        let mut found: Vec<String> = Vec::new();
        for (file, entry, s) in self.index.symbols_named(name).take(16) {
            if entry.lang != Lang::Kotlin || !matches!(s.kind, SymbolKind::Function | SymbolKind::Method | SymbolKind::Class) {
                continue;
            }
            let Some(source) = read(self.index, file) else { continue };
            let line = source.split_inclusive('\n').take(s.line as usize).map(str::len).sum::<usize>();
            let at_name = source[line..].find(name).map_or(line, |i| line + i);
            for parameters in crate::domain::parameter_info::declaration_parameters(&source, at_name) {
                let parameter = match &written[at].0 {
                    Some(named) => parameters.iter().find(|p| crate::domain::parameter_info::parameter_name(p) == named),
                    None => parameters.get(at),
                };
                let Some(ty) = parameter.and_then(|p| p.split_once(':')).map(|(_, t)| t.split('=').next().unwrap_or(t).trim().to_owned()) else { continue };
                // A type parameter of the callee says nothing here.
                let generic = ty.trim_end_matches('?').len() <= 2;
                if !generic && !found.contains(&ty) {
                    self.imports.extend(kotlin_types::imports(self.index, ImportStyle::Kotlin, self.text, &ty));
                    found.push(ty);
                }
            }
        }
        (found.len() == 1).then(|| found.remove(0))
    }
}

pub(super) fn read(index: &ProjectIndex, file: &str) -> Option<String> {
    let full = if ProjectIndex::is_external(file) { PathBuf::from(file) } else { index.root.join(file) };
    std::fs::read_to_string(full).ok()
}

/// Whether the plain `name` at `start` (the node `node`) of the file at
/// `path` resolves.
pub(super) fn resolves(index: &ProjectIndex, path: &str, text: &str, name: &str, start: usize, node: Node) -> bool {
    let own = symbols::extract(Lang::Kotlin, text);
    if own.iter().any(|s| s.name == name) || super::locals::visible(Lang::Kotlin, text, start).iter().any(|v| v.name == name) {
        return true;
    }
    let header = imports::header(text);
    if header.imports.iter().any(|(n, _)| n == name) {
        return true;
    }
    if !receivers_known(index, text, start) || !lambdas_known(index, text, node) || is_from_proto(index, name) {
        return true;
    }
    let types = super::implicit_receivers::classes(index, Lang::Kotlin, text, start);
    let types: Vec<&str> = types.iter().map(|t| t.rsplit('.').next().unwrap_or(t)).collect();
    let in_lambda = std::iter::successors(Some(node), |n| n.parent()).any(|n| n.kind() == "lambda_literal");
    let imported: Vec<String> = header.imports.iter().map(|(_, q)| q.clone()).chain(header.wildcards.iter().map(|w| format!("{w}.*"))).collect();
    let implicit = imports::implicit_packages(ImportStyle::Kotlin);
    let package = (!header.package.is_empty()).then_some(header.package.as_str());
    index.symbols_named(name).any(|(file, entry, s)| {
        if s.kind.is_type() {
            return true;
        }
        if !matches!(s.kind, SymbolKind::Function | SymbolKind::Method | SymbolKind::Property | SymbolKind::Field) {
            return false;
        }
        match s.container.as_deref().and_then(|c| c.rsplit(['.', ':']).next()) {
            // A member of a receiver here; inside a lambda its receiver
            // may be any of them.
            Some(owner) => types.contains(&owner) || in_lambda && s.kind != SymbolKind::Field,
            None if file == path => true,
            None => {
                let Some(source) = read(index, file).filter(|_| entry.lang == Lang::Kotlin) else { return false };
                let pkg = imports::header(&source).package;
                pkg.is_empty() && package.is_none() || imports::is_callable_visible(&format!("{pkg}.{name}"), package, &imported, &implicit)
            }
        }
    })
}

/// The declaration `node` is in that a new function follows: a member of
/// a class (or anonymous object) body, else a top-level one. Says whether
/// it is in a class.
pub(super) fn enclosing_declaration(node: Node) -> (Node, bool) {
    let mut at = node;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            "source_file" => return (at, false),
            "class_body" | "enum_class_body" => return (at, true),
            // `object : Listener { … }` parses as a call with a lambda.
            "statements" if parent.parent().filter(|l| l.kind() == "lambda_literal").and_then(|l| l.parent()).and_then(|a| a.parent()).and_then(|s| s.parent()).and_then(|c| c.child(0)).is_some_and(|f| f.kind() == "object_literal") => return (at, true),
            _ => at = parent,
        }
    }
    (at, false)
}

pub(super) fn line_indent(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// The edit writing the function after the caller's declaration.
fn after_caller(text: &str, call: &Call, signature: &Signature, receiver: Option<&str>) -> (Range<usize>, String, bool) {
    let (mut declaration, in_class) = enclosing_declaration(call.node);
    // An extension goes to the top level.
    if receiver.is_some() {
        while let Some(parent) = declaration.parent().filter(|p| p.kind() != "source_file") {
            declaration = parent;
        }
    }
    let in_class = in_class && receiver.is_none();
    let unit = crate::domain::surround::indent_unit(text);
    let indent = line_indent(text, declaration.start_byte());
    let function = cf::declaration(&cf::Declaration { private: in_class || receiver.is_some(), receiver, name: &signature.name, parameters: &signature.parameters, returns: signature.returns.as_deref() }, indent, &unit);
    // After a trailing comment on the declaration's last line.
    let end = declaration.end_byte();
    let rest = text[end..].lines().next().unwrap_or("");
    let at = if rest.trim_start().starts_with("//") { end + rest.len() } else { end };
    (at..at, format!("\n\n{indent}{function}"), in_class)
}

/// The edit writing into the body of the class, or of its companion
/// object: a function at its end, a property after the last one (else
/// first).
pub(super) fn into_class(source: &str, into: &IntoClass) -> Option<(Range<usize>, String)> {
    let IntoClass { class: name, line, companion, declared } = into;
    let (line, companion) = (*line, *companion);
    let tree = symbols::parse(Lang::Kotlin, source)?;
    // The one of that name nearest the line it was indexed at.
    let mut stack = vec![tree.root_node()];
    let mut class: Option<(usize, Node)> = None;
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "class_declaration" | "object_declaration")
            && let Some(n) = child(node, "type_identifier").filter(|n| &source[n.byte_range()] == name)
        {
            let away = n.start_position().row.abs_diff(line as usize);
            if class.is_none_or(|(best, _)| away < best) {
                class = Some((away, node));
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    let (_, class) = class?;
    let unit = crate::domain::surround::indent_unit(source);
    let indent = line_indent(source, class.start_byte()).to_owned();
    let body = child(class, "class_body").or_else(|| child(class, "enum_class_body"));
    let companion_object = body.and_then(|b| child(b, "companion_object"));
    // Where to write, the indentation there, and what surrounds the declaration.
    let (body, indent, wrap) = match companion_object.filter(|_| companion) {
        Some(c) => (child(c, "class_body"), line_indent(source, c.start_byte()).to_owned(), false),
        None if companion => (body, indent, true),
        None => (body, indent, false),
    };
    let inner = format!("{indent}{unit}");
    let member = if wrap { format!("{inner}{unit}") } else { inner.clone() };
    let written = match declared {
        Declared::Function(s) => cf::declaration(&cf::Declaration { private: false, receiver: None, name: &s.name, parameters: &s.parameters, returns: s.returns.as_deref() }, &member, &unit),
        Declared::Property(text, _) => text.clone(),
        Declared::EnumConstant(name) => return body.and_then(|body| enum_constant(source, body, name, &inner, &indent)),
    };
    let block = if wrap { format!("{inner}companion object {{\n{member}{written}\n{inner}}}") } else { format!("{inner}{written}") };
    let Some(body) = body else {
        // `class Repo` or `companion object` without a body.
        let owner = companion_object.filter(|_| companion).unwrap_or(class);
        let at = owner.end_byte();
        return Some((at..at, format!(" {{\n{block}\n{indent}}}")));
    };
    // A property goes with the others.
    if matches!(declared, Declared::Property(..)) && !wrap && body.kind() == "class_body" {
        let mut cursor = body.walk();
        let members: Vec<Node> = body.named_children(&mut cursor).filter(|c| !c.kind().ends_with("comment")).collect();
        let last = members.iter().rposition(|c| c.kind() == "property_declaration");
        // Its getter and setter are its siblings.
        let last = last.map(|i| members[i + 1..].iter().take_while(|c| matches!(c.kind(), "getter" | "setter")).last().copied().unwrap_or(members[i]));
        if let Some(last) = last {
            let end = last.end_byte();
            let rest = source[end..].lines().next().unwrap_or("");
            let at = if rest.trim_start().starts_with("//") { end + rest.len() } else { end };
            return Some((at..at, format!("\n{block}")));
        }
        if let Some(first) = members.first() {
            let at = body.start_byte() + 1;
            let gap = if source[at..first.start_byte()].contains('\n') { "" } else { "\n" };
            return Some((at..at, format!("\n{block}\n{gap}")));
        }
    }
    let close = body.end_byte().checked_sub(1).filter(|c| source[*c..].starts_with('}'))?;
    let end = source[..close].trim_end().len();
    let empty = source[..end].ends_with('{');
    // Enum entries are closed by a `;` before members.
    let mut semicolon = "";
    if body.kind() == "enum_class_body" {
        let mut cursor = body.walk();
        let last = body.children(&mut cursor).filter(|c| c.kind() == "enum_entry").last();
        let after = last.map_or(body.start_byte() + 1, |e| e.end_byte());
        if !source[after..close].contains(';') {
            semicolon = ";";
        }
    }
    let gap = if empty && semicolon.is_empty() { "\n" } else { "\n\n" };
    let semicolon = if semicolon.is_empty() {
        String::new()
    } else if source[..end].ends_with(',') || empty {
        format!("\n{inner};")
    } else {
        ";".to_owned()
    };
    Some((end..close, format!("{semicolon}{gap}{block}\n{indent}")))
}

/// `name` after the last entry of an enum class body, as the others are
/// written.
fn enum_constant(source: &str, body: Node, name: &str, inner: &str, indent: &str) -> Option<(Range<usize>, String)> {
    let mut cursor = body.walk();
    let entries: Vec<Node> = body.children(&mut cursor).filter(|c| c.kind() == "enum_entry").collect();
    let Some(last) = entries.last() else {
        let at = body.start_byte() + 1;
        let close = if source[at..].trim_start().starts_with('}') { format!("\n{indent}") } else { String::new() };
        return Some((at..at, format!("\n{inner}{name}{close}")));
    };
    // Entries with arguments get as many.
    let arguments = child(*last, "value_arguments").map(|a| signature::arguments(source, a.start_byte() + 1..a.end_byte() - 1).len());
    let name = match arguments {
        Some(n) => format!("{name}({})", vec!["TODO()"; n].join(", ")),
        None => name.to_owned(),
    };
    let at = last.end_byte();
    let each_on_a_line = source[body.start_byte()..last.start_byte()].contains('\n');
    let own_indent = line_indent(source, last.start_byte());
    let rest = &source[at..];
    let comma = rest.trim_start().starts_with(',');
    Some(match (comma, each_on_a_line) {
        // A trailing comma stays trailing.
        (true, _) => {
            let after = at + rest.find(',')? + 1;
            (after..after, format!("\n{own_indent}{name},"))
        }
        (false, true) => (at..at, format!(",\n{own_indent}{name}")),
        (false, false) => (at..at, format!(", {name}")),
    })
}

pub(super) fn selected(replacement: &str, what: &str) -> Option<Range<usize>> {
    replacement.rfind(what).map(|start| start..start + what.len())
}

pub(super) fn item(title: String, path: &str, range: Range<usize>, replacement: String, select: &str, imports: Vec<String>) -> Option<FromUsage> {
    let selection = selected(&replacement, select)?;
    Some(FromUsage { title, path: path.to_owned(), range, replacement, selection, imports, into: None, new_file: false })
}

/// The imports `types` need in the file `target`, which is not the
/// caller's: the ones the caller has for the names, and the rest by name.
pub(super) fn imports_for<'a>(index: &ProjectIndex, caller: &str, target: &str, types: impl Iterator<Item = &'a String>) -> Vec<String> {
    let header = imports::header(caller);
    let mut out: Vec<String> = Vec::new();
    for ty in types {
        let words = ty.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').filter(|w| w.starts_with(char::is_uppercase));
        for word in words {
            if let Some((_, q)) = header.imports.iter().find(|(n, _)| n == word) {
                out.push(q.clone());
            }
        }
        out.extend(kotlin_types::imports(index, ImportStyle::Kotlin, target, ty));
    }
    out.sort();
    out.dedup_by(|a, b| a.rsplit('.').next() == b.rsplit('.').next());
    out
}

/// The items for the call at `offset` of the Kotlin file at `path`.
pub fn candidates(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Vec<FromUsage> {
    found(index, path, text, offset).unwrap_or_default()
}

fn found(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Option<Vec<FromUsage>> {
    // Cheap: most carets aren't on a call.
    crate::domain::import_function::call_at(text, offset)?;
    let tree = symbols::parse(Lang::Kotlin, text)?;
    let call = call_at(tree.root_node(), text, offset)?;
    if cf::is_well_known(&call.name) {
        return None;
    }

    let on = match call.receiver {
        Some(on) => Some(receiver(index, text, call.start, on)?),
        None => None,
    };
    let own_class = matches!(on, Some(Receiver::This));
    // It must not resolve.
    let (receiver, by_name) = match on {
        None | Some(Receiver::This) => {
            if resolves(index, path, text, &call.name, call.start, call.node) {
                return None;
            }
            (None, false)
        }
        Some(Receiver::Class(ty)) if receivers_known(index, text, call.start) => (Some(ty), true),
        Some(Receiver::Class(_)) => return None,
        Some(Receiver::Value(ty)) => (Some(ty), false),
    };
    if let Some(ty) = &receiver
        && member_taken(index, path, text, &call.name, ty, by_name)
    {
        return None;
    }

    // The signature.
    let mut types = Types { index, text, imports: Vec::new() };
    let written = arguments(call.node, text);
    let argument_types: Vec<String> = written.iter().map(|(_, r)| types.of(r.clone())).collect();
    let arguments: Vec<(Option<&str>, &str, &str)> = written.iter().zip(&argument_types).map(|((name, r), ty)| (name.as_deref(), &text[r.clone()], ty.as_str())).collect();
    let names = cf::parameter_names(&arguments);
    let signature = Signature { name: call.name.clone(), parameters: names.into_iter().zip(argument_types).collect(), returns: types.expected(call.node).filter(|t| t != "Unit") };
    let mut needed = types.imports;
    needed.sort();
    needed.dedup();

    let name = &call.name;
    let mut out = Vec::new();
    let Some(ty) = receiver else {
        let (range, replacement, _) = after_caller(text, &call, &signature, None);
        let title = match own_class.then(|| class_around(call.node)).flatten() {
            Some(class) => format!("Create member function '{}.{name}'", &text[class.byte_range()]),
            None => format!("Create function '{name}'"),
        };
        out.extend(item(title, path, range, replacement, cf::BODY, needed));
        return Some(out);
    };

    let class = kotlin_types::class_name(&ty);
    let class = class.rsplit('.').next()?;
    let declared = project_class(index, text, class);
    if let Some((file, line, object)) = declared {
        let same = file == path;
        let source = if same { Some(text.to_owned()) } else { read(index, file) };
        if let Some(source) = source {
            let companion = by_name && !object;
            let into = IntoClass { class: class.to_owned(), line, companion, declared: Declared::Function(signature.clone()) };
            if let Some((range, replacement)) = into_class(&source, &into) {
                let companion = if companion { ".Companion" } else { "" };
                let imports = if same { needed.clone() } else { imports_for(index, text, &source, signature.types()) };
                let title = format!("Create member function '{class}{companion}.{name}'");
                out.extend(item(title, file, range, replacement, cf::BODY, imports).map(|c| FromUsage { into: (!same).then_some(into), ..c }));
            }
        }
    }
    // An extension, unless the call names the class.
    if !by_name {
        let (range, replacement, _) = after_caller(text, &call, &signature, Some(&ty));
        let mut imports = needed;
        imports.extend(kotlin_types::imports(index, ImportStyle::Kotlin, text, &ty));
        out.extend(item(format!("Create extension function '{class}.{name}'"), path, range, replacement, cf::BODY, imports));
    }
    Some(out)
}

/// What a name is looked up on.
pub(super) enum Receiver {
    This,
    /// A class named (`Repo.load()`), as written.
    Class(String),
    /// A value of this type.
    Value(String),
}

/// Whether the type inferred for `on` can be trusted: it starts from a
/// local, or nothing unknown could be giving its first name.
fn starts_known(index: &ProjectIndex, text: &str, start: usize, on: Node) -> bool {
    let written = &text[on.byte_range()];
    let root = written.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
    super::locals::visible(Lang::Kotlin, text, start).iter().any(|v| v.name == root) || receivers_known(index, text, start)
}

/// What `on`, before the name at `start`, is; None when its type isn't
/// known.
pub(super) fn receiver(index: &ProjectIndex, text: &str, start: usize, on: Node) -> Option<Receiver> {
    let written = &text[on.byte_range()];
    if written == "this" {
        return Some(Receiver::This);
    }
    let a_class = written.rsplit('.').next().is_some_and(|w| w.starts_with(char::is_uppercase))
        && written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        && !super::locals::visible(Lang::Kotlin, text, start).iter().any(|v| v.name == written);
    if a_class && index.symbols_named(written.rsplit('.').next()?).any(|(_, _, s)| s.kind.is_type()) {
        return Some(Receiver::Class(written.to_owned()));
    }
    if !starts_known(index, text, start, on) {
        return None;
    }
    let mut ty = kotlin_types::receiver_type(index, text, start)?;
    if text[on.end_byte()..start].trim_start().starts_with("?.") {
        ty = ty.trim_end_matches('?').to_owned();
    }
    let guessed = written.contains(['.', '(']) && BUILT_IN.contains(&ty.trim_end_matches('?'));
    (kotlin_types::is_complete(&ty) && !guessed).then_some(Receiver::Value(ty))
}

/// Classes every program has, indexed or not.
const BUILT_IN: &[&str] = &["Any", "Boolean", "Byte", "Char", "Double", "Float", "Int", "Long", "Short", "String", "Unit"];

/// Whether the index has the class `text` means by `class`, not one of
/// the same name: the project's, or a library's that is imported or needs
/// no import.
fn is_the_class(index: &ProjectIndex, text: &str, class: &str) -> bool {
    if BUILT_IN.contains(&class) {
        return true;
    }
    let header = imports::header(text);
    let imported = header.imports.iter().find(|(n, _)| n == class).map(|(_, q)| q.as_str());
    index.symbols_named(class).filter(|(_, _, s)| s.kind.is_type()).any(|(file, _, s)| {
        match imported {
            Some(q) => read(index, file).is_some_and(|source| {
                let pkg = imports::header(&source).package;
                let container = s.container.as_deref().map_or_else(String::new, |c| format!("{c}."));
                q == format!("{pkg}.{container}{class}") || q.ends_with(&format!(".{class}")) && !ProjectIndex::is_external(file)
            }),
            None => {
                !ProjectIndex::is_external(file)
                    || read(index, file).is_some_and(|source| {
                        let pkg = imports::header(&source).package;
                        pkg == header.package || pkg == "kotlin" || pkg.starts_with("kotlin.") || pkg == "java.lang" || header.wildcards.contains(&pkg)
                    })
            }
        }
    })
}

/// Whether the index has the class and all those above it: without one of
/// them (no SDK, a generated class) what it has isn't known.
fn all_declared(index: &ProjectIndex, text: &str, class: &str) -> bool {
    is_the_class(index, text, class)
        && super::special::super_chain(index, &[class.to_owned()]).iter().all(|c| BUILT_IN.contains(&c.as_str()) || index.symbols_named(c).any(|(_, _, s)| s.kind.is_type()))
}

/// Whether what `this` may be at `at` is known, so that a plain name no
/// member of it matches is really missing.
pub(super) fn receivers_known(index: &ProjectIndex, text: &str, at: usize) -> bool {
    let all = |ty: &str| {
        let class = kotlin_types::class_name(ty);
        all_declared(index, text, class.rsplit('.').next().unwrap_or(&class))
    };
    super::implicit_receivers::known(index, Lang::Kotlin, text, at) && super::implicit_receivers::at(index, Lang::Kotlin, text, at).iter().all(|r| all(&r.ty))
}

/// Whether each lambda around `node` is passed to something whose
/// declaration is at hand: `x.copy { }` or `rule.measure { }` on an
/// unknown `x` may put anything in scope.
fn lambdas_known(index: &ProjectIndex, text: &str, node: Node) -> bool {
    std::iter::successors(Some(node), |n| n.parent()).filter(|n| n.kind() == "lambda_literal").all(|lambda| {
        let Some(call) = std::iter::successors(lambda.parent(), |n| n.parent()).take(4).find(|n| n.kind() == "call_expression") else { return true };
        let Some(callee) = call.child(0) else { return true };
        match callee.kind() {
            // `object : X { }` parses as a call of the literal.
            "object_literal" => true,
            // An imported function without its declaration (`Canvas`).
            "simple_identifier" => {
                let name = &text[callee.byte_range()];
                imports::header(text).imports.iter().find(|(n, _)| n == name).is_none_or(|(_, q)| {
                    index.symbols_named(name).any(|(file, ..)| read(index, file).is_some_and(|source| *q == format!("{}.{name}", imports::header(&source).package)))
                })
            }
            "navigation_expression" => {
                let (Some(on), Some(suffix)) = (callee.child(0), child(callee, "navigation_suffix")) else { return false };
                let Some(name) = child(suffix, "simple_identifier") else { return false };
                if &text[name.byte_range()] == "copy" {
                    return false;
                }
                // A class or object named, or a value of a known type.
                text[on.byte_range()].starts_with(char::is_uppercase)
                    || kotlin_types::receiver_type(index, text, name.start_byte()).is_some_and(|ty| {
                        let class = kotlin_types::class_name(&ty);
                        all_declared(index, text, class.rsplit('.').next().unwrap_or(&class))
                    })
            }
            _ => true,
        }
    })
}

/// Whether the build makes `name` from one of the project's `.proto`
/// files: a message, an enum, or the Kotlin DSL of a message.
pub(super) fn is_from_proto(index: &ProjectIndex, name: &str) -> bool {
    let mut chars = name.chars();
    let capitalized: String = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
    let message = capitalized.strip_suffix("Kt").unwrap_or(&capitalized);
    index.all_files.iter().filter(|f| f.ends_with(".proto")).filter_map(|f| read(index, f)).any(|source| {
        source.lines().any(|l| {
            let mut words = l.split_whitespace();
            matches!(words.next(), Some("message" | "enum")) && words.next().is_some_and(|w| w.trim_end_matches('{') == message)
        })
    })
}

/// Members the compiler makes, which have no declaration.
fn is_generated_member(name: &str) -> bool {
    matches!(name, "copy" | "entries" | "name" | "ordinal" | "values" | "valueOf" | "toString" | "hashCode" | "equals" | "javaClass") || name.starts_with("component")
}

/// Whether `name` may already be a member or an extension of the type
/// `ty`: it has one, a subtype has one (the value may be smart cast), an
/// import brings it, or the type isn't fully known.
pub(super) fn member_taken(index: &ProjectIndex, path: &str, text: &str, name: &str, ty: &str, by_name: bool) -> bool {
    let class = kotlin_types::class_name(ty);
    let class = class.rsplit('.').next().unwrap_or_default().to_owned();
    let header = imports::header(text);
    if is_generated_member(name) || header.imports.iter().any(|(n, _)| n == name) || !all_declared(index, text, &class) || is_from_proto(index, &class) {
        return true;
    }
    let chain: Vec<String> = std::iter::once(class.clone()).chain(super::special::super_chain(index, std::slice::from_ref(&class))).chain(["Any".to_owned()]).collect();
    index.symbols_named(name).any(|(file, _, s)| {
        let owner = s.container.as_deref().and_then(|c| c.rsplit(['.', ':']).next());
        // An extension, a member one too; `T.name` fits any type.
        if let Some(extended) = s.supers.iter().find_map(|x| x.strip_prefix(symbols::EXTENDS)) {
            let fits = extended.len() <= 2 || chain.iter().any(|t| t == extended);
            return fits
                && (owner.is_some()
                    || file == path
                    || read(index, file).is_some_and(|source| {
                        let pkg = imports::header(&source).package;
                        let imported: Vec<String> = header.imports.iter().map(|(_, q)| q.clone()).chain(header.wildcards.iter().map(|w| format!("{w}.*"))).collect();
                        imports::is_callable_visible(&format!("{pkg}.{name}"), Some(&header.package), &imported, &imports::implicit_packages(ImportStyle::Kotlin))
                    }));
        }
        owner.is_some_and(|owner| chain.iter().any(|t| t == owner) || by_name && owner == "Companion" || index.symbols_named(owner).any(|(_, _, o)| o.kind.is_type() && o.supers.contains(&class)))
    })
}

/// The project's own Kotlin class of that name: its file, line and whether
/// it is an `object`. The package or imports of `text` pick among several.
pub(super) fn project_class<'a>(index: &'a ProjectIndex, text: &str, class: &str) -> Option<(&'a str, u32, bool)> {
    let declared: Vec<(&str, u32, bool)> = index
        .symbols_named(class)
        .filter(|(file, entry, s)| s.kind.is_type() && entry.lang == Lang::Kotlin && !ProjectIndex::is_external(file))
        .map(|(file, _, s)| (file, s.line, s.detail.as_deref() == Some("object")))
        .collect();
    if declared.len() <= 1 {
        return declared.first().copied();
    }
    let header = imports::header(text);
    declared.into_iter().find(|(file, ..)| {
        read(index, file).is_some_and(|source| {
            let pkg = imports::header(&source).package;
            pkg == header.package || header.imports.iter().any(|(n, q)| n == class && *q == format!("{pkg}.{class}"))
        })
    })
}

/// The name of the class around `node`.
pub(super) fn class_around(node: Node) -> Option<Node> {
    std::iter::successors(Some(node), |n| n.parent()).find(|n| matches!(n.kind(), "class_declaration" | "object_declaration")).and_then(|c| child(c, "type_identifier"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> (PathBuf, ProjectIndex) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("junction-create-fn-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).output().unwrap();
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        let mut index = ProjectIndex::load(&dir);
        index.update(&|_, _| {});
        (dir, index)
    }

    /// The items' titles, and what the `item`th makes of the file it writes.
    fn run(files: &[(&str, &str)], main: &str, item: usize) -> (Vec<String>, String) {
        let caret = main.find('|').unwrap();
        let main = main.replacen('|', "", 1);
        let mut all = files.to_vec();
        all.push(("Main.kt", &main));
        let (dir, index) = project(&all);
        let found = candidates(&index, "Main.kt", &main, caret);
        let titles = found.iter().map(|c| c.title.clone()).collect();
        let new = found.get(item).map_or_else(String::new, |c| {
            let mut text = std::fs::read_to_string(dir.join(&c.path)).unwrap();
            text.replace_range(c.range.clone(), &c.replacement);
            assert_eq!(&c.replacement[c.selection.clone()], cf::BODY);
            c.imports.iter().map(|i| format!("+{i}\n")).collect::<String>() + &text
        });
        std::fs::remove_dir_all(dir).ok();
        (titles, new)
    }

    const TODO: &str = "TODO(\"Not yet implemented\")";

    #[test]
    fn creates_a_top_level_function() {
        let (titles, new) = run(&[], "fun test(callback: Int) {\n    val a: Int = fo|o(callback, \"x\", count = 2L, null)\n}\n", 0);
        assert_eq!(titles, ["Create function 'foo'"]);
        assert_eq!(new, format!("fun test(callback: Int) {{\n    val a: Int = foo(callback, \"x\", count = 2L, null)\n}}\n\nfun foo(callback: Int, string: String, count: Long, any: Any?): Int {{\n    {TODO}\n}}\n"));
    }

    #[test]
    fn creates_a_private_function_in_the_class() {
        let (titles, new) = run(&[], "class A {\n    fun m() {\n        fo|o(\"a\", \"b\")\n    }\n}\n", 0);
        assert_eq!(titles, ["Create function 'foo'"]);
        assert_eq!(new, format!("class A {{\n    fun m() {{\n        foo(\"a\", \"b\")\n    }}\n\n    private fun foo(string: String, string2: String) {{\n        {TODO}\n    }}\n}}\n"));
    }

    #[test]
    fn takes_the_return_type_from_the_use() {
        for (body, returns) in [
            ("if (!fo|o()) {}", ": Boolean"),
            ("val s = \"${fo|o()}\"", ": String"),
            ("val s = fo|o()", ": Any"),
            ("var n = 0\n    n = fo|o()", ": Int"),
            ("take(fo|o())", ": String"),
            ("for (i in 0..1) fo|o()", ""),
        ] {
            let (_, new) = run(&[("Take.kt", "fun take(name: String) {}\n")], &format!("fun test() {{\n    {body}\n}}\n"), 0);
            assert!(new.contains(&format!("fun foo(){returns} {{")), "{body}: {new}");
        }
        let (_, new) = run(&[], "fun test(): Long {\n    return fo|o { a: Int -> a }\n}\n", 0);
        assert!(new.contains("fun foo(function: (Int) -> Int): Long {") || new.contains("fun foo(function: (Int) -> Unit): Long {"), "{new}");
    }

    #[test]
    fn offers_nothing_for_what_resolves() {
        let other = ("Other.kt", "fun visible() {}\nclass Base {\n    fun inherited() {}\n}\n");
        for main in [
            "fun test() {\n    visi|ble()\n}\n",
            "fun test() {\n    print|ln(1)\n}\n",
            "class A : Base() {\n    fun m() {\n        inher|ited()\n    }\n}\n",
            "fun test(action: () -> Unit) {\n    act|ion()\n}\n",
            "fun test() {\n    // fo|o()\n}\n",
            "fun fo|o() {}\n",
            "fun test(b: Base) {\n    b.inher|ited()\n}\n",
        ] {
            assert_eq!(run(&[other], main, 0).0, Vec::<String>::new(), "{main}");
        }
    }

    #[test]
    fn creates_members_of_the_receivers_class() {
        let repo = ("data/Repo.kt", "package data\n\nclass Repo(val id: Int) {\n    fun name() = \"r\"\n}\n\nobject Log\n\nenum class Mode {\n    ON, OFF\n}\n");
        let import = "import data.Repo\nimport data.Log\nimport data.Mode\n\nclass Item\n\n";
        let (titles, new) = run(&[repo], &format!("{import}fun test(repo: Repo) {{\n    val ok: Boolean = repo.sa|ve(Item())\n}}\n"), 0);
        assert_eq!(titles, ["Create member function 'Repo.save'", "Create extension function 'Repo.save'"]);
        assert!(new.contains(&format!("    fun name() = \"r\"\n\n    fun save(item: Item): Boolean {{\n        {TODO}\n    }}\n}}\n")), "{new}");

        let (titles, new) = run(&[repo], &format!("{import}fun test() {{\n    Repo.cre|ate(1)\n}}\n"), 0);
        assert_eq!(titles, ["Create member function 'Repo.Companion.create'"]);
        assert!(new.contains(&format!("    fun name() = \"r\"\n\n    companion object {{\n        fun create(i: Int) {{\n            {TODO}\n        }}\n    }}\n}}\n")), "{new}");

        let (titles, new) = run(&[repo], &format!("{import}fun test() {{\n    Log.wr|ite()\n}}\n"), 0);
        assert_eq!(titles, ["Create member function 'Log.write'"]);
        assert!(new.contains(&format!("object Log {{\n    fun write() {{\n        {TODO}\n    }}\n}}\n")), "{new}");

        let (_, new) = run(&[repo], &format!("{import}fun test(mode: Mode) {{\n    mode.flip|()\n}}\n"), 0);
        assert!(new.contains(&format!("    ON, OFF;\n\n    fun flip() {{\n        {TODO}\n    }}\n}}\n")), "{new}");
    }

    #[test]
    fn places_the_function_in_the_files_text_as_it_is_now() {
        let main = "fun test(repo: Repo) {\n    repo.save()\n}\n";
        let (dir, index) = project(&[("Repo.kt", "class Repo {\n    val a = 1\n}\n"), ("Main.kt", main)]);
        let found = candidates(&index, "Main.kt", main, main.find("save").unwrap());
        let now = "// added since\nclass Repo {\n    val a = 1\n    val b = 2\n}\n";
        let placed = found[0].placed_in(now).unwrap();
        let mut text = now.to_owned();
        text.replace_range(placed.range, &placed.replacement);
        assert_eq!(text, format!("// added since\nclass Repo {{\n    val a = 1\n    val b = 2\n\n    fun save() {{\n        {TODO}\n    }}\n}}\n"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn creates_extensions_for_other_types() {
        let (titles, new) = run(&[], "class A {\n    fun m(name: String) {\n        val n: Int = name.sco|re(2)\n    }\n}\n", 0);
        assert_eq!(titles, ["Create extension function 'String.score'"]);
        assert!(new.ends_with(&format!("    }}\n}}\n\nprivate fun String.score(i: Int): Int {{\n    {TODO}\n}}\n")), "{new}");
    }

    #[test]
    fn follows_an_anonymous_objects_member() {
        let (_, new) = run(&[], "interface R {\n    fun run()\n}\n\nval r = object : R {\n    override fun run() {\n        g|o()\n    }\n}\n", 0);
        assert!(new.contains(&format!("    }}\n\n    private fun go() {{\n        {TODO}\n    }}\n}}\n")), "{new}");
    }
}
