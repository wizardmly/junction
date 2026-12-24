//! The type of a Java expression, by its syntax tree and the index: what
//! the declaration of a variable writes, what the method called returns
//! with the type arguments put in, what a lambda is given by the interface
//! it implements. Types are written with simple names, a nested class with
//! those it is in where they can be told (see [`nested_types`]), and without
//! wildcards or annotations (`Map<String, List<Topic>>`, `Topic[]`). A best
//! effort: `None` when it can't be told.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use tree_sitter::Node;

use super::extensions;
use super::kotlin_signature::{self as signature, closing, parts, split};
use super::kotlin_types::{known, substitute, unify};
use super::lang::Lang;
use super::nav::{self, Target, is_word_char, owned_by};
use super::nested_types::{self, Around as Class, Place};
use super::overloads::{self, Parameter};
use super::store::{ProjectIndex, holding_member};
use super::super_types;
use super::symbols::{self, Symbol, SymbolKind};
use super::types::Typed;
use crate::domain::imports::ImportStyle;
use crate::domain::java_in_kotlin::{is_not_property, plain_type};
use crate::domain::kotlin_in_java;

/// How far receivers, initializers and callees are followed.
const DEPTH: usize = 24;
/// How many expressions one question may look at.
const STEPS: u32 = 400;
/// How far before its name a declaration is read.
const HEAD: usize = 4096;

/// The type of the value whose member is named at `start` (`x.name`,
/// `X::name`), a class's name being its type.
pub(super) fn receiver_type(index: &ProjectIndex, text: &str, start: usize) -> Option<String> {
    let probe = completed(text, start);
    receiver(&Infer::new(index, probe.as_deref().unwrap_or(text)), start).map(|(_, ty)| ty)
}

/// [`receiver_type`], as it is written there.
pub(super) fn written_receiver_type(index: &ProjectIndex, text: &str, start: usize) -> Option<String> {
    let probe = completed(text, start);
    receiver(&Infer::new(index, probe.as_deref().unwrap_or(text)), start).map(|(short, _)| short)
}

/// As it is written there, and with the classes it is in.
fn receiver(infer: &Infer, start: usize) -> Option<(String, String)> {
    let before = &infer.text[..nav::code_before(infer.text, start)];
    let before = before.strip_suffix('.').or_else(|| before.strip_suffix("::"))?;
    let before = &before[..nav::code_before(before, before.len())];
    let tree = symbols::parse(Lang::Java, infer.text)?;
    let node = ending(tree.root_node(), before.len())?;
    let ty = infer.of(node, 0)?;
    let ty = infer.erased(node, ty);
    Some((infer.written_at(node, &ty), ty))
}

/// [`receiver_type`] and the types above it, the nearest first, with their
/// type arguments.
pub fn value_types(index: &ProjectIndex, text: &str, start: usize) -> Vec<String> {
    let probe = completed(text, start);
    let infer = Infer::new(index, probe.as_deref().unwrap_or(text));
    receiver(&infer, start).map(|(_, ty)| infer.above(&ty)).unwrap_or_default()
}

/// What the member `name` at `start` is where no declaration has that name:
/// a Kotlin property's `getTitle()`, a record's `title()`.
pub(super) fn accessed(index: &ProjectIndex, path: &str, text: &str, start: usize, name: &str) -> Vec<Target> {
    let infer = Infer::new(index, text);
    let Some((_, ty)) = receiver(&infer, start) else { return Vec::new() };
    let call = text[start + name.len()..].trim_start().starts_with('(');
    let found = infer.members(&ty, name, call.then_some(name.starts_with("set") as usize));
    found.iter().filter(|m| m.symbol.kind == SymbolKind::Variable || m.accessor == Some(Accessor::Instance)).map(|m| super::nav::symbol_target(m.path.as_deref().unwrap_or(path), m.lang, &m.symbol)).collect()
}

/// The classes around `at`, the innermost first, an anonymous one as what it
/// extends.
pub(super) fn around(index: &ProjectIndex, text: &str, at: usize) -> Vec<String> {
    let Some(tree) = symbols::parse(Lang::Java, text) else { return Vec::new() };
    tree.root_node().descendant_for_byte_range(at, at).map(|node| Infer::new(index, text).around(node)).unwrap_or_default()
}

/// A class body around a place.
pub struct Around {
    /// Its class, or what an anonymous one extends.
    pub ty: String,
    /// The same, a declared one with those it is in: `Dialog.Builder`.
    pub path: String,
    pub anonymous: bool,
    /// The place is in a static method, or in a nested class that is static:
    /// only its class's static members are reached by name alone.
    pub is_static: bool,
    /// The lines and names of what is declared in it.
    pub declared: std::collections::HashSet<(u32, String)>,
}

/// The declared class `node`, with those it is in: `Dialog.Builder`.
fn class_path(text: &str, node: Node) -> Option<String> {
    let mut names = Vec::new();
    let mut at = Some(node);
    while let Some(n) = at {
        match n.kind() {
            "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration" => names.push(&text[n.child_by_field_name("name")?.byte_range()]),
            // One of a method's own is in no class.
            "block" | "object_creation_expression" => break,
            _ => {}
        }
        at = n.parent();
    }
    names.reverse();
    (!names.is_empty()).then(|| names.join("."))
}

/// The class bodies around `at`, the innermost first.
pub fn bodies(text: &str, at: usize) -> Vec<Around> {
    let probe = completed(text, at);
    let text = probe.as_deref().unwrap_or(text);
    let Some(tree) = symbols::parse(Lang::Java, text) else { return Vec::new() };
    let str = |n: Node| &text[n.byte_range()];
    let says_static = |n: Node| children(n).into_iter().any(|c| c.kind() == "modifiers" && str(c).split_whitespace().any(|w| w == "static"));
    let mut out = Vec::new();
    let mut is_static = false;
    let mut node = tree.root_node().descendant_for_byte_range(at, at);
    while let Some(n) = node {
        node = n.parent();
        match n.kind() {
            "static_initializer" => is_static = true,
            "method_declaration" | "field_declaration" => is_static |= says_static(n),
            "class_body" | "interface_body" | "enum_body" | "annotation_type_body" => {
                let Some(holder) = n.parent() else { break };
                let anonymous = matches!(holder.kind(), "object_creation_expression" | "enum_constant");
                let ty = match holder.kind() {
                    "object_creation_expression" => holder.child_by_field_name("type").and_then(|t| clean(str(t))).map(|t| t.trim_end_matches("<>").to_owned()),
                    // Its enum, the next one out.
                    "enum_constant" => holder.parent().and_then(|b| b.parent()).and_then(|e| e.child_by_field_name("name")).map(|n| str(n).to_owned()),
                    _ => holder.child_by_field_name("name").map(|n| str(n).to_owned()),
                };
                let Some(ty) = ty else { continue };
                let path = class_path(text, holder).filter(|_| !anonymous).unwrap_or_else(|| ty.clone());
                let mut declared = std::collections::HashSet::new();
                for member in children(n).into_iter().flat_map(|m| if m.kind() == "enum_body_declarations" { children(m) } else { vec![m] }) {
                    let declarators = children(member).into_iter().filter(|c| c.kind() == "variable_declarator");
                    let names = declarators.filter_map(|d| d.child_by_field_name("name")).chain(member.child_by_field_name("name"));
                    declared.extend(names.map(|name| (name.start_position().row as u32, str(name).to_owned())));
                }
                out.push(Around { ty, path, anonymous, is_static, declared });
                // What is outside of a class of its own.
                is_static |= match holder.kind() {
                    "object_creation_expression" => false,
                    "class_declaration" => says_static(holder) || holder.parent().is_some_and(|p| p.kind() == "interface_body"),
                    _ => true,
                };
            }
            _ => {}
        }
    }
    out
}

/// The type of the expression at `range`, as it is written there.
pub(super) fn expression_type(index: &ProjectIndex, text: &str, range: Range<usize>) -> Option<String> {
    let written = &text[range.clone()];
    let from = range.start + written.len() - written.trim_start().len();
    let to = from + written.trim().len();
    let tree = symbols::parse(Lang::Java, text)?;
    let node = ending(tree.root_node(), to).filter(|n| n.start_byte() == from)?;
    let infer = Infer::new(index, text);
    let ty = infer.of(node, 0)?;
    Some(infer.written_at(node, &infer.erased(node, ty)))
}

/// [`expression_type`], with the classes it names that the file must import.
pub fn type_of(index: &ProjectIndex, text: &str, range: Range<usize>) -> Option<Typed> {
    let ty = expression_type(index, text, range)?;
    let imports = super::kotlin_types::imports(index, ImportStyle::Java, text, &ty);
    Some(Typed { ty, imports })
}

/// `text` with a name at `start` where none is yet, and the statement
/// ended, as an unfinished `topic.` would otherwise take in what follows
/// it; None when it can be parsed as it is.
fn completed(text: &str, start: usize) -> Option<String> {
    let name = text[start..].find(|c: char| !is_word_char(c)).unwrap_or(text.len() - start);
    let after = &text[start + name..];
    let line = after.split('\n').next().unwrap_or_default().trim();
    let next = after.trim_start();
    let unfinished = (line.is_empty() || line.starts_with("//")) && !next.starts_with(['.', ')', ',', '?', ':', '+', '-', '*', '/', '&', '|', '=', '<', '>', ']', ';', '(']);
    if name > 0 && !unfinished {
        return None;
    }
    let mut out = String::with_capacity(text.len() + 2);
    out.push_str(&text[..start + name]);
    if name == 0 {
        out.push('x');
    }
    if unfinished {
        out.push(';');
    }
    out.push_str(after);
    Some(out)
}

/// The longest expression that ends at `end`.
fn ending(root: Node, end: usize) -> Option<Node> {
    let mut node = root.descendant_for_byte_range(end.checked_sub(1)?, end)?;
    if node.end_byte() != end {
        return None;
    }
    let mut found = is_expression(node).then_some(node);
    while let Some(parent) = node.parent().filter(|p| p.end_byte() == end) {
        node = parent;
        if is_expression(node) {
            found = Some(node);
        } else if !matches!(node.kind(), "argument_list" | "class_body" | "type_arguments" | "array_initializer" | "dimensions" | "dimensions_expr") {
            break;
        }
    }
    found
}

fn is_expression(node: Node) -> bool {
    matches!(
        node.kind(),
        "identifier"
            | "type_identifier"
            | "scoped_type_identifier"
            | "this"
            | "super"
            | "field_access"
            | "method_invocation"
            | "object_creation_expression"
            | "array_creation_expression"
            | "array_access"
            | "cast_expression"
            | "parenthesized_expression"
            | "string_literal"
            | "class_literal"
            | "character_literal"
            | "ternary_expression"
            | "binary_expression"
            | "unary_expression"
            | "update_expression"
            | "assignment_expression"
            | "instanceof_expression"
            | "true"
            | "false"
            | "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal"
            | "switch_expression"
    )
}

fn children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut c = node.walk();
    node.named_children(&mut c).collect()
}

/// A type as written, without annotations, comments, wildcards and
/// packages: `@NotNull java.util.List<? extends T>` → `List<T>`; None for
/// what isn't one.
pub(super) fn clean(written: &str) -> Option<String> {
    let mut out = String::with_capacity(written.len());
    let mut rest = written.trim();
    while let Some(c) = rest.chars().next() {
        if c == '@' {
            let word = rest[1..].find(|c: char| !is_word_char(c) && c != '.').map_or(rest.len(), |i| i + 1);
            rest = &rest[word..];
            if rest.starts_with('(') {
                rest = &rest[closing(rest, 0)? + 1..];
            }
        } else if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
        } else if rest.starts_with("/*") {
            rest = &rest[rest.find("*/")? + 2..];
        } else if is_word_char(c) {
            let end = rest.find(|c: char| !is_word_char(c) && c != '.').unwrap_or(rest.len());
            let name = &rest[..end];
            // `T...`, and `java.util.@NotNull List`.
            let name = if name.ends_with("...") { name.trim_end_matches('.') } else { name };
            rest = &rest[name.len()..];
            if name == "final" || name.ends_with('.') && rest.trim_start().starts_with('@') {
                continue;
            }
            if matches!(name, "extends" | "super") {
                if out.ends_with('?') {
                    out.pop();
                }
                continue;
            }
            if out.ends_with(is_word_char) {
                return None;
            }
            // Without its package.
            let from = name.split('.').take_while(|s| name.contains('.') && s.starts_with(|c: char| c.is_ascii_lowercase())).map(|s| s.len() + 1).sum::<usize>();
            out.push_str(if from < name.len() { &name[from..] } else { name });
        } else if rest.starts_with("...") {
            out.push_str("[]");
            rest = &rest[3..];
        } else if c == '&' {
            // `A & B`.
            break;
        } else {
            match c {
                ',' => out.push_str(", "),
                '<' | '>' | '[' | ']' | '?' => out.push(c),
                '.' => out.push('.'),
                _ if c.is_whitespace() => {}
                _ => return None,
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out.starts_with(is_word_char).then_some(out)
}

/// A type parameter and what it extends.
#[derive(Clone, Debug, Default)]
struct TypeParam {
    name: String,
    bound: Option<String>,
}

/// `<T extends A & B, @NotNull K>`, without its brackets.
fn type_params(list: &str) -> Vec<TypeParam> {
    split(list)
        .into_iter()
        .filter_map(|p| {
            let (name, bound) = p.split_once(" extends ").map_or((p, None), |(n, b)| (n, clean(b)));
            Some(TypeParam { name: overloads::unmarked(name).split_whitespace().last()?.to_owned(), bound })
        })
        .collect()
}

/// What is written before the name of a member.
#[derive(Debug, Default)]
struct Head {
    ty: Option<String>,
    params: Vec<TypeParam>,
    modifiers: Vec<String>,
}

/// Reads `public static <T extends A> @Nullable List<T> ` before the name
/// at `at`; that of a parameter when it is one.
fn head(text: &str, at: usize, parameter: bool) -> Head {
    // Back to the end of the declaration before it.
    let bytes = text.as_bytes();
    let (mut from, mut depth) = (at, 0);
    while from > 0 && at - from < HEAD {
        match bytes[from - 1] {
            b')' => depth += 1,
            b'(' if depth == 0 => break,
            b'(' => depth -= 1,
            b';' | b'{' | b'}' if depth == 0 => break,
            b'/' if from > 1 && bytes[from - 2] == b'*' => break,
            _ => {}
        }
        from -= 1;
    }
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let mut out = Head::default();
    let mut rest = text[from..at].trim();
    if parameter {
        rest = split(rest).pop().unwrap_or_default();
    }
    loop {
        rest = rest.trim_start();
        if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
        } else if rest.starts_with('@') {
            rest = overloads::unmarked(rest);
        } else if rest.starts_with('<') {
            let end = signature::type_params(rest).1;
            if end == 0 {
                return out;
            }
            out.params = type_params(&rest[1..end - 1]);
            rest = &rest[end..];
        } else {
            let end = rest.find(|c: char| !is_word_char(c) && c != '-').unwrap_or(rest.len());
            if !matches!(
                &rest[..end],
                "public" | "private" | "protected" | "static" | "final" | "abstract" | "default" | "synchronized" | "native" | "strictfp" | "transient" | "volatile" | "sealed" | "non-sealed"
            ) {
                break;
            }
            out.modifiers.push(rest[..end].to_owned());
            rest = &rest[end..];
        }
    }
    // `int a, b;`: the type is before the first of them.
    let first = split(rest).first().map_or(0, |f| f.len());
    if first > 0 && rest[first..].trim_start().starts_with(',') || rest.contains('=') {
        let one = rest[..first.max(1)].split('=').next().unwrap_or_default().trim_end();
        rest = one.trim_end_matches(is_word_char);
    }
    out.ty = clean(rest);
    out
}

/// What the Java member `symbol` declared in `text` says, as Kotlin code
/// sees it.
pub(super) fn in_kotlin(text: &str, symbol: &Symbol) -> Option<signature::Signature> {
    let at = crate::domain::rename::offset_of(text, symbol.line, symbol.col)?;
    let head = head(text, at, false);
    let mut out = signature::Signature { type_params: head.params.into_iter().map(|p| p.name).collect(), returns: Some(plain_type(&head.ty?)), ..Default::default() };
    if symbol.kind.is_callable() {
        out.params = overloads::parameters(Lang::Java, text, symbol)?.into_iter().map(|p| (p.name, clean(&p.ty).map(|ty| plain_type(&ty)).unwrap_or_default())).collect();
    }
    Some(out)
}

/// The type parameters of the Java class `symbol` declared in `text`.
pub(super) fn class_type_params(text: &str, symbol: &Symbol) -> Vec<String> {
    class_params(Lang::Java, text, symbol).into_iter().map(|p| p.name).collect()
}

/// The type parameters of the Java method named at `at`.
pub(super) fn method_type_params(text: &str, at: usize) -> Vec<String> {
    head(text, at, false).params.into_iter().map(|p| p.name).collect()
}

/// `ty` and the types above it, as `text` and the index declare them.
pub(super) fn above(index: &ProjectIndex, text: &str, ty: &str) -> Vec<String> {
    Infer::new(index, text).above(ty)
}

/// Whether the Java method `symbol` is a property's getter in Kotlin.
pub(super) fn is_getter(index: &ProjectIndex, path: &str, symbol: &Symbol) -> bool {
    let class = symbol.container.as_deref().and_then(|c| c.rsplit('.').next()).unwrap_or_default();
    symbol.kind == SymbolKind::Method
        && !is_not_property(class, &symbol.name)
        && index.read_text(path).is_some_and(|text| !overloads::modified(&text, symbol, "static") && in_kotlin(&text, symbol).is_some_and(|s| s.params.is_empty() && s.type_params.is_empty() && s.returns.as_deref() != Some("Unit")))
}

/// A member's declaration: what it is read from and what it says.
struct Member {
    /// None for the file being typed.
    path: Option<String>,
    text: Rc<str>,
    lang: Lang,
    symbol: Symbol,
    /// The class it is declared in, as the receiver has it: `Dao<Topic>`.
    owner: String,
    class_params: Vec<TypeParam>,
    /// What Kotlin's `symbol` is reached as.
    accessor: Option<Accessor>,
}

#[derive(Clone, Copy, PartialEq)]
enum Accessor {
    /// `getTitle()`, `isRead()`.
    Getter,
    /// `setTitle(…)`.
    Setter,
    /// `Repo.INSTANCE`.
    Instance,
}

struct Infer<'a> {
    index: &'a ProjectIndex,
    text: &'a str,
    own: std::sync::Arc<Vec<Symbol>>,
    texts: RefCell<HashMap<String, Option<Rc<str>>>>,
    steps: Cell<u32>,
    /// What [`outer`](Self::outer) found, by the file, the class and the
    /// name; None while it is looked for.
    outers: RefCell<HashMap<(Option<String>, Option<Class>, String), Option<String>>>,
}

impl<'a> Infer<'a> {
    fn new(index: &'a ProjectIndex, text: &'a str) -> Self {
        Infer { index, text, own: symbols::extract_shared(Lang::Java, text), texts: RefCell::default(), steps: Cell::new(0), outers: RefCell::default() }
    }

    fn read(&self, path: &str) -> Option<Rc<str>> {
        self.texts.borrow_mut().entry(path.to_owned()).or_insert_with(|| self.index.read_text(path).map(Rc::from)).clone()
    }

    fn str(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    /// The class whose nested one `name` means at `place`.
    fn outer(&self, place: &Place, name: &str) -> Option<String> {
        let key = (place.path.map(str::to_owned), place.around.first().cloned(), name.to_owned());
        if let Some(found) = self.outers.borrow().get(&key) {
            return found.clone();
        }
        self.outers.borrow_mut().insert(key.clone(), None);
        let found = nested_types::outer(self.index, place, name, &|class| self.above(class));
        self.outers.borrow_mut().insert(key, found.clone());
        found
    }

    fn is_nested(&self, name: &str) -> bool {
        nested_types::any(self.index, &self.own, name)
    }

    fn place(&self, node: Node) -> Place<'_> {
        Place { path: None, text: self.text, symbols: &self.own, around: self.classes(node) }
    }

    /// The type `written` at `node`, its nested classes with those they
    /// are in.
    fn written_type(&self, node: Node, written: &str) -> Option<String> {
        let place = std::cell::OnceCell::new();
        let ty = clean(written)?;
        Some(nested_types::qualified(&ty, &|name| if self.is_nested(name) { self.outer(place.get_or_init(|| self.place(node)), name) } else { None }))
    }

    /// The type `ty` as `node` would write it.
    fn written_at(&self, node: Node, ty: &str) -> String {
        let place = std::cell::OnceCell::new();
        nested_types::shortened(ty, &|name| self.outer(place.get_or_init(|| self.place(node)), name))
    }

    /// The type `ty` written in the declaration of `member`.
    fn declared_type(&self, member: &Member, ty: &str) -> String {
        self.type_in(member.path.as_deref(), &member.text, member.symbol.container.as_deref(), ty)
    }

    /// The type `ty` written in the class `container` of a file.
    fn type_in(&self, path: Option<&str>, text: &str, container: Option<&str>, ty: &str) -> String {
        nested_types::qualified(ty, &|name| {
            if !self.is_nested(name) {
                return None;
            }
            let symbols: &[Symbol] = match path {
                Some(path) => self.index.file(path).map(|e| &e.symbols[..]).unwrap_or_default(),
                None => &self.own,
            };
            self.outer(&Place { path, text, symbols, around: nested_types::chain(container) }, name)
        })
    }

    /// The expression's type; a class's for its name.
    fn of(&self, node: Node, depth: usize) -> Option<String> {
        self.steps.set(self.steps.get() + 1);
        if depth > DEPTH || self.steps.get() > STEPS {
            return None;
        }
        let depth = depth + 1;
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "identifier" => {
                let name = self.str(node);
                self.variable(node, name, depth).unwrap_or_else(|| name.starts_with(|c: char| c.is_uppercase()).then(|| self.written_type(node, name)).flatten())
            }
            "type_identifier" | "scoped_type_identifier" => self.written_type(node, self.str(node)).filter(|t| t.starts_with(|c: char| c.is_uppercase())),
            "this" => self.this(node),
            "super" => self.above(&self.this(node)?).into_iter().nth(1),
            "parenthesized_expression" => self.of(node.named_child(0)?, depth),
            "string_literal" => Some("String".into()),
            "character_literal" => Some("char".into()),
            "true" | "false" | "instanceof_expression" => Some("boolean".into()),
            "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => Some(if self.str(node).ends_with(['l', 'L']) { "long" } else { "int" }.into()),
            "decimal_floating_point_literal" | "hex_floating_point_literal" => Some(if self.str(node).ends_with(['f', 'F']) { "float" } else { "double" }.into()),
            "class_literal" => Some(format!("Class<{}>", self.written_type(node, self.str(node).trim_end().strip_suffix("class")?.trim_end().strip_suffix('.')?)?)),
            "cast_expression" => self.written_type(node, self.str(field("type")?)),
            "object_creation_expression" => {
                let ty = self.written_type(node, self.str(field("type")?))?;
                // `new ArrayList<>()`.
                Some(ty.strip_suffix("<>").map(str::to_owned).unwrap_or(ty))
            }
            "array_creation_expression" => {
                let ty = self.written_type(node, self.str(field("type")?))?;
                let mut c = node.walk();
                let dimensions: usize = node.children_by_field_name("dimensions", &mut c).map(|d| self.str(d).matches('[').count()).sum();
                Some(ty + &"[]".repeat(dimensions))
            }
            "array_access" => self.of(field("array")?, depth)?.strip_suffix("[]").map(str::to_owned),
            "assignment_expression" => self.of(field("left")?, depth),
            "ternary_expression" => {
                let of = |name: &str| field(name).filter(|n| n.kind() != "null_literal").and_then(|n| self.of(n, depth));
                of("consequence").or_else(|| of("alternative"))
            }
            "unary_expression" if self.str(node).starts_with('!') => Some("boolean".into()),
            "unary_expression" => self.of(field("operand")?, depth),
            "update_expression" => self.of(node.named_child(0)?, depth),
            "binary_expression" => self.binary(node, depth),
            "field_access" => self.field_access(node, depth),
            "method_invocation" => self.call(node, depth),
            "switch_expression" => {
                let mut c = node.walk();
                let body = field("body")?;
                let rules: Vec<Node> = body.named_children(&mut c).filter(|r| r.kind() == "switch_rule").collect();
                rules.into_iter().filter_map(|r| r.named_child(r.named_child_count().checked_sub(1)? as _)).filter(|b| b.kind() == "expression_statement").find_map(|b| self.of(b.named_child(0)?, depth))
            }
            _ => None,
        }
    }

    fn binary(&self, node: Node, depth: usize) -> Option<String> {
        let operator = self.str(node.child_by_field_name("operator")?);
        if matches!(operator, "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||") {
            return Some("boolean".into());
        }
        let of = |name: &str| node.child_by_field_name(name).and_then(|n| self.of(n, depth));
        let left = of("left");
        if matches!(operator, "<<" | ">>" | ">>>") || operator == "+" && left.as_deref() == Some("String") {
            return left;
        }
        let right = of("right");
        if operator == "+" && right.as_deref() == Some("String") {
            return right;
        }
        let (left, right) = (left?, right?);
        const WIDER: [&str; 4] = ["int", "long", "float", "double"];
        let rank = |ty: &str| match ty {
            "byte" | "short" | "char" | "int" | "Byte" | "Short" | "Character" | "Integer" => Some(0),
            "long" | "Long" => Some(1),
            "float" | "Float" => Some(2),
            "double" | "Double" => Some(3),
            _ => None,
        };
        match rank(&left).zip(rank(&right)) {
            Some((a, b)) => Some(WIDER[a.max(b)].to_owned()),
            None => (left == right).then_some(left),
        }
    }

    fn field_access(&self, node: Node, depth: usize) -> Option<String> {
        let object = node.child_by_field_name("object")?;
        let name = self.str(node.child_by_field_name("field")?);
        // `Outer.this`.
        if name == "this" {
            return self.written_type(node, self.str(object));
        }
        let owner = self.of(object, depth).map(|ty| self.erased(object, ty));
        let class = name.starts_with(|c: char| c.is_uppercase());
        let Some(owner) = owner else { return class.then(|| name.to_owned()) };
        if owner.ends_with(']') {
            return (name == "length").then(|| "int".to_owned());
        }
        if let Some(member) = self.members(&owner, name, None).first() {
            return self.declared(member);
        }
        // `Map.Entry`.
        class.then(|| format!("{}.{name}", owner.split('<').next().unwrap_or(&owner)))
    }

    fn call(&self, node: Node, depth: usize) -> Option<String> {
        let name = self.str(node.child_by_field_name("name")?);
        if name == "getClass" {
            return Some("Class<?>".into());
        }
        let (member, arguments) = self.callee(node, name, depth)?;
        self.returned(&member, &arguments, depth)
    }

    /// What `node` calls, and its arguments.
    fn callee<'t>(&self, node: Node<'t>, name: &str, depth: usize) -> Option<(Member, Vec<Node<'t>>)> {
        let arguments: Vec<Node> = node.child_by_field_name("arguments").map(children).unwrap_or_default().into_iter().filter(|n| !n.is_extra()).collect();
        let found = match node.child_by_field_name("object") {
            Some(object) => {
                let owner = self.erased(object, self.of(object, depth)?);
                if owner.ends_with(']') {
                    return None;
                }
                self.members(&owner, name, Some(arguments.len()))
            }
            // Of the classes around it, the innermost first.
            None => self.around(node).into_iter().map(|class| self.members(&class, name, Some(arguments.len()))).find(|m| !m.is_empty())?,
        };
        Some((self.fitting(found, &arguments, depth)?, arguments))
    }

    /// The overload that takes the arguments.
    fn fitting(&self, mut found: Vec<Member>, arguments: &[Node], depth: usize) -> Option<Member> {
        if found.len() < 2 {
            return found.pop();
        }
        let types: Vec<Option<String>> = arguments.iter().map(|a| if is_function(*a) { None } else { self.of(*a, depth).map(|ty| self.erased(*a, ty)) }).collect();
        let cost = |m: &Member| -> u32 {
            let Some(params) = self.parameters(m) else { return u32::MAX };
            (0..arguments.len())
                .map(|i| {
                    let Some(p) = params.get(i).or(params.last()) else { return 1000 };
                    if is_function(arguments[i]) {
                        // By what it takes.
                        let takes = self.function(&p.ty).map(|f| f.0.len());
                        return match (takes, taken(arguments[i])) {
                            (Some(a), Some(b)) if a == b => 0,
                            (Some(_), None) => 1,
                            (Some(_), Some(_)) => 1000,
                            _ => 50,
                        };
                    }
                    let more = if p.vararg { 100 } else { 0 };
                    match &types[i] {
                        Some(ty) => overloads::java_cost(self.index, &p.ty, ty).map_or(1000, |c| c + more),
                        None => more,
                    }
                })
                .sum()
        };
        let best = found.iter().map(&cost).enumerate().min_by_key(|(i, c)| (*c, *i))?.0;
        Some(found.swap_remove(best))
    }

    fn parameters(&self, member: &Member) -> Option<Vec<Parameter>> {
        let mut out = overloads::parameters(member.lang, &member.text, &member.symbol)?;
        if member.lang == Lang::Kotlin {
            out.iter_mut().for_each(|p| p.ty = kotlin_in_java::returned(&p.ty));
        }
        if matches!(member.lang, Lang::Java | Lang::Kotlin) {
            out.iter_mut().for_each(|p| p.ty = clean(&p.ty).map(|ty| self.declared_type(member, &ty)).unwrap_or_default());
        }
        Some(out)
    }

    /// What a call of `member` gives.
    fn returned(&self, member: &Member, arguments: &[Node], depth: usize) -> Option<String> {
        let (returns, params) = self.returns(member)?;
        if params.is_empty() && member.class_params.is_empty() {
            return Some(returns);
        }
        let mut names: Vec<String> = member.class_params.iter().chain(&params).map(|p| p.name.clone()).collect();
        names.dedup();
        let mut bound = self.bound(member);
        if params.iter().any(|p| mentions(&returns, &p.name)) {
            // A method's own `T` isn't its class's.
            params.iter().for_each(|p| drop(bound.remove(&p.name)));
            self.bind(member, arguments, &names, &mut bound, None, depth);
        }
        for p in member.class_params.iter().chain(&params) {
            if !bound.contains_key(&p.name)
                && let Some(ty) = &p.bound
                && !names.iter().any(|n| mentions(ty, n))
            {
                bound.insert(p.name.clone(), ty.clone());
            }
        }
        substitute(&returns, &names, &bound).filter(|ty| !ty.is_empty())
    }

    /// What the class's type parameters stand for in the receiver.
    fn bound(&self, member: &Member) -> HashMap<String, String> {
        let args = parts(&member.owner).1;
        if args.len() != member.class_params.len() {
            return HashMap::new();
        }
        member.class_params.iter().map(|p| p.name.clone()).zip(args.into_iter().map(str::to_owned)).filter(|(_, ty)| !matches!(ty.as_str(), "?" | "")).collect()
    }

    /// Binds a method's type parameters to what its arguments are, but the
    /// one at `except`.
    fn bind(&self, member: &Member, arguments: &[Node], names: &[String], bound: &mut HashMap<String, String>, except: Option<usize>, depth: usize) {
        let Some(params) = self.parameters(member) else { return };
        let of = |i: usize| params.get(i).or(params.last().filter(|p| p.vararg));
        for (i, a) in arguments.iter().enumerate().filter(|(i, a)| Some(*i) != except && !is_function(**a)) {
            let Some(p) = of(i) else { continue };
            let Some(ty) = self.of(*a, depth) else { continue };
            // `List<T>` and a `TopicList`.
            let class = parts(&p.ty).0;
            let is_param = names.iter().any(|n| *n == class);
            let ty = if is_param || class == parts(&ty).0 || p.ty.ends_with(']') { ty } else { self.above(&ty).into_iter().find(|t| parts(t).0 == class).unwrap_or(ty) };
            match (p.ty.strip_suffix("[]"), ty.strip_suffix("[]")) {
                (Some(p), Some(t)) => unify(p, t, names, bound),
                _ => unify(&p.ty, &ty, names, bound),
            }
        }
        // What the lambdas give, once what they take is known.
        for (i, a) in arguments.iter().enumerate().filter(|(i, a)| Some(*i) != except && is_function(**a)) {
            let Some((_, returns)) = of(i).and_then(|p| self.function(&p.ty)) else { continue };
            if let Some(ty) = self.function_result(*a, &returns, names, bound, depth) {
                unify(&returns, &ty, names, bound);
            }
        }
    }

    /// What a lambda or a method reference gives.
    fn function_result(&self, node: Node, returns: &str, names: &[String], bound: &HashMap<String, String>, depth: usize) -> Option<String> {
        if !names.iter().any(|n| mentions(returns, n) && !bound.contains_key(n)) {
            return None;
        }
        if node.kind() == "method_reference" {
            let of = node.named_child(0)?;
            let name = self.str(node).rsplit("::").next()?.trim();
            let owner = if of.kind().contains("type") { self.written_type(of, self.str(of))? } else { self.of(of, depth)? };
            if name == "new" {
                return Some(owner);
            }
            let found = self.members(&self.erased(of, owner), name, None);
            let types: Vec<String> = found.iter().filter_map(|m| self.returned(m, &[], depth)).collect();
            return types.first().filter(|t| types.iter().all(|o| o == *t)).cloned();
        }
        let body = node.child_by_field_name("body")?;
        if body.kind() != "block" {
            return self.of(body, depth).map(boxed);
        }
        let mut stack = vec![body];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "return_statement" => {
                    if let Some(ty) = n.named_child(0).filter(|v| v.kind() != "null_literal").and_then(|v| self.of(v, depth)) {
                        return Some(boxed(ty));
                    }
                }
                "lambda_expression" | "class_body" => {}
                _ => stack.extend(children(n).into_iter().rev()),
            }
        }
        None
    }

    /// What `member` is declared to return, and its own type parameters.
    fn returns(&self, member: &Member) -> Option<(String, Vec<TypeParam>)> {
        let at = crate::domain::rename::offset_of(&member.text, member.symbol.line, member.symbol.col)?;
        if member.accessor == Some(Accessor::Setter) {
            return Some(("void".to_owned(), Vec::new()));
        }
        if member.lang == Lang::Kotlin {
            let s = signature::signature(&member.text, at);
            let params = s.type_params.into_iter().map(|name| TypeParam { name, bound: None }).collect();
            return Some((self.declared_type(member, &clean(&kotlin_in_java::returned(&s.returns?))?), params));
        }
        if member.symbol.kind.is_type() {
            return None;
        }
        let head = head(&member.text, at, member.symbol.kind == SymbolKind::Variable);
        let after = member.text[at..].trim_start_matches(is_word_char).trim_start();
        let arrays = if after.starts_with('[') { after[..after.find(|c: char| !matches!(c, '[' | ']' | ' ')).unwrap_or(0)].matches('[').count() } else { 0 };
        Some((self.declared_type(member, &head.ty?) + &"[]".repeat(arrays), head.params))
    }

    /// A field's type.
    fn declared(&self, member: &Member) -> Option<String> {
        if member.symbol.kind == SymbolKind::EnumMember || member.accessor == Some(Accessor::Instance) {
            return Some(member.owner.clone());
        }
        self.returned(member, &[], DEPTH)
    }

    /// The members `name` of the nearest type above `ty` that has some:
    /// methods taking `arguments`, or fields.
    fn members(&self, ty: &str, name: &str, arguments: Option<usize>) -> Vec<Member> {
        for ty in self.above(ty) {
            let class = ty.split('<').next().unwrap_or(&ty).to_owned();
            let mut found: Vec<Member> = Vec::new();
            let own: Vec<&Symbol> = self.own.iter().filter(|s| s.name == name && owned_by(s.container.as_deref(), &class) && holding_member(&self.own, s).is_none()).collect();
            if !own.is_empty() || self.own_class(&class).is_some() {
                let text: Rc<str> = Rc::from(self.text);
                let params = self.own_class(&class).map(|c| class_params(Lang::Java, &text, c)).unwrap_or_default();
                found.extend(own.into_iter().map(|s| Member { path: None, text: text.clone(), lang: Lang::Java, symbol: s.clone(), owner: ty.clone(), class_params: params.clone(), accessor: None }));
                found.extend(self.own_class(&class).and_then(|c| component(Lang::Java, &text, c, name)).map(|symbol| Member { path: None, text: text.clone(), lang: Lang::Java, symbol, owner: ty.clone(), class_params: params, accessor: None }));
            } else {
                found = self.indexed(&ty, &class, name);
            }
            found.retain(|m| match arguments {
                Some(n) => (m.symbol.kind.is_callable() && m.symbol.kind != SymbolKind::Constructor || m.symbol.kind == SymbolKind::Variable) && self.takes(m, n),
                None => (!m.symbol.kind.is_type() || m.accessor == Some(Accessor::Instance)) && m.symbol.kind != SymbolKind::Constructor,
            });
            // A field's name may be a method's too.
            if arguments.is_none() && found.iter().any(|m| !m.symbol.kind.is_callable()) {
                found.retain(|m| !m.symbol.kind.is_callable());
            }
            if !found.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    /// The members `name` of the indexed classes `class`.
    fn indexed(&self, ty: &str, class: &str, name: &str) -> Vec<Member> {
        let mut out = Vec::new();
        let simple = class.rsplit('.').next().unwrap_or(class);
        let mut wanted: Vec<(String, Option<Accessor>)> = vec![(name.to_owned(), None)];
        // Kotlin's `topic.title` is `topic.getTitle()` here.
        let of = |prefix: &str| name.strip_prefix(prefix).filter(|p| p.starts_with(|c: char| c.is_uppercase()));
        if let Some(p) = of("get") {
            wanted.push((p[..1].to_lowercase() + &p[1..], Some(Accessor::Getter)));
        } else if of("is").is_some() {
            wanted.push((name.to_owned(), Some(Accessor::Getter)));
        } else if let Some(p) = of("set") {
            wanted.push((p[..1].to_lowercase() + &p[1..], Some(Accessor::Setter)));
            wanted.push((format!("is{p}"), Some(Accessor::Setter)));
        }
        for (wanted, accessor) in wanted {
            let of_kind = |e: &super::store::FileEntry, s: &Symbol| {
                let property = e.lang == Lang::Kotlin && s.kind == SymbolKind::Property;
                if accessor.is_none() { matches!(e.lang, Lang::Java | Lang::Kotlin) && !(property && of("is").is_some()) } else { property }
            };
            let mut found: Vec<(&str, &super::store::FileEntry, &Symbol)> = self.index.symbols_named(&wanted).filter(|(_, e, s)| of_kind(e, s) && owned_by(s.container.as_deref(), class) && e.holding_member(s).is_none()).collect();
            // A `List` of the package the file imports.
            super::nav::of_scope(self.text, class.split('.').next().unwrap_or(class), &mut found, |f| f.0);
            for (path, entry, s) in found {
                let Some(text) = self.read(path) else { continue };
                let holder = entry.symbols.iter().find(|c| c.kind.is_type() && c.name == simple && s.container.as_deref().is_some_and(|of| c.container.as_ref().map_or_else(|| of == c.name, |outer| format!("{outer}.{}", c.name) == of)));
                let class_params = holder.map(|c| class_params(entry.lang, &text, c)).unwrap_or_default();
                let mut symbol = s.clone();
                if accessor.is_some() {
                    symbol.kind = SymbolKind::Variable;
                }
                out.push(Member { path: Some(path.to_owned()), text, lang: entry.lang, symbol, owner: ty.to_owned(), class_params, accessor });
            }
            if !out.is_empty() {
                return out;
            }
        }
        if name == "INSTANCE" {
            let objects = self.index.symbols_named(simple).filter(|(_, e, s)| e.lang == Lang::Kotlin && extensions::says(s, "object") && nav::names_type(s, class));
            out.extend(objects.map(|(path, _, s)| Member { path: Some(path.to_owned()), text: Rc::from(""), lang: Lang::Kotlin, symbol: s.clone(), owner: ty.to_owned(), class_params: Vec::new(), accessor: Some(Accessor::Instance) }));
            return out;
        }
        // A record's components.
        for (path, entry, c) in self.index.symbols_named(simple).filter(|(_, e, s)| e.lang == Lang::Java && s.kind == SymbolKind::Class && super::nav::names_type(s, class)) {
            let Some(text) = self.read(path) else { continue };
            if let Some(symbol) = component(entry.lang, &text, c, name) {
                let class_params = class_params(entry.lang, &text, c);
                out.push(Member { path: Some(path.to_owned()), text, lang: entry.lang, symbol, owner: ty.to_owned(), class_params, accessor: None });
            }
        }
        out
    }

    fn takes(&self, member: &Member, arguments: usize) -> bool {
        if member.symbol.kind == SymbolKind::Variable {
            return arguments == (member.accessor == Some(Accessor::Setter)) as usize;
        }
        self.parameters(member).is_none_or(|p| {
            let required = p.iter().filter(|p| !p.vararg && !p.default).count();
            arguments >= required && (arguments <= p.len() || p.last().is_some_and(|p| p.vararg))
        })
    }

    fn own_class(&self, class: &str) -> Option<&Symbol> {
        self.own.iter().find(|s| s.kind.is_type() && super::nav::names_type(s, class))
    }

    /// `ty` and the types above it, those of this file as it is now.
    fn above(&self, ty: &str) -> Vec<String> {
        let mut out = vec![ty.to_owned()];
        let mut at = 0;
        while let Some(ty) = out.get(at).cloned() {
            at += 1;
            let class = ty.split('<').next().unwrap_or(&ty);
            let supers = match self.own_class(class) {
                Some(s) => {
                    let mut supers: Vec<String> = super_types::in_text(Lang::Java, self.text, s, &ty).iter().map(|parent| self.parent(None, s, parent)).collect();
                    if s.kind == SymbolKind::Enum {
                        supers.push(format!("Enum<{class}>"));
                    }
                    supers
                }
                None if matches!(class, "Object" | "?") => continue,
                None => {
                    let simple = class.rsplit('.').next().unwrap_or(class);
                    let mut declared: Vec<_> = self.index.symbols_named(simple).filter(|(_, e, s)| matches!(e.lang, Lang::Java | Lang::Kotlin) && s.kind.is_type() && nav::names_type(s, class)).collect();
                    nested_types::named_by_java(class, &mut declared);
                    // Without the library's sources, what is known of it.
                    let supers = if declared.iter().all(|f| super::java_interop::is_kotlin_own(f.0)) {
                        extensions::direct_supers(self.index, &ty).unwrap_or_default()
                    } else {
                        let is_enum = declared.iter().any(|f| f.2.kind == SymbolKind::Enum);
                        declared.iter().flat_map(|(path, e, s)| super_types::of(self.index, path, e.lang, s, &ty)).chain(is_enum.then(|| format!("Enum<{class}>"))).collect()
                    };
                    let declaring = |parent: &str| declared.iter().find(|f| f.2.supers.iter().any(|n| n == parts(parent).0));
                    supers.into_iter().map(|parent| declaring(&parent).map(|(path, _, s)| self.parent(Some(path), s, &parent)).unwrap_or(parent)).collect()
                }
            };
            for parent in supers {
                let parent = clean(&parent).unwrap_or(parent);
                let name = parts(&parent).0.to_owned();
                if out.len() < 64 && !out.iter().any(|t| parts(t).0 == name) {
                    out.push(parent);
                }
            }
        }
        if !out.iter().any(|t| t == "Object") {
            out.push("Object".to_owned());
        }
        out
    }

    /// The type `parent` above the class `symbol` of a file, with the
    /// classes it is in.
    fn parent(&self, path: Option<&str>, symbol: &Symbol, parent: &str) -> String {
        let name = parts(parent).0;
        let nested = |name: &str| !name.contains('.') && self.is_nested(name);
        if !nested(name) && !parts(parent).1.iter().any(|a| nested(parts(a).0)) {
            return parent.to_owned();
        }
        let Some(text) = path.map_or_else(|| Some(Rc::from(self.text)), |p| self.read(p)) else { return parent.to_owned() };
        // The index has the last name only of a `Dialog.Listener`.
        let parent = match crate::domain::imports::qualifiers(&text, symbol.line, name).first().map(|q| nested_types::class_path(q)) {
            Some(outer) if !outer.is_empty() => format!("{outer}.{parent}"),
            _ => parent.to_owned(),
        };
        self.type_in(path, &text, symbol.container.as_deref(), &parent)
    }

    /// The class around `node`: `Dao<T>`, or what an anonymous one extends.
    fn this(&self, node: Node) -> Option<String> {
        self.around(node).into_iter().next()
    }

    /// The classes around `node`, the innermost first.
    fn around(&self, node: Node) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = node;
        while let Some(parent) = at.parent() {
            if matches!(at.kind(), "class_body" | "interface_body" | "enum_body" | "annotation_type_body") {
                match parent.kind() {
                    "object_creation_expression" => out.extend(parent.child_by_field_name("type").and_then(|t| self.written_type(parent, self.str(t))).map(|ty| ty.strip_suffix("<>").map(str::to_owned).unwrap_or(ty))),
                    "enum_constant" => {}
                    _ => {
                        let params = parent.child_by_field_name("type_parameters").map(|p| type_params(self.str(p).trim_start_matches('<').trim_end_matches('>'))).unwrap_or_default();
                        let args = if params.is_empty() { String::new() } else { format!("<{}>", params.into_iter().map(|p| p.name).collect::<Vec<_>>().join(", ")) };
                        out.extend(class_path(self.text, parent).map(|class| format!("{class}{args}")));
                    }
                }
            }
            at = parent;
        }
        out
    }

    /// The classes around `node`, for what a name means there.
    fn classes(&self, node: Node) -> Vec<Class> {
        let mut out = Vec::new();
        let mut at = node;
        while let Some(parent) = at.parent() {
            match (at.kind(), parent.kind()) {
                ("class_body", "object_creation_expression") => out.extend(parent.child_by_field_name("type").and_then(|t| clean(self.str(t))).map(|ty| Class::Extending(ty.split('<').next().unwrap_or(&ty).to_owned()))),
                ("class_body", "enum_constant") => {}
                ("class_body" | "interface_body" | "enum_body" | "annotation_type_body", _) => out.extend(class_path(self.text, parent).map(Class::Declared)),
                _ => {}
            }
            at = parent;
        }
        out
    }

    /// A type parameter in scope at `node` as what it extends.
    fn erased(&self, node: Node, ty: String) -> String {
        if !ty.chars().all(is_word_char) || !ty.starts_with(|c: char| c.is_uppercase()) {
            return ty;
        }
        let mut at = Some(node);
        while let Some(n) = at {
            if let Some(params) = n.child_by_field_name("type_parameters") {
                if let Some(p) = children(params).into_iter().filter_map(|p| type_params(self.str(p)).pop()).find(|p| p.name == ty) {
                    let bound = p.bound.unwrap_or_else(|| "Object".to_owned());
                    return if bound == ty { bound } else { n.parent().map_or(bound.clone(), |n| self.erased(n, bound)) };
                }
            }
            at = n.parent();
        }
        ty
    }

    /// The type of the variable `name` as `node` sees it: None when there is
    /// no such variable, `Some(None)` when its type can't be told.
    fn variable(&self, node: Node, name: &str, depth: usize) -> Option<Option<String>> {
        let named = |n: Option<Node>| n.is_some_and(|n| self.str(n) == name);
        let mut inside = node;
        while let Some(scope) = inside.parent() {
            let before = |n: &Node| n.end_byte() <= inside.start_byte();
            match scope.kind() {
                "block" | "constructor_body" | "switch_block_statement_group" | "for_statement" | "ERROR" => {
                    for statement in children(scope).into_iter().filter(before).rev() {
                        if statement.kind() == "local_variable_declaration" {
                            if let Some(found) = self.declarator(statement, name, depth) {
                                return Some(found);
                            }
                        } else if matches!(statement.kind(), "if_statement" | "while_statement")
                            && let Some(found) = statement.child_by_field_name("condition").and_then(|c| self.pattern(c, name))
                        {
                            // `if (!(x instanceof Topic t)) return;`.
                            return Some(found);
                        } else if statement.kind() == "formal_parameters"
                            && let Some(p) = self.parameter(statement, name)
                        {
                            // A method whose body isn't finished.
                            return Some(self.written(p));
                        } else if scope.kind() == "for_statement"
                            && let Some(found) = self.pattern(statement, name)
                        {
                            return Some(found);
                        }
                    }
                }
                // `x instanceof Topic t && t.title`, `case Topic t ->`.
                "if_statement" | "while_statement" | "binary_expression" | "ternary_expression" | "switch_rule" => {
                    if let Some(found) = children(scope).into_iter().filter(before).rev().find_map(|n| self.pattern(n, name)) {
                        return Some(found);
                    }
                }
                "enhanced_for_statement" if named(scope.child_by_field_name("name")) && scope.child_by_field_name("body") == Some(inside) => {
                    let ty = self.written(scope);
                    return Some(ty.or_else(|| self.element(&self.of(scope.child_by_field_name("value")?, depth)?)));
                }
                "try_with_resources_statement" | "resource_specification" => {
                    let resources = if scope.kind() == "resource_specification" { Some(scope) } else { scope.child_by_field_name("resources").filter(|r| *r != inside && scope.child_by_field_name("body") == Some(inside)) };
                    if let Some(r) = resources.and_then(|r| children(r).into_iter().filter(before).find(|r| named(r.child_by_field_name("name")))) {
                        return Some(self.written(r).or_else(|| self.of(r.child_by_field_name("value")?, depth)));
                    }
                    if let Some(r) = resources.filter(|_| scope.kind() != "resource_specification").and_then(|r| children(r).into_iter().find(|r| named(r.child_by_field_name("name")))) {
                        return Some(self.written(r).or_else(|| self.of(r.child_by_field_name("value")?, depth)));
                    }
                }
                "catch_clause" => {
                    if let Some(p) = children(scope).into_iter().find(|n| n.kind() == "catch_formal_parameter" && named(n.child_by_field_name("name"))) {
                        return Some(children(p).into_iter().find(|n| n.kind() == "catch_type").and_then(|t| self.written_type(t, self.str(t.named_child(0)?))));
                    }
                }
                "lambda_expression" if scope.child_by_field_name("body") == Some(inside) => {
                    let parameters = scope.child_by_field_name("parameters")?;
                    if parameters.kind() == "formal_parameters" {
                        if let Some(p) = self.parameter(parameters, name) {
                            return Some(self.written(p).or_else(|| self.lambda_parameter(scope, index_of(parameters, p), depth)));
                        }
                    } else {
                        let names = if parameters.kind() == "identifier" { vec![parameters] } else { children(parameters) };
                        if let Some(i) = names.iter().position(|n| self.str(*n) == name) {
                            return Some(self.lambda_parameter(scope, i, depth));
                        }
                    }
                }
                "method_declaration" | "constructor_declaration" => {
                    if let Some(p) = scope.child_by_field_name("parameters").and_then(|p| self.parameter(p, name)) {
                        return Some(self.written(p));
                    }
                }
                "class_body" | "interface_body" | "enum_body" | "enum_body_declarations" | "annotation_type_body" => {
                    for field in children(scope).into_iter().filter(|n| matches!(n.kind(), "field_declaration" | "constant_declaration")) {
                        if let Some(found) = self.declarator(field, name, depth) {
                            return Some(found);
                        }
                    }
                    // A record's component, an inherited field.
                    if let Some(p) = scope.parent().filter(|p| p.kind() == "record_declaration").and_then(|p| p.child_by_field_name("parameters")).and_then(|p| self.parameter(p, name)) {
                        return Some(self.written(p));
                    }
                    if scope.kind() != "enum_body_declarations"
                        && let Some(class) = scope.child(0).and_then(|n| self.this(n))
                        && let Some(member) = self.members(&class, name, None).first().filter(|m| !m.symbol.kind.is_callable())
                    {
                        return Some(self.declared(member));
                    }
                }
                _ => {}
            }
            inside = scope;
        }
        None
    }

    /// The variable `name` of `Topic a = …, b[];`.
    fn declarator(&self, declaration: Node, name: &str, depth: usize) -> Option<Option<String>> {
        let mut c = declaration.walk();
        let declarator = declaration.children_by_field_name("declarator", &mut c).find(|d| d.child_by_field_name("name").is_some_and(|n| self.str(n) == name))?;
        let ty = declaration.child_by_field_name("type").map(|t| self.str(t)).filter(|t| *t != "var").and_then(|t| self.written_type(declaration, t));
        let arrays = declarator.child_by_field_name("dimensions").map_or(0, |d| self.str(d).matches('[').count());
        Some(ty.map(|t| t + &"[]".repeat(arrays)).or_else(|| self.of(declarator.child_by_field_name("value")?, depth)))
    }

    /// The type a parameter, loop variable or resource is written with.
    fn written(&self, node: Node) -> Option<String> {
        if node.kind() == "spread_parameter" {
            let ty = children(node).into_iter().find(|n| !matches!(n.kind(), "modifiers" | "annotation" | "marker_annotation"))?;
            return self.written_type(node, self.str(ty)).map(|t| t + "[]");
        }
        let arrays = node.child_by_field_name("dimensions").map_or(0, |d| self.str(d).matches('[').count());
        let ty = self.str(node.child_by_field_name("type")?);
        self.written_type(node, ty).filter(|t| t != "var").map(|t| t + &"[]".repeat(arrays))
    }

    fn parameter<'t>(&self, list: Node<'t>, name: &str) -> Option<Node<'t>> {
        children(list).into_iter().find(|p| {
            let declared = p.child_by_field_name("name").or_else(|| children(*p).into_iter().find(|n| n.kind() == "variable_declarator")?.child_by_field_name("name"));
            declared.is_some_and(|n| self.str(n) == name)
        })
    }

    /// What a pattern in `node` declares `name` as: `x instanceof Topic t`.
    fn pattern(&self, node: Node, name: &str) -> Option<Option<String>> {
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "instanceof_expression" if n.child_by_field_name("name").is_some_and(|v| self.str(v) == name) => return Some(self.written_type(n, self.str(n.child_by_field_name("right")?))),
                "type_pattern" | "record_pattern_component" if n.named_child(1).is_some_and(|v| self.str(v) == name) => return Some(self.written_type(n, self.str(n.named_child(0)?)).filter(|t| t != "var")),
                "lambda_expression" | "class_body" | "block" | "switch_block" => {}
                _ => stack.extend(children(n)),
            }
        }
        None
    }

    /// What a loop over a `ty` gives.
    fn element(&self, ty: &str) -> Option<String> {
        if let Some(ty) = ty.strip_suffix("[]") {
            return Some(ty.to_owned());
        }
        let above = self.above(ty);
        let iterable = above.iter().find(|t| parts(t).0 == "Iterable").or_else(|| above.iter().find(|t| parts(t).0 == "Collection"))?;
        known(parts(iterable).1.first())
    }

    /// The type of the parameter `i` of a lambda, by the interface expected.
    fn lambda_parameter(&self, lambda: Node, i: usize, depth: usize) -> Option<String> {
        self.steps.set(self.steps.get() + 1);
        if depth > DEPTH || self.steps.get() > STEPS {
            return None;
        }
        let ty = self.expected(lambda, taken(lambda), depth + 1)?;
        self.function(&ty)?.0.get(i).filter(|t| !matches!(t.as_str(), "" | "?")).cloned()
    }

    /// The type expected of `node`, a lambda taking `takes` parameters.
    fn expected(&self, node: Node, takes: Option<usize>, depth: usize) -> Option<String> {
        let parent = node.parent()?;
        match parent.kind() {
            "parenthesized_expression" | "ternary_expression" => self.expected(parent, takes, depth),
            "cast_expression" => self.written_type(parent, self.str(parent.child_by_field_name("type")?)),
            "variable_declarator" => {
                let declaration = parent.parent()?;
                self.written_type(declaration, self.str(declaration.child_by_field_name("type")?))
            }
            "assignment_expression" => self.of(parent.child_by_field_name("left")?, depth),
            "return_statement" => {
                let mut at = parent.parent()?;
                while !matches!(at.kind(), "method_declaration" | "lambda_expression") {
                    at = at.parent()?;
                }
                self.written_type(at, self.str(at.child_by_field_name("type")?))
            }
            "argument_list" => {
                let slot = index_of(parent, node);
                let call = parent.parent()?;
                let arguments: Vec<Node> = children(parent).into_iter().filter(|n| !n.is_extra()).collect();
                let member = match call.kind() {
                    "method_invocation" => self.callee(call, self.str(call.child_by_field_name("name")?), depth)?.0,
                    "object_creation_expression" => {
                        let ty = self.written_type(call, self.str(call.child_by_field_name("type")?))?;
                        self.fitting(self.constructors(&ty, arguments.len()), &arguments, depth)?
                    }
                    _ => return None,
                };
                let params = self.parameters(&member)?;
                let param = params.get(slot).or(params.last().filter(|p| p.vararg))?;
                let own = self.returns(&member).map(|r| r.1).unwrap_or_default();
                let names: Vec<String> = member.class_params.iter().chain(&own).map(|p| p.name.clone()).collect();
                let mut bound = self.bound(&member);
                if own.iter().any(|p| mentions(&param.ty, &p.name)) {
                    own.iter().for_each(|p| drop(bound.remove(&p.name)));
                    // The other arguments but the lambdas: they may wait
                    // for this one.
                    let plain: Vec<Node> = arguments.iter().copied().filter(|a| !is_function(*a)).collect();
                    if plain.len() == arguments.iter().take_while(|a| !is_function(**a)).count() {
                        self.bind(&member, &plain, &names, &mut bound, None, depth);
                    } else {
                        self.bind(&member, &arguments, &names, &mut bound, Some(slot), depth);
                    }
                }
                for p in member.class_params.iter().chain(&own) {
                    if let Some(ty) = &p.bound
                        && !names.iter().any(|n| mentions(ty, n))
                    {
                        bound.entry(p.name.clone()).or_insert_with(|| ty.clone());
                    }
                }
                substitute(&param.ty, &names, &bound)
            }
            _ => None,
        }
    }

    fn constructors(&self, ty: &str, arguments: usize) -> Vec<Member> {
        let class = ty.split('<').next().unwrap_or(ty);
        let simple = class.rsplit('.').next().unwrap_or(class);
        let mut found = self.indexed(ty, class, simple);
        found.retain(|m| m.symbol.kind == SymbolKind::Constructor && self.takes(m, arguments));
        found
    }

    /// What the interface `ty` takes and gives.
    fn function(&self, ty: &str) -> Option<(Vec<String>, String)> {
        if let Some(f) = signature::function_type(ty) {
            return Some((f.receiver.into_iter().chain(f.params).collect(), f.returns));
        }
        let (class, args) = parts(ty);
        let arg = |i: usize| args.get(i).map_or_else(|| "?".to_owned(), |a| (*a).to_owned());
        let of_table = |takes: &[usize], returns: &str| Some((takes.iter().map(|i| arg(*i)).collect(), returns.to_owned()));
        // Kotlin's `(Topic) -> Unit`.
        if let Some(takes) = class.strip_prefix("Function").and_then(|n| n.parse::<usize>().ok()).filter(|n| n + 1 == args.len()) {
            return of_table(&(0..takes).collect::<Vec<_>>(), &arg(takes));
        }
        match class {
            "Function" if args.len() == 2 => return of_table(&[0], &arg(1)),
            "BiFunction" if args.len() == 3 => return of_table(&[0, 1], &arg(2)),
            "Predicate" if args.len() == 1 => return of_table(&[0], "boolean"),
            "BiPredicate" => return of_table(&[0, 1], "boolean"),
            "Consumer" if args.len() == 1 => return of_table(&[0], "void"),
            "BiConsumer" => return of_table(&[0, 1], "void"),
            "Supplier" | "Callable" if args.len() == 1 => return of_table(&[], &arg(0)),
            "UnaryOperator" => return of_table(&[0], &arg(0)),
            "BinaryOperator" => return of_table(&[0, 0], &arg(0)),
            "Comparator" => return of_table(&[0, 0], "int"),
            "ToIntFunction" => return of_table(&[0], "int"),
            "ToLongFunction" => return of_table(&[0], "long"),
            "ToDoubleFunction" => return of_table(&[0], "double"),
            "IntFunction" => return Some((vec!["int".into()], arg(0))),
            "Runnable" => return of_table(&[], "void"),
            _ => {}
        }
        for ty in self.above(ty) {
            let class = ty.split('<').next().unwrap_or(&ty).to_owned();
            if class == "Object" {
                break;
            }
            let Some(name) = self.single_method(&class) else { continue };
            let member = self.members(&ty, &name, None).into_iter().find(|m| self.is_abstract(m))?;
            let bound = self.bound(&member);
            let names: Vec<String> = member.class_params.iter().map(|p| p.name.clone()).collect();
            let put = |ty: &str| substitute(ty, &names, &bound).unwrap_or_else(|| "?".to_owned());
            let params = self.parameters(&member)?.iter().map(|p| put(&p.ty)).collect();
            return Some((params, put(&self.returns(&member)?.0)));
        }
        None
    }

    fn is_abstract(&self, member: &Member) -> bool {
        let Some(at) = crate::domain::rename::offset_of(&member.text, member.symbol.line, member.symbol.col) else { return false };
        member.symbol.kind.is_callable() && (member.lang == Lang::Kotlin || !head(&member.text, at, false).modifiers.iter().any(|m| matches!(m.as_str(), "default" | "static" | "private")))
    }

    /// The name of the one method an interface leaves to be written.
    fn single_method(&self, class: &str) -> Option<String> {
        let simple = class.rsplit('.').next().unwrap_or(class);
        let pick = |symbols: &[Symbol]| {
            let mut names: Vec<String> = symbols
                .iter()
                .filter(|s| s.decl && s.kind.is_callable() && s.kind != SymbolKind::Constructor && owned_by(s.container.as_deref(), class) && !matches!(s.name.as_str(), "equals" | "hashCode" | "toString"))
                .map(|s| s.name.clone())
                .collect();
            names.dedup();
            (names.len() == 1).then(|| names.remove(0))
        };
        if self.own_class(class).is_some() {
            return pick(&self.own);
        }
        let mut found: Vec<_> = self.index.symbols_named(simple).filter(|(_, e, s)| matches!(e.lang, Lang::Java | Lang::Kotlin) && s.kind == SymbolKind::Interface && super::nav::names_type(s, class)).collect();
        super::nav::of_scope(self.text, class.split('.').next().unwrap_or(class), &mut found, |f| f.0);
        found.iter().find_map(|(_, entry, _)| pick(&entry.symbols))
    }
}

/// A lambda or a method reference.
fn is_function(node: Node) -> bool {
    matches!(node.kind(), "lambda_expression" | "method_reference")
}

/// How many parameters a lambda has; None for a method reference.
fn taken(node: Node) -> Option<usize> {
    let parameters = node.child_by_field_name("parameters")?;
    Some(if parameters.kind() == "identifier" { 1 } else { parameters.named_child_count() })
}

fn index_of(list: Node, child: Node) -> usize {
    children(list).into_iter().filter(|n| !n.is_extra()).position(|n| n == child).unwrap_or(0)
}

fn mentions(ty: &str, word: &str) -> bool {
    ty.split(|c: char| !is_word_char(c)).any(|w| w == word)
}

/// `int` as a type argument.
pub(super) fn boxed(ty: String) -> String {
    match ty.as_str() {
        "int" => "Integer",
        "long" => "Long",
        "short" => "Short",
        "byte" => "Byte",
        "char" => "Character",
        "float" => "Float",
        "double" => "Double",
        "boolean" => "Boolean",
        _ => return ty,
    }
    .to_owned()
}

/// The type parameters of the class `symbol` declared in `text`.
fn class_params(lang: Lang, text: &str, symbol: &Symbol) -> Vec<TypeParam> {
    let Some(at) = crate::domain::rename::offset_of(text, symbol.line, symbol.col) else { return Vec::new() };
    if lang == Lang::Kotlin {
        return signature::class_type_params(text, at).into_iter().map(|name| TypeParam { name, bound: None }).collect();
    }
    let after = text[at..].trim_start_matches(is_word_char).trim_start();
    match signature::type_params(after).1 {
        0 => Vec::new(),
        end => type_params(&after[1..end - 1]),
    }
}

/// The component `name` of the record `class`, as a symbol.
fn component(lang: Lang, text: &str, class: &Symbol, name: &str) -> Option<Symbol> {
    if lang != Lang::Java || class.kind != SymbolKind::Class {
        return None;
    }
    let at = crate::domain::rename::offset_of(text, class.line, class.col)?;
    if !text[..at].trim_end().ends_with("record") {
        return None;
    }
    let open = at + text[at..].find(['(', '{'])?;
    if !text[open..].starts_with('(') {
        return None;
    }
    let list = open + 1..closing(text, open)?;
    let found = signature::split_code(text, list).into_iter().find(|p| text[p.clone()].trim_end().strip_suffix(name).is_some_and(|b| b.ends_with(char::is_whitespace)))?;
    let start = found.start + text[found].trim_end().len() - name.len();
    let (line, col) = super::nav::position(text, start);
    Some(Symbol { name: name.to_owned(), kind: SymbolKind::Variable, line, col, end_line: line, container: Some(class.name.clone()), decl: false, detail: None, supers: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = "package lib;\n\nimport java.util.*;\nimport java.util.function.*;\n\n\
        public class Repo<T extends Item> extends Base<T> implements Iterable<T> {\n\
        \x20   public static final Repo<Topic> MAIN = null;\n\
        \x20   protected @NotNull Map<String, List<T>> byName;\n\
        \x20   public int a, count;\n\
        \x20   /** One. */\n\
        \x20   @Deprecated @SuppressWarnings({\"a\", \"b\"})\n\
        \x20   public @Nullable T load(String id) { return null; }\n\
        \x20   public List<T> load(int page) { return null; }\n\
        \x20   public static <E> @NotNull Box<E> box(E value) { return null; }\n\
        \x20   public static <E> E of(Class<? extends E> type, Object... more) { return null; }\n\
        \x20   public <R> Repo<R> map(Function<? super T, ? extends R> f) { return null; }\n\
        \x20   public void each(Visitor<? super T> visitor) {}\n\
        \x20   public T @NotNull [] all() { return null; }\n\
        }\n";
    const BASE: &str = "package lib;\n\npublic abstract class Base<K> {\n    protected K current;\n    public Box<K> boxed() { return null; }\n    public static final class Key { public Topic topic() { return null; } }\n}\n";
    const BOX: &str = "package lib;\n\npublic class Box<V> {\n    public final V value;\n    public V get() { return value; }\n}\n";
    const VISITOR: &str = "package lib;\n\npublic interface Visitor<A> {\n    default void before() {}\n    boolean visit(A item, Box<A> in);\n}\n";
    const ITEM: &str = "package lib;\n\npublic interface Item {\n    String title();\n}\n";
    const TOPIC: &str = "package lib;\n\npublic record Topic(String name, Item[] items) implements Item {\n    public Topic parent() { return null; }\n    public enum Kind { A, B; Topic topic; }\n}\n";
    const KOTLIN: &str = "package lib\n\nclass Store(val topic: Topic) {\n    fun find(id: String): Box<Topic>? = null\n    companion object\n}\n";

    /// The type before the `|` of `body`, in a method of a class.
    fn typed(body: &str) -> Option<String> {
        let text = format!("package app;\n\nimport lib.*;\nimport java.util.*;\n\nclass Main<Q extends Topic> extends Base<Topic> {{\n    private final Repo<Topic> repo = null;\n    Topic own(Q q) {{ return null; }}\n    void run(List<Topic> topics, Q q, String... names) {{\n        {body}\n    }}\n}}\n");
        let start = text.rfind('|').unwrap();
        let text = format!("{}{}", &text[..start], &text[start + 1..]);
        let (dir, index) = super::super::nav::tests::project(&[("lib/Repo.java", LIB), ("lib/Base.java", BASE), ("lib/Box.java", BOX), ("lib/Visitor.java", VISITOR), ("lib/Item.java", ITEM), ("lib/Topic.java", TOPIC), ("lib/Store.kt", KOTLIN)]);
        let ty = receiver_type(&index, &text, start);
        std::fs::remove_dir_all(dir).ok();
        ty
    }

    #[track_caller]
    fn check(cases: &[(&str, &str)]) {
        for (body, ty) in cases {
            assert_eq!(typed(body).as_deref().unwrap_or("-"), *ty, "{body}");
        }
    }

    #[test]
    fn a_variable_is_what_its_declaration_writes() {
        check(&[
            ("topics.|", "List<Topic>"),
            ("names.|length;", "String[]"),
            ("q.|name();", "Topic"),
            ("repo.|load(\"a\");", "Repo<Topic>"),
            ("this.repo.|load(1);", "Repo<Topic>"),
            ("this.|run();", "Main<Q>"),
            ("current.|name();", "Topic"),
            ("super.|boxed();", "Base<Topic>"),
            ("final @NotNull java.util.Map<String, ? extends Topic> m = null; m.|get(1);", "Map<String, Topic>"),
            ("int a, b[] = null; b.|length;", "int[]"),
            ("{ String x = null; } Topic x = null; x.|name();", "Topic"),
            ("var t = repo.load(\"a\"); t.|name();", "Topic"),
            ("for (var t : topics) t.|name();", "Topic"),
            ("for (Topic t : topics) { t.|\n        }", "Topic"),
            ("for (var t : repo.load(\"a\").items()) { t.|title(); }", "Item"),
            ("try (Box<Topic> in = null) { in.|get(); } catch (Error e) { }", "Box<Topic>"),
            ("try { } catch (final IllegalStateException | Error e) { e.|getMessage(); }", "IllegalStateException"),
            ("Object o = null; if (o instanceof Topic t && t.|name() != null) { }", "Topic"),
            ("Object o = null; if (!(o instanceof Topic t)) return; t.|name();", "Topic"),
            ("class In { private final Topic @NotNull [] all = null; void f() { all[0].|name(); } }", "Topic"),
            ("final Topic[] first = null; first[0].|name();", "Topic"),
            ("new Object() { Box<Topic> in; void f() { in.|get(); } };", "Box<Topic>"),
        ]);
    }

    #[test]
    fn a_call_gives_its_methods_type() {
        check(&[
            ("repo.load(\"a\").|name();", "Topic"),
            ("repo.load(1).|size();", "List<Topic>"),
            ("repo.boxed().get().|name();", "Topic"),
            ("own(q).parent().|name();", "Topic"),
            ("repo.all()[0].|name();", "Topic"),
            ("((Topic) q).parent().|name();", "Topic"),
            ("(q).|name();", "Topic"),
            ("new Box<Topic>().value.|name();", "Topic"),
            ("Repo.MAIN.load(\"a\").|name();", "Topic"),
            ("Repo.box(repo).get().|load(1);", "Repo<Topic>"),
            ("Repo.of(Topic.class, 1).|name();", "Topic"),
            ("new Base.Key().topic().|name();", "Topic"),
            ("Topic.Kind.A.topic.|name();", "Topic"),
            ("(q == null ? null : repo).|load(1);", "Repo<Topic>"),
            ("(\"a\" + 1).|length();", "String"),
            ("new Store(null).find(\"a\").get().|name();", "Topic"),
            ("new Store(null).getTopic().|name();", "Topic"),
            ("repo.byName.|get(1);", "Map<String, List<Topic>>"),
            ("repo.count.|x;", "int"),
            ("repo.load(\"a\").name().|length();", "String"),
            ("Topic::|name;", "Topic"),
            ("unknown.load().|x;", "-"),
        ]);
    }

    #[test]
    fn a_lambdas_parameter_is_what_its_interface_takes() {
        check(&[
            ("repo.each((t, in) -> t.|name());", "Topic"),
            ("repo.each((t, in) -> { return in.|get(); });", "Box<Topic>"),
            ("repo.map(t -> t.|parent());", "Topic"),
            ("repo.map(t -> t.parent()).|load(1);", "Repo<Topic>"),
            ("repo.map(t -> { if (t == null) return null; return t.items(); }).|load(1);", "Repo<Item[]>"),
            ("repo.map(Topic::parent).load(\"a\").|name();", "Topic"),
            ("repo.map(Box::new).map(b -> b.|get());", "Box"),
            ("Visitor<Topic> v = (t, in) -> t.|name();", "Topic"),
            ("Comparator<Topic> c = (a, b) -> a.name().compareTo(b.|name());", "Topic"),
        ]);
    }

    #[test]
    fn reads_types_as_written() {
        for (written, ty) in [("@NotNull java.util.List<? extends @A(\"x\") T>", "List<T>"), ("String @NotNull [] []", "String[][]"), ("Map.Entry<K, ? super V>", "Map.Entry<K, V>"), ("Class<?>", "Class<?>"), ("T...", "T[]")] {
            assert_eq!(clean(written).as_deref(), Some(ty), "{written}");
        }
        assert_eq!(clean("return x"), None);
    }

    /// Where Ctrl+B on what is after the `|` of `Main.java` goes, as
    /// `file:line`.
    fn goes_to(files: &[(&str, &str)], main: &str) -> Vec<String> {
        let at = main.rfind('|').unwrap();
        let text = format!("{}{}", &main[..at], &main[at + 1..]);
        let mut files = files.to_vec();
        files.push(("app/Main.java", &text));
        let (dir, index) = super::super::nav::tests::project(&files);
        let found = super::super::nav::definitions(&index, "app/Main.java", Lang::Java, &text, at);
        std::fs::remove_dir_all(dir).ok();
        found.iter().map(|t| format!("{}:{}", t.path.rsplit('/').next().unwrap(), t.line)).collect()
    }

    #[test]
    fn a_member_of_a_known_type_is_none_of_another_class() {
        let other = "package app;\n\nclass Other {\n    void add(String s) {}\n    void visit() {}\n}\n";
        let list = "package app;\n\nclass Bag {\n    void add(int n) {}\n}\n";
        let files = [("app/Other.java", other), ("app/Bag.java", list)];
        let main = |body: &str| format!("package app;\n\nclass Main {{\n    void run(Bag bag, java.util.List<String> list, Other other) {{\n        {body}\n    }}\n}}\n");
        assert_eq!(goes_to(&files, &main("bag.|add(1);")), ["Bag.java:3"]);
        // The library isn't there: nothing rather than `Other.add`.
        assert!(goes_to(&files, &main("list.|add(\"a\");")).is_empty());
        assert_eq!(goes_to(&files, &main("new Other() { void visit() {} void go() { |visit(); } };")), ["Main.java:4"]);
        assert_eq!(goes_to(&files, &main("new Other() { void visit() {} }; other.|visit();")), ["Other.java:4"]);
    }

    #[test]
    fn java_reaches_what_kotlin_declares() {
        let files = [
            ("app/Topic.kt", "package app\n\nclass Topic(\n    val title: String,\n    var isOpen: Boolean,\n) {\n    companion object {\n        @JvmStatic\n        fun of(id: String): Topic = TODO()\n    }\n    val first: Topic? = null\n    fun next(): Topic? = null\n    fun each(f: (Topic) -> Unit) {}\n}\n"),
            ("app/Repo.kt", "package app\n\nobject Repo {\n    fun load() {}\n}\n"),
            ("app/Titles.kt", "package app\n\nfun shorten(title: String): String = title\n"),
            ("app/Other.java", "package app;\n\nclass Other {\n    String getTitle() { return null; }\n    void of(String s) {}\n    void shorten(String s) {}\n}\n"),
            ("app/Args.java", "package app;\n\nclass Args {\n    void put(String one) {}\n    void put(Object... all) {}\n}\n"),
        ];
        let main = |body: &str| format!("package app;\n\nclass Main {{\n    void run(Topic topic, Args args, Object[] many) {{\n        {body}\n    }}\n}}\n");
        assert_eq!(goes_to(&files, &main("topic.|getTitle();")), ["Topic.kt:3"]);
        assert_eq!(goes_to(&files, &main("topic.|isOpen();")), ["Topic.kt:4"]);
        assert_eq!(goes_to(&files, &main("topic.|setOpen(true);")), ["Topic.kt:4"]);
        assert_eq!(goes_to(&files, &main("topic.|setTitle(\"a\");")), ["Topic.kt:3"]);
        assert_eq!(goes_to(&files, &main("topic.next().getFirst().|getTitle();")), ["Topic.kt:3"]);
        assert_eq!(goes_to(&files, &main("topic.each(it -> it.|getTitle());")), ["Topic.kt:3"]);
        assert_eq!(goes_to(&files, &main("Repo.INSTANCE.|load();")), ["Repo.kt:3"]);
        assert_eq!(goes_to(&files, &main("Repo.|INSTANCE.load();")), ["Repo.kt:2"]);
        assert_eq!(goes_to(&files, &main("Topic.|of(\"a\");")), ["Topic.kt:8"]);
        assert_eq!(goes_to(&files, &main("TitlesKt.|shorten(\"a\");")), ["Titles.kt:2"]);
        assert_eq!(goes_to(&files, &main("args.|put(many);")), ["Args.java:4"]);
    }

    #[test]
    fn a_nested_classs_type_as_it_is_written_there() {
        let dialog = "package lib;\n\npublic class Dialog {\n    public static class Builder {\n        public Builder title(String s) { return this; }\n    }\n}\n";
        let request = "package lib;\n\npublic class Request {\n    public static class Builder {}\n}\n";
        let of = |head: &str, what: &str| {
            let text = format!("package app;\n\n{head} {{\n    void run(Dialog.Builder b) {{\n        {what};\n    }}\n}}\n");
            let (dir, index) = super::super::nav::tests::project(&[("lib/Dialog.java", dialog), ("lib/Request.java", request)]);
            let at = text.find(what).unwrap();
            let found = type_of(&index, &text, at..at + what.len()).map(|t| (t.ty, t.imports)).unwrap();
            std::fs::remove_dir_all(dir).ok();
            found
        };
        let of = |head: &str| of(head, "b.title(\"a\")");
        assert_eq!(of("import lib.Dialog;\n\nclass Main"), ("Dialog.Builder".to_owned(), vec![]));
        assert_eq!(of("class Main"), ("Dialog.Builder".to_owned(), vec!["lib.Dialog".to_owned()]));
        assert_eq!(of("import lib.Dialog;\nimport lib.Dialog.Builder;\n\nclass Main").0, "Builder");
        assert_eq!(of("import lib.Dialog;\n\nclass Main extends Dialog").0, "Builder");
        assert_eq!(of("import lib.Dialog;\nimport lib.Request.Builder;\n\nclass Main").0, "Dialog.Builder");
    }

    #[test]
    fn a_variables_type_with_its_imports() {
        let text = "package app;\n\nimport lib.Repo;\nimport lib.Topic;\n\nclass Main {\n    void run(Repo<Topic> repo) {\n        repo.load(\"a\").items();\n        Repo.box(repo);\n    }\n}\n";
        let (dir, index) = super::super::nav::tests::project(&[("lib/Repo.java", LIB), ("lib/Base.java", BASE), ("lib/Box.java", BOX), ("lib/Item.java", ITEM), ("lib/Topic.java", TOPIC)]);
        let of = |what: &str| {
            let at = text.find(what).unwrap();
            type_of(&index, text, at..at + what.len()).map(|t| (t.ty, t.imports)).unwrap()
        };
        assert_eq!(of("repo.load(\"a\").items()"), ("Item[]".to_owned(), vec!["lib.Item".to_owned()]));
        assert_eq!(of("Repo.box(repo)"), ("Box<Repo<Topic>>".to_owned(), vec!["lib.Box".to_owned()]));
        std::fs::remove_dir_all(dir).ok();
    }
}
