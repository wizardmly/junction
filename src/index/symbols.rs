//! Symbol extraction: one tree walk per file with per-language rules naming
//! the declaration nodes, how to read their names, and which ones contain
//! others (classes, namespaces, impl blocks).

use serde::{Deserialize, Serialize};
use tree_sitter::{Node, Parser, Tree};

use super::anonymous::{self, Anonymous};
use super::lang::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SymbolKind {
    Module,
    Namespace,
    Class,
    Struct,
    Interface,
    Protocol,
    Trait,
    Enum,
    EnumMember,
    Extension,
    Function,
    Method,
    Constructor,
    Field,
    Property,
    Constant,
    Variable,
    TypeAlias,
    Macro,
}

impl SymbolKind {
    pub fn label(self) -> &'static str {
        match self {
            SymbolKind::Module => "module",
            SymbolKind::Namespace => "namespace",
            SymbolKind::Class => "class",
            SymbolKind::Struct => "struct",
            SymbolKind::Interface => "interface",
            SymbolKind::Protocol => "protocol",
            SymbolKind::Trait => "trait",
            SymbolKind::Enum => "enum",
            SymbolKind::EnumMember => "enum member",
            SymbolKind::Extension => "extension",
            SymbolKind::Function => "function",
            SymbolKind::Method => "method",
            SymbolKind::Constructor => "constructor",
            SymbolKind::Field => "field",
            SymbolKind::Property => "property",
            SymbolKind::Constant => "constant",
            SymbolKind::Variable => "variable",
            SymbolKind::TypeAlias => "type alias",
            SymbolKind::Macro => "macro",
        }
    }

    /// Types and namespaces, which Go to Class lists.
    pub fn is_type(self) -> bool {
        matches!(
            self,
            SymbolKind::Class
                | SymbolKind::Struct
                | SymbolKind::Interface
                | SymbolKind::Protocol
                | SymbolKind::Trait
                | SymbolKind::Enum
                | SymbolKind::TypeAlias
        )
    }

    pub fn is_callable(self) -> bool {
        matches!(self, SymbolKind::Function | SymbolKind::Method | SymbolKind::Constructor)
    }
}

/// Before the class a Kotlin extension extends, in its [`Symbol::supers`]:
/// `ext:Iterable`, no type's name.
pub const EXTENDS: &str = "ext:";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    /// 0-based line and UTF-16 column of the name.
    pub line: u32,
    pub col: u32,
    /// Last line of the whole declaration.
    pub end_line: u32,
    /// The enclosing class / namespace / impl, innermost last joined by ".".
    pub container: Option<String>,
    /// A declaration without a body (prototype, forward declaration,
    /// abstract or external member); definitions rank first.
    pub decl: bool,
    /// Extra text: an Objective-C selector, a Rust impl's trait.
    pub detail: Option<String>,
    /// The types a type extends or implements, by simple name; for a method
    /// in a Rust `impl Trait for T`, the trait; for a Kotlin extension, the
    /// class it extends after [`EXTENDS`].
    pub supers: Vec<String>,
    /// Kotlin's and Java's `@Deprecated`, or Javadoc's `@deprecated`.
    pub deprecated: bool,
}

/// How a rule reads the declared name.
#[derive(Clone, Copy)]
enum Name {
    /// The node's `name` field (or another field).
    Field(&'static str),
    /// The first named child of one of these kinds.
    Child(&'static [&'static str]),
    /// The innermost name of a C-style declarator chain.
    Declarator,
    /// An Objective-C method: the selector's first piece.
    Selector,
    /// A Swift `class_declaration`, whose `name` may be a `user_type`.
    SwiftType,
    /// The identifiers bound by a pattern (Swift property).
    Pattern,
}

#[derive(Clone, Copy)]
struct Rule {
    node: &'static str,
    kind: SymbolKind,
    name: Name,
    /// Its children get it as their container.
    container: bool,
    /// Only outside function bodies (variables).
    top_only: bool,
}

const fn rule(node: &'static str, kind: SymbolKind, name: Name) -> Rule {
    Rule { node, kind, name, container: false, top_only: false }
}
const fn holder(node: &'static str, kind: SymbolKind, name: Name) -> Rule {
    Rule { node, kind, name, container: true, top_only: false }
}
const fn top(node: &'static str, kind: SymbolKind, name: Name) -> Rule {
    Rule { node, kind, name, container: false, top_only: true }
}

use Name::*;
use SymbolKind as K;

const C_RULES: &[Rule] = &[
    rule("function_definition", K::Function, Declarator),
    top("declaration", K::Function, Declarator),
    rule("struct_specifier", K::Struct, Field("name")),
    rule("union_specifier", K::Struct, Field("name")),
    rule("enum_specifier", K::Enum, Field("name")),
    rule("enumerator", K::EnumMember, Field("name")),
    rule("type_definition", K::TypeAlias, Declarator),
    rule("preproc_def", K::Macro, Field("name")),
    rule("preproc_function_def", K::Macro, Field("name")),
];

const CPP_RULES: &[Rule] = &[
    holder("namespace_definition", K::Namespace, Field("name")),
    holder("class_specifier", K::Class, Field("name")),
    holder("struct_specifier", K::Struct, Field("name")),
    rule("union_specifier", K::Struct, Field("name")),
    rule("enum_specifier", K::Enum, Field("name")),
    rule("enumerator", K::EnumMember, Field("name")),
    rule("function_definition", K::Function, Declarator),
    top("declaration", K::Function, Declarator),
    rule("field_declaration", K::Method, Declarator),
    rule("type_definition", K::TypeAlias, Declarator),
    rule("alias_declaration", K::TypeAlias, Field("name")),
    rule("concept_definition", K::TypeAlias, Field("name")),
    rule("preproc_def", K::Macro, Field("name")),
    rule("preproc_function_def", K::Macro, Field("name")),
];

const OBJC_RULES: &[Rule] = &[
    holder("class_interface", K::Class, Child(&["identifier"])),
    holder("class_implementation", K::Class, Child(&["identifier"])),
    holder("category_interface", K::Extension, Child(&["identifier"])),
    holder("category_implementation", K::Extension, Child(&["identifier"])),
    holder("protocol_declaration", K::Protocol, Child(&["identifier"])),
    rule("method_declaration", K::Method, Selector),
    rule("method_definition", K::Method, Selector),
    rule("property_declaration", K::Property, Declarator),
    rule("function_definition", K::Function, Declarator),
    top("declaration", K::Function, Declarator),
    rule("struct_specifier", K::Struct, Field("name")),
    rule("enum_specifier", K::Enum, Field("name")),
    rule("enumerator", K::EnumMember, Field("name")),
    rule("type_definition", K::TypeAlias, Declarator),
    rule("preproc_def", K::Macro, Field("name")),
    rule("preproc_function_def", K::Macro, Field("name")),
];

const RUST_RULES: &[Rule] = &[
    holder("mod_item", K::Module, Field("name")),
    rule("function_item", K::Function, Field("name")),
    rule("function_signature_item", K::Function, Field("name")),
    holder("struct_item", K::Struct, Field("name")),
    holder("union_item", K::Struct, Field("name")),
    holder("enum_item", K::Enum, Field("name")),
    rule("enum_variant", K::EnumMember, Field("name")),
    holder("trait_item", K::Trait, Field("name")),
    holder("impl_item", K::Class, Field("type")),
    rule("type_item", K::TypeAlias, Field("name")),
    rule("associated_type", K::TypeAlias, Field("name")),
    rule("const_item", K::Constant, Field("name")),
    rule("static_item", K::Variable, Field("name")),
    rule("macro_definition", K::Macro, Field("name")),
    rule("field_declaration", K::Field, Field("name")),
];

const GO_RULES: &[Rule] = &[
    rule("function_declaration", K::Function, Field("name")),
    rule("method_declaration", K::Method, Field("name")),
    rule("type_spec", K::Struct, Field("name")),
    rule("type_alias", K::TypeAlias, Field("name")),
    top("const_spec", K::Constant, Field("name")),
    top("var_spec", K::Variable, Field("name")),
    rule("method_elem", K::Method, Field("name")),
    rule("method_spec", K::Method, Field("name")),
    rule("field_declaration", K::Field, Field("name")),
];

const JAVA_RULES: &[Rule] = &[
    holder("class_declaration", K::Class, Field("name")),
    holder("interface_declaration", K::Interface, Field("name")),
    holder("enum_declaration", K::Enum, Field("name")),
    holder("record_declaration", K::Class, Field("name")),
    holder("annotation_type_declaration", K::Interface, Field("name")),
    rule("enum_constant", K::EnumMember, Field("name")),
    rule("method_declaration", K::Method, Field("name")),
    rule("constructor_declaration", K::Constructor, Field("name")),
    rule("field_declaration", K::Field, Declarator),
    rule("constant_declaration", K::Constant, Declarator),
];

const KOTLIN_RULES: &[Rule] = &[
    holder("class_declaration", K::Class, Child(&["type_identifier"])),
    holder("object_declaration", K::Class, Child(&["type_identifier"])),
    holder("companion_object", K::Class, Child(&["type_identifier"])),
    rule("function_declaration", K::Function, Child(&["simple_identifier"])),
    top("property_declaration", K::Property, Declarator),
    // `class A(val x: Int)`: a property (plain constructor parameters aren't).
    rule("class_parameter", K::Property, Child(&["simple_identifier"])),
    rule("type_alias", K::TypeAlias, Child(&["type_identifier"])),
    rule("enum_entry", K::EnumMember, Child(&["simple_identifier"])),
];

const SWIFT_RULES: &[Rule] = &[
    holder("class_declaration", K::Class, SwiftType),
    holder("protocol_declaration", K::Protocol, Field("name")),
    rule("function_declaration", K::Function, Field("name")),
    rule("protocol_function_declaration", K::Method, Field("name")),
    rule("init_declaration", K::Constructor, Child(&["init"])),
    top("property_declaration", K::Property, Pattern),
    rule("protocol_property_declaration", K::Property, Pattern),
    rule("typealias_declaration", K::TypeAlias, Field("name")),
    rule("associatedtype_declaration", K::TypeAlias, Field("name")),
    rule("enum_entry", K::EnumMember, Field("name")),
];

const DART_RULES: &[Rule] = &[
    holder("class_declaration", K::Class, Field("name")),
    holder("class_definition", K::Class, Field("name")),
    holder("mixin_declaration", K::Class, Field("name")),
    holder("extension_declaration", K::Extension, Field("name")),
    holder("enum_declaration", K::Enum, Field("name")),
    rule("enum_constant", K::EnumMember, Field("name")),
    rule("function_signature", K::Function, Field("name")),
    rule("getter_signature", K::Property, Field("name")),
    rule("setter_signature", K::Property, Field("name")),
    rule("constructor_signature", K::Constructor, Field("name")),
    rule("factory_constructor_signature", K::Constructor, Child(&["identifier"])),
    rule("type_alias", K::TypeAlias, Child(&["type_identifier"])),
    top("initialized_identifier", K::Field, Field("name")),
    top("static_final_declaration", K::Variable, Field("name")),
];

const V_RULES: &[Rule] = &[
    rule("function_declaration", K::Function, Field("name")),
    holder("struct_declaration", K::Struct, Field("name")),
    holder("enum_declaration", K::Enum, Field("name")),
    holder("interface_declaration", K::Interface, Field("name")),
    rule("enum_field_definition", K::EnumMember, Field("name")),
    rule("struct_field_declaration", K::Field, Field("name")),
    rule("interface_method_definition", K::Method, Field("name")),
    rule("const_definition", K::Constant, Field("name")),
    rule("type_declaration", K::TypeAlias, Field("name")),
    rule("global_var_definition", K::Variable, Field("name")),
];

const JS_RULES: &[Rule] = &[
    rule("function_declaration", K::Function, Field("name")),
    rule("generator_function_declaration", K::Function, Field("name")),
    holder("class_declaration", K::Class, Field("name")),
    holder("abstract_class_declaration", K::Class, Field("name")),
    rule("method_definition", K::Method, Field("name")),
    rule("abstract_method_signature", K::Method, Field("name")),
    rule("method_signature", K::Method, Field("name")),
    top("variable_declarator", K::Variable, Field("name")),
    holder("interface_declaration", K::Interface, Field("name")),
    rule("type_alias_declaration", K::TypeAlias, Field("name")),
    holder("enum_declaration", K::Enum, Field("name")),
    holder("internal_module", K::Namespace, Field("name")),
    rule("public_field_definition", K::Field, Field("name")),
    rule("field_definition", K::Field, Field("property")),
];

const PYTHON_RULES: &[Rule] = &[
    holder("class_definition", K::Class, Field("name")),
    rule("function_definition", K::Function, Field("name")),
];

fn rules(lang: Lang) -> &'static [Rule] {
    match lang {
        Lang::C => C_RULES,
        Lang::Cpp => CPP_RULES,
        Lang::ObjC => OBJC_RULES,
        Lang::Rust => RUST_RULES,
        Lang::Go => GO_RULES,
        Lang::Java => JAVA_RULES,
        Lang::Kotlin => KOTLIN_RULES,
        Lang::Swift => SWIFT_RULES,
        Lang::Dart => DART_RULES,
        Lang::V => V_RULES,
        Lang::JavaScript | Lang::TypeScript | Lang::Tsx => JS_RULES,
        Lang::Python => PYTHON_RULES,
    }
}

/// Function bodies, inside which only nested declarations count.
fn is_body(kind: &str) -> bool {
    matches!(kind, "compound_statement" | "block" | "function_body" | "statement_block" | "statements" | "lambda_literal")
}

/// The node at a byte range, as `descendant_for_byte_range`, but never the
/// keyword token inside an identifier: Kotlin's soft keywords (`data`,
/// `value`, `open`) name things too, and there the name is the identifier.
pub trait NodeAt<'t> {
    fn node_at(&self, start: usize, end: usize) -> Option<Node<'t>>;
}

impl<'t> NodeAt<'t> for Node<'t> {
    fn node_at(&self, start: usize, end: usize) -> Option<Node<'t>> {
        let found = self.descendant_for_byte_range(start, end)?;
        let name = found.parent().filter(|p| !found.is_named() && p.kind() == "simple_identifier" && p.byte_range() == found.byte_range());
        Some(name.unwrap_or(found))
    }
}

/// Parses `text`. A big file parsed a moment ago (the same text again, or
/// it with a small edit, as while typing) reuses that tree: the same text
/// gets it back, an edit is parsed incrementally from it.
pub fn parse(lang: Lang, text: &str) -> Option<Tree> {
    super::file_facts::tree(lang, text, || parse_once(lang, text))
}

/// [parse_anew], once for a big file's text: completion, coloring and the
/// gutter ask about it at the same moment, and reading a big Kotlin file
/// again (`kotlin_reread`) costs as much as parsing it. Whoever asks while
/// it is being parsed waits for that tree.
fn parse_once(lang: Lang, text: &str) -> Option<Tree> {
    if text.len() < RECENT_MIN {
        return parse_anew(lang, text);
    }
    let Ok(mut finished) = finished().lock() else { return parse_anew(lang, text) };
    let cell = match finished.iter().find(|(l, t, _)| *l == lang && t == text) {
        Some((.., cell)) => cell.clone(),
        None => {
            const KEEP: usize = 2;
            if finished.len() >= KEEP {
                finished.remove(0);
            }
            let cell = std::sync::Arc::<std::sync::OnceLock<Option<Tree>>>::default();
            finished.push((lang, text.to_owned(), cell.clone()));
            cell
        }
    };
    drop(finished);
    once(&cell, || parse_anew(lang, text))
}

type Finished = Vec<(Lang, String, std::sync::Arc<std::sync::OnceLock<Option<Tree>>>)>;

/// The last big texts [parse] was asked about, with what it gave.
fn finished() -> &'static std::sync::Mutex<Finished> {
    static FINISHED: std::sync::Mutex<Finished> = std::sync::Mutex::new(Vec::new());
    &FINISHED
}

/// `cell`'s value, computed by the first to ask; the others wait. A thread
/// that is already computing one computes the next itself, so that it can't
/// wait on itself.
fn once<T: Clone>(cell: &std::sync::OnceLock<T>, compute: impl FnOnce() -> T) -> T {
    thread_local!(static COMPUTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if let Some(value) = cell.get() {
        return value.clone();
    }
    if COMPUTING.get() {
        return compute();
    }
    cell.get_or_init(|| {
        COMPUTING.set(true);
        let value = compute();
        COMPUTING.set(false);
        value
    })
    .clone()
}

fn parse_anew(lang: Lang, text: &str) -> Option<Tree> {
    let blanked = readable(lang, text);
    let text = blanked.as_ref();
    let tree = parse_reusing(lang, text)?;
    Some(if lang == Lang::Kotlin { kotlin_reread(text, &tree).unwrap_or(tree) } else { tree })
}

fn parse_reusing(lang: Lang, text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&lang.grammar()).ok()?;
    if text.len() < RECENT_MIN {
        return parser.parse(text, None);
    }
    let old = recent_tree(lang, text);
    if let Some((tree, None)) = &old {
        return Some(tree.clone());
    }
    let tree = parser.parse(text, old.as_ref().map(|(t, _)| t))?;
    remember_tree(lang, text, &tree);
    Some(tree)
}

/// `text` without what the grammars can't read, every offset the same.
fn readable(lang: Lang, text: &str) -> std::borrow::Cow<'_, str> {
    match lang {
        Lang::Kotlin => match super::context_parameters::unread(text) {
            unread if unread.is_empty() => blank_type_annotations(text),
            unread => {
                let blanked = blanked(text, unread);
                std::borrow::Cow::Owned(blank_type_annotations(&blanked).into_owned())
            }
        },
        Lang::Java => blank_unread(text),
        _ => std::borrow::Cow::Borrowed(text),
    }
}

/// What Java's grammar doesn't have, blanked out: annotations on the array
/// of a variable arity parameter (`String @NotNull ... names`), with which
/// it loses the parameter, or the end of the class; the class around a
/// record in a pattern (`case Shape.Point(int x)`), the `module` of an import.
fn blank_unread(text: &str) -> std::borrow::Cow<'_, str> {
    let bytes = text.as_bytes();
    let mut out: Option<Vec<u8>> = None;
    let is_name = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') || !b.is_ascii();
    for keyword in ["instanceof ", "case "] {
        for (at, _) in text.match_indices(keyword) {
            if at > 0 && is_name(bytes[at - 1]) {
                continue;
            }
            // `A.B(`, and those in its parentheses.
            let (mut i, mut depth) = (at + keyword.len(), 0);
            while i < bytes.len() {
                let end = i + bytes[i..].iter().take_while(|b| is_name(**b) || **b == b'.').count();
                if end > i {
                    let dot = text[i..end].rfind('.');
                    if let Some(dot) = dot.filter(|_| bytes.get(end) == Some(&b'(')) {
                        out.get_or_insert_with(|| bytes.to_vec())[i..=i + dot].fill(b' ');
                    }
                    if depth == 0 && bytes.get(end) != Some(&b'(') {
                        break;
                    }
                    i = end;
                    continue;
                }
                match bytes[i] {
                    // `Box(@NonNull String text)`.
                    b'@' if depth > 0 => {
                        let name = 1 + bytes[i + 1..].iter().take_while(|b| is_name(**b) || **b == b'.').count();
                        out.get_or_insert_with(|| bytes.to_vec())[i..i + name].fill(b' ');
                        i += name - 1;
                    }
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    b' ' | b',' | b'\n' | b'\r' | b'\t' | b'<' | b'>' | b'?' | b'[' | b']' => {}
                    _ => break,
                }
                i += 1;
                if depth <= 0 {
                    break;
                }
            }
        }
    }
    for (at, import) in text.match_indices("import module ") {
        let name = at + import.len();
        if (at == 0 || bytes[at - 1] == b'\n') && bytes.get(name).is_some_and(|b| is_name(*b)) {
            out.get_or_insert_with(|| bytes.to_vec())[at + "import ".len()..name].fill(b' ');
        }
    }
    for (dots, _) in text.match_indices("...") {
        let mut end = dots;
        loop {
            let code = text[..end].trim_end();
            // `@Size(max = 2)`: its name is before the parentheses.
            let name = if code.ends_with(')') { code.rfind('(').map_or(code, |open| code[..open].trim_end()) } else { code };
            let from = name.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.')).len();
            // What it is on comes before it.
            let after_type = |at: usize| text[..at].trim_end().ends_with(|c: char| super::nav::is_word_char(c) || matches!(c, '>' | ']' | ')'));
            if from == name.len() || !name[..from].ends_with('@') || !after_type(from - 1) {
                break;
            }
            let blanked = out.get_or_insert_with(|| bytes.to_vec());
            blanked[from - 1..code.len()].iter_mut().filter(|b| !b.is_ascii_whitespace()).for_each(|b| *b = b' ');
            end = from - 1;
        }
    }
    out.and_then(|out| String::from_utf8(out).ok()).map_or(std::borrow::Cow::Borrowed(text), std::borrow::Cow::Owned)
}

/// Kotlin's annotations on a function type, `content: @Composable () ->
/// Unit`, blanked out (with spaces, so every offset holds). The grammar
/// reads a `(` after an annotation's name as the annotation's arguments,
/// so the arrow and everything after it fail to parse; Kotlin, in a type,
/// reads a function type when space comes between the name and the `(`.
/// Only annotations where a type starts (after `:`, `,`, `<`, `(`, `->`
/// or `=`) and followed by space and `(` are blanked.
pub fn blank_type_annotations(text: &str) -> std::borrow::Cow<'_, str> {
    let spans = type_annotation_spans(text);
    if spans.is_empty() { std::borrow::Cow::Borrowed(text) } else { std::borrow::Cow::Owned(blanked(text, spans)) }
}

/// What of a Kotlin `text` the grammar can't read, for the editor's own
/// parse to take as spaces: context parameters and the annotations
/// [blank_type_annotations] blanks, in order.
pub fn kotlin_unreadable(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut spans = super::context_parameters::unread(text);
    if spans.is_empty() {
        return type_annotation_spans(text);
    }
    spans.extend(type_annotation_spans(&blanked(text, spans.clone())));
    spans.sort_by_key(|span| span.start);
    spans
}

fn type_annotation_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let mut spans: Vec<std::ops::Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some(at) = memchr_at(bytes, b'@', from) {
        from = at + 1;
        let before = bytes[..at].iter().rposition(|c| !c.is_ascii_whitespace()).map(|i| bytes[i]);
        if !matches!(before, Some(b':' | b',' | b'<' | b'(' | b'>' | b'=')) {
            continue;
        }
        // Its name, and those of more annotations after it.
        let mut end = at;
        let space = loop {
            let name = bytes[end + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.')).count();
            if name == 0 || !bytes[end + 1].is_ascii_alphabetic() && bytes[end + 1] != b'_' {
                break 0;
            }
            end += 1 + name;
            let space = bytes[end..].iter().take_while(|c| c.is_ascii_whitespace()).count();
            if space == 0 || bytes.get(end + space) != Some(&b'@') {
                break space;
            }
            end += space;
        };
        if space > 0 && bytes.get(end + space) == Some(&b'(') {
            spans.push(at..end);
            from = end;
        }
    }
    spans
}

/// `text` with spaces, but its line breaks, for the `spans`.
fn blanked(text: &str, spans: Vec<std::ops::Range<usize>>) -> String {
    let mut out = text.as_bytes().to_vec();
    for span in spans {
        out[span].iter_mut().filter(|b| !b.is_ascii_whitespace()).for_each(|b| *b = b' ');
    }
    // Whole characters were replaced.
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// Kotlin's modifiers, which the grammar also reads as identifiers.
pub(super) const KOTLIN_MODIFIERS: &[&str] = &[
    "public", "private", "protected", "internal", "abstract", "final", "open", "sealed", "data", "enum", "annotation",
    "inner", "value", "companion", "override", "lateinit", "suspend", "inline", "infix", "operator", "tailrec",
    "external", "const", "expect", "actual",
];

/// The keywords a declaration's modifiers come before.
pub(super) const KOTLIN_DECLARATION_KEYWORDS: &[&str] = &["fun", "class", "object", "interface", "val", "var", "typealias"];

/// How many times [kotlin_reread] parses a text again.
const REREAD_ROUNDS: usize = 8;

/// The grammar gives a call a dynamic precedence, so a top-level
/// declaration with a call-like part (`private fun RowScope.Line() {`
/// after an annotation, `internal data object X {`) can be read as an
/// infix expression of identifiers (`private` `fun` `RowScope.Line() {}`)
/// and drop out of the file's declarations. Top-level statements aren't
/// Kotlin (outside scripts), so such an expression that starts with
/// modifiers and a declaration keyword is a misreading: the modifier next
/// to the keyword is blanked (spaces, so every offset holds). A `when`
/// branch's `(condition)` glued to the branch above as a call gets a `;`
/// before it ([glued_when_conditions]), and a primary constructor's
/// modifiers on a line of their own are blanked ([detached_constructors]).
/// The text is parsed again, a few rounds while misreadings remain. None when there was none. The re-read
/// declaration lacks that modifier in the tree.
fn kotlin_reread(text: &str, tree: &Tree) -> Option<Tree> {
    let mut edits = misreadings(text, tree.root_node());
    if edits.is_empty() {
        return None;
    }
    if let Some(tree) = reread_cache().lock().ok().and_then(|c| c.as_ref().filter(|(t, _)| t == text).map(|(_, tree)| tree.clone())) {
        return Some(tree);
    }
    let mut bytes = text.as_bytes().to_vec();
    let mut parser = Parser::new();
    parser.set_language(&Lang::Kotlin.grammar()).ok()?;
    let mut reread: Option<Tree> = None;
    for _ in 0..REREAD_ROUNDS {
        for (span, with) in &edits {
            // Rows hold too.
            bytes[span.clone()].iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
            bytes[span.start..span.start + with.len()].copy_from_slice(with.as_bytes());
        }
        // From the tree before: only what was blanked is read again, where
        // a big file takes hundreds of milliseconds from scratch.
        let old = edited_in_place(reread.as_ref().unwrap_or(tree), &bytes, edits.into_iter().map(|(span, _)| span).collect());
        let tree = parser.parse(&bytes, Some(&old))?;
        edits = misreadings(std::str::from_utf8(&bytes).ok()?, tree.root_node());
        reread = Some(tree);
        if edits.is_empty() {
            break;
        }
    }
    if text.len() >= RECENT_MIN {
        if let (Ok(mut cache), Some(tree)) = (reread_cache().lock(), &reread) {
            *cache = Some((text.to_owned(), tree.clone()));
        }
    }
    reread
}

/// A copy of `tree` told that the bytes of `spans` changed. Nothing moved:
/// `bytes`, what they are now, has its line breaks where they were.
fn edited_in_place(tree: &Tree, bytes: &[u8], mut spans: Vec<std::ops::Range<usize>>) -> Tree {
    let mut tree = tree.clone();
    spans.sort_by_key(|span| span.start);
    // The row of `at` and where its line starts, counted on from the last.
    let (mut at, mut row, mut line) = (0, 0, 0);
    let mut point = |to: usize| {
        for (i, byte) in bytes.iter().enumerate().take(to).skip(at) {
            if *byte == b'\n' {
                (row, line) = (row + 1, i + 1);
            }
        }
        at = at.max(to);
        tree_sitter::Point { row, column: to.saturating_sub(line) }
    };
    for span in spans {
        let (start_position, end_position) = (point(span.start), point(span.end));
        tree.edit(&tree_sitter::InputEdit { start_byte: span.start, old_end_byte: span.end, new_end_byte: span.end, start_position, old_end_position: end_position, new_end_position: end_position });
    }
    tree
}

/// What to change for [kotlin_reread]: byte ranges and what to write there,
/// spaces after it.
fn misreadings(text: &str, root: Node) -> Vec<(std::ops::Range<usize>, &'static str)> {
    let mut edits = misread_declarations(text, root);
    edits.extend(glued_when_conditions(text, root).into_iter().map(|span| (span, ";")));
    edits.extend(glued_statements(text, root).into_iter().map(|span| (span, ";")));
    edits.extend(detached_constructors(text, root).into_iter().map(|span| (span, "")));
    edits.extend(delegations_before_bodies(text, root).into_iter().map(|span| (span, "")));
    edits
}

/// The `by delegate` of a class delegation that a class body follows:
///
/// ```kotlin
/// class Listener : Item by adapter() {
///     override fun onClick() {}
/// ```
///
/// The grammar reads the body as the delegate's trailing lambda, losing the
/// class's members and the declarations after it.
fn delegations_before_bodies(text: &str, root: Node) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    // Each `by` is looked up: walking the whole tree costs a big file tens
    // of milliseconds at every change.
    for (at, _) in text.match_indices("by") {
        // Inside one already taken.
        if out.last().is_some_and(|taken| at < taken.end) {
            continue;
        }
        let Some(by) = root.descendant_for_byte_range(at, at + 2).filter(|n| n.kind() == "by" && n.start_byte() == at) else { continue };
        if by.parent().is_some_and(|p| p.kind() == "explicit_delegation")
            && let Some(body) = body_after_delegate(text.as_bytes(), by.end_byte())
        {
            out.push(at..text[..body].trim_end().len());
        }
    }
    out
}

/// Where the class body starts after the delegate expression from `from`;
/// none when the delegation ends without one.
fn body_after_delegate(bytes: &[u8], from: usize) -> Option<usize> {
    // Past a comment or string literal starting at `i`.
    let skip = |i: usize| -> Option<usize> {
        let rest = &bytes[i..];
        if rest.starts_with(b"//") {
            return Some(i + rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len()));
        }
        if rest.starts_with(b"/*") {
            return Some(i + rest.windows(2).position(|w| w == b"*/").map_or(rest.len(), |p| p + 2));
        }
        let quote = *rest.first()?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j] != quote && bytes[j] != b'\n' {
            j += if bytes[j] == b'\\' { 2 } else { 1 };
        }
        Some((j + 1).min(bytes.len()))
    };
    // The next character of code from `i`.
    let next = |mut i: usize| -> Option<(usize, u8)> {
        while i < bytes.len() {
            if bytes[i].is_ascii_whitespace() {
                i += 1;
            } else if bytes[i..].starts_with(b"//") || bytes[i..].starts_with(b"/*") {
                i = skip(i)?;
            } else {
                return Some((i, bytes[i]));
            }
        }
        None
    };
    let (mut i, mut depth, mut empty) = (from, 0usize, true);
    while i < bytes.len() {
        if let Some(end) = skip(i) {
            empty &= matches!(bytes[i], b'/');
            i = end;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' => depth += 1,
            b')' | b']' | b'}' => depth = depth.checked_sub(1)?,
            b'{' if depth > 0 => depth += 1,
            b'{' => {
                // A lambda of the delegate (`by lazy { … }`) has more after it.
                let (mut j, mut open) = (i + 1, 1usize);
                while j < bytes.len() && open > 0 {
                    if let Some(end) = skip(j) {
                        j = end;
                        continue;
                    }
                    match bytes[j] {
                        b'{' => open += 1,
                        b'}' => open -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                match next(j) {
                    Some((_, b'{' | b',' | b'.')) if !empty => {
                        i = j;
                        continue;
                    }
                    _ => return Some(i),
                }
            }
            b',' if depth == 0 => return None,
            b'\n' if depth == 0 && !empty => {
                return match next(i)? {
                    (at, b'{') => Some(at),
                    (at, b'.' | b'?') => {
                        i = at + 1;
                        continue;
                    }
                    _ => None,
                };
            }
            _ => {}
        }
        empty &= bytes[i].is_ascii_whitespace();
        i += 1;
    }
    None
}

/// The modifiers of a primary constructor on a line of its own:
///
/// ```kotlin
/// class ByteString
/// internal constructor(data: ByteArray) : Comparable<ByteString> {
/// ```
///
/// The grammar ends the class before a line that starts with a modifier (not
/// one that starts with `constructor` or an annotation), and the rest is
/// read as an expression.
fn detached_constructors(text: &str, root: Node) -> Vec<std::ops::Range<usize>> {
    const WORD: &str = "constructor";
    let mut out = Vec::new();
    for (at, _) in text.match_indices(WORD) {
        let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let before = &text[start..at];
        let modifiers = before.trim();
        if modifiers.is_empty() || !modifiers.split_whitespace().all(|w| KOTLIN_MODIFIERS.contains(&w)) || !before.ends_with([' ', '\t']) || !text[at + WORD.len()..].trim_start().starts_with('(') {
            continue;
        }
        let Some(node) = root.descendant_for_byte_range(at, at + WORD.len()) else { continue };
        // Read as a name: the grammar's soft keywords are, elsewhere.
        if !node.parent().is_some_and(|p| p.kind() == "simple_identifier" || p.is_error()) && node.kind() != "simple_identifier" {
            continue;
        }
        let from = start + (before.len() - before.trim_start().len());
        out.push(from..from + modifiers.len());
        // A comment between the two ends the class as well.
        let mut above = node_at_start(root, from).and_then(|n| n.prev_named_sibling());
        while let Some(comment) = above.filter(|n| n.kind().ends_with("comment")) {
            out.push(comment.byte_range());
            above = comment.prev_named_sibling();
        }
    }
    out
}

/// Where `node` begins with the comments right above it, each on lines of
/// its own: one after code belongs to that line, not to `node`.
pub fn comments_above_start(node: Node, text: &str) -> usize {
    let mut at = node;
    let own_line = |c: &Node| text[..c.start_byte()].rsplit('\n').next().unwrap_or_default().trim().is_empty();
    while let Some(c) = at.prev_sibling().filter(|c| c.kind().ends_with("comment") && own_line(c) && text[c.end_byte()..at.start_byte()].matches('\n').count() <= 1) {
        at = c;
    }
    at.start_byte()
}

/// A `when` branch whose condition starts with `(` on its own line:
///
/// ```kotlin
/// when {
///     (width <= 300) -> Layout.VERTICAL
///     (width <= 700) -> Layout.HORIZONTAL
/// ```
///
/// Kotlin never continues a call on the next line, but the grammar reads
/// `Layout.VERTICAL\n(width <= 700)` as a call, leaving the arrow without
/// a condition: a syntax error. The space before each such `(` (it is
/// indented), to become a `;`, which ends the branch before it.
fn glued_when_conditions(text: &str, root: Node) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut line = 0;
    loop {
        let indent = bytes[line..].iter().take_while(|c| matches!(c, b' ' | b'\t')).count();
        let at = line + indent;
        if indent > 0 && bytes.get(at) == Some(&b'(') && glued_call_at(text, root, at) {
            out.push(at - 1..at);
        }
        match memchr_at(bytes, b'\n', at) {
            Some(nl) => line = nl + 1,
            None => break,
        }
    }
    out
}

/// Whether the `(` at `at` was read as the arguments of a call on an
/// earlier line, inside a `when` branch, and is followed by a branch's
/// arrow (or the comma before another condition).
fn glued_call_at(text: &str, root: Node, at: usize) -> bool {
    let Some(paren) = root.descendant_for_byte_range(at, at + 1) else { return false };
    let args = paren.parent().filter(|n| n.kind() == "value_arguments" && n.start_byte() == at);
    let suffix = args.and_then(|a| a.parent()).filter(|n| n.kind() == "call_suffix");
    let Some(call) = suffix.and_then(|s| s.parent()).filter(|n| n.kind() == "call_expression") else { return false };
    let Some(callee) = call.child(0) else { return false };
    if callee.end_position().row >= paren.start_position().row {
        return false;
    }
    let mut up = call.parent();
    while let Some(n) = up.filter(|n| n.kind() != "when_entry") {
        if matches!(n.kind(), "function_body" | "class_body" | "lambda_literal" | "source_file") {
            return false;
        }
        up = n.parent();
    }
    if up.is_none() {
        return false;
    }
    let rest = text[call.end_byte()..].trim_start_matches([' ', '\t']);
    rest.starts_with("->") || rest.starts_with(',')
}

/// A statement that starts with a parenthesis, read as the arguments of a
/// call on the line above:
///
/// ```kotlin
/// val context = create(project)
/// (tool as Inspection).level = level
/// ```
///
/// Kotlin never continues a call on the next line; the grammar does, and
/// loses the end of the block the statements are in. The space before each
/// such `(` (it is indented), to become a `;`. Only one followed by a member
/// access is taken: `(a).b` can't be meant as a call of the line above.
fn glued_statements(text: &str, root: Node) -> Vec<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut line = 0;
    loop {
        let indent = bytes[line..].iter().take_while(|c| matches!(c, b' ' | b'\t')).count();
        let at = line + indent;
        if indent > 0 && bytes.get(at) == Some(&b'(') && glued_statement_at(text, root, at) {
            out.push(at - 1..at);
        }
        match memchr_at(bytes, b'\n', at) {
            Some(nl) => line = nl + 1,
            None => break,
        }
    }
    out
}

fn glued_statement_at(text: &str, root: Node, at: usize) -> bool {
    let Some(paren) = root.descendant_for_byte_range(at, at + 1) else { return false };
    // The call's arguments, or what the grammar made of them.
    let Some(args) = paren.parent().filter(|n| n.start_byte() == at) else { return false };
    let Some(call) = args.parent().filter(|n| n.kind() == "call_suffix").and_then(|s| s.parent()) else { return false };
    let Some(callee) = call.child(0) else { return false };
    if callee.end_position().row >= paren.start_position().row {
        return false;
    }
    // Within parentheses and brackets the lines do run on.
    let runs_on = std::iter::successors(call.parent(), |n| n.parent())
        .take_while(|n| n.kind() != "statements")
        .any(|n| matches!(n.kind(), "value_arguments" | "parenthesized_expression" | "indexing_suffix" | "collection_literal"));
    let rest = text[args.end_byte()..].trim_start_matches([' ', '\t']);
    !runs_on && (rest.starts_with('.') || rest.starts_with("?.") || rest.starts_with("!!"))
}

/// The outermost node that starts at `at`, under the root.
fn node_at_start(root: Node, at: usize) -> Option<Node> {
    let mut node = root.descendant_for_byte_range(at, at + 1).filter(|n| n.start_byte() == at)?;
    while let Some(parent) = node.parent().filter(|p| p.start_byte() == at && p.id() != root.id()) {
        node = parent;
    }
    Some(node)
}

/// The last re-read big file, as it was before the re-read, and its tree.
fn reread_cache() -> &'static std::sync::Mutex<Option<(String, Tree)>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<Option<(String, Tree)>>> = std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// For each top-level expression that is a misread declaration (see
/// [kotlin_reread]), the modifier right before its keyword to blank; with
/// none left, the annotation before it, then an `object` or `interface` to
/// write as `class`, which can't start an expression.
fn misread_declarations(text: &str, root: Node) -> Vec<(std::ops::Range<usize>, &'static str)> {
    let mut spans = Vec::new();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        if !node.kind().ends_with("_expression") {
            continue;
        }
        // The identifiers it starts with, and the annotation before them.
        let mut words = Vec::new();
        let mut annotation = node.prev_named_sibling().filter(|n| n.kind() == "annotation").map(|n| n.byte_range());
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            match n.kind() {
                "line_comment" | "multiline_comment" => continue,
                "annotation" => {
                    annotation = Some(n.byte_range());
                    continue;
                }
                // `object` before a name reads as an empty object literal.
                "simple_identifier" | "object_literal" => {
                    let word = &text[n.byte_range()];
                    if KOTLIN_MODIFIERS.contains(&word) {
                        words.push((word, n.byte_range()));
                        continue;
                    }
                    // `data object X {`: the literal has both words.
                    if n.kind() == "object_literal" && word.starts_with("data") && word.ends_with("object") {
                        spans.push((n.start_byte()..n.start_byte() + "data".len(), ""));
                    } else if KOTLIN_DECLARATION_KEYWORDS.contains(&word) {
                        // The one nearest the keyword, but not one that
                        // tells the kind while another can go.
                        let kind_word = |w: &str| matches!(w, "enum" | "annotation");
                        let at = words.iter().rposition(|(w, _)| !kind_word(w)).or(words.len().checked_sub(1));
                        match (at, &annotation) {
                            (Some(i), _) => spans.push((words[i].1.clone(), "")),
                            (None, Some(annotation)) => spans.push((annotation.clone(), "")),
                            (None, None) if matches!(word, "object" | "interface") => spans.push((n.byte_range(), "class")),
                            (None, None) => {}
                        }
                    }
                    break;
                }
                _ if n.child_count() == 0 => break,
                _ => {
                    let mut c = n.walk();
                    let children: Vec<Node> = n.children(&mut c).collect();
                    stack.extend(children.into_iter().rev());
                }
            }
        }
    }
    spans
}

fn memchr_at(bytes: &[u8], byte: u8, from: usize) -> Option<usize> {
    bytes.get(from..)?.iter().position(|c| *c == byte).map(|i| from + i)
}

/// Files smaller than this parse fast enough to not be worth the copy.
const RECENT_MIN: usize = 16 * 1024;
/// An edit bigger than this parses from scratch.
const RECENT_EDIT_MAX: usize = 4 * 1024;

type Recent = Vec<(Lang, String, Tree)>;

fn recent() -> &'static std::sync::Mutex<Recent> {
    static RECENT: std::sync::OnceLock<std::sync::Mutex<Recent>> = std::sync::OnceLock::new();
    RECENT.get_or_init(Default::default)
}

/// A recent tree of this text (no edit), or of a text it differs from by
/// one small edit, that edit already applied to a copy of the tree.
fn recent_tree(lang: Lang, text: &str) -> Option<(Tree, Option<tree_sitter::InputEdit>)> {
    let recent = recent().lock().ok()?;
    for (l, old, tree) in recent.iter().rev() {
        if *l != lang || old.len().abs_diff(text.len()) > RECENT_EDIT_MAX {
            continue;
        }
        if old == text {
            return Some((tree.clone(), None));
        }
        let Some(edit) = edit_between(old, text) else { continue };
        let mut tree = tree.clone();
        tree.edit(&edit);
        return Some((tree, Some(edit)));
    }
    None
}

fn remember_tree(lang: Lang, text: &str, tree: &Tree) {
    const KEEP: usize = 4;
    let Ok(mut recent) = recent().lock() else { return };
    // The text this one was edited from is done with.
    recent.retain(|(l, old, _)| !(*l == lang && old.len().abs_diff(text.len()) <= RECENT_EDIT_MAX && edit_between(old, text).is_some()));
    if recent.len() >= KEEP {
        recent.remove(0);
    }
    recent.push((lang, text.to_owned(), tree.clone()));
}

/// The one edit that turns `old` into `new`: the bytes between their
/// common prefix and suffix, when that's small.
fn edit_between(old: &str, new: &str) -> Option<tree_sitter::InputEdit> {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let mut start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    // On a char boundary in both.
    while !(old.is_char_boundary(start) && new.is_char_boundary(start)) {
        start -= 1;
    }
    let max_suffix = a.len().min(b.len()) - start;
    let mut suffix = a.iter().rev().zip(b.iter().rev()).take(max_suffix).take_while(|(x, y)| x == y).count();
    while !(old.is_char_boundary(a.len() - suffix) && new.is_char_boundary(b.len() - suffix)) {
        suffix -= 1;
    }
    let (old_end, new_end) = (a.len() - suffix, b.len() - suffix);
    if old_end - start > RECENT_EDIT_MAX || new_end - start > RECENT_EDIT_MAX {
        return None;
    }
    let point = |text: &str, at: usize| {
        let before = &text.as_bytes()[..at];
        let row = memchr_count(before);
        let column = at - before.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
        tree_sitter::Point { row, column }
    };
    let start_position = point(new, start);
    Some(tree_sitter::InputEdit { start_byte: start, old_end_byte: old_end, new_end_byte: new_end, start_position, old_end_position: point(old, old_end), new_end_position: point(new, new_end) })
}

fn memchr_count(bytes: &[u8]) -> usize {
    bytes.iter().filter(|c| **c == b'\n').count()
}

/// [`extract`], remembered for the last few texts: Go to Declaration and
/// Find Usages ask about the same file once per name, and parsing a big
/// file takes milliseconds.
pub fn extract_shared(lang: Lang, text: &str) -> std::sync::Arc<Vec<Symbol>> {
    shared_declared(lang, text).0
}

/// [`declared`] from the same memory as [`extract_shared`].
pub fn declared_shared(lang: Lang, text: &str) -> Declared {
    let (symbols, anonymous) = shared_declared(lang, text);
    Declared { symbols: symbols.to_vec(), anonymous: anonymous.to_vec() }
}

type SharedKey = (Lang, u64, usize);
type SharedDeclared = (std::sync::Arc<Vec<Symbol>>, std::sync::Arc<Vec<Anonymous>>);
type SharedCell = std::sync::Arc<std::sync::OnceLock<SharedDeclared>>;

/// A text's declarations, walked once however many ask at the same time.
fn shared_declared(lang: Lang, text: &str) -> SharedDeclared {
    let key = (lang, super::file_facts::hash(text), text.len());
    let walk = || {
        let found = declared(lang, text);
        (std::sync::Arc::new(found.symbols), std::sync::Arc::new(found.anonymous))
    };
    let Ok(mut recent) = shared().lock() else { return walk() };
    let cell = match recent.iter().position(|(k, _)| *k == key) {
        Some(at) => {
            recent[..=at].rotate_right(1);
            recent[0].1.clone()
        }
        None => {
            let cell = SharedCell::default();
            share(&mut recent, key, cell.clone());
            cell
        }
    };
    drop(recent);
    once(&cell, walk)
}

fn shared() -> &'static std::sync::Mutex<Vec<(SharedKey, SharedCell)>> {
    static SHARED: std::sync::Mutex<Vec<(SharedKey, SharedCell)>> = std::sync::Mutex::new(Vec::new());
    &SHARED
}

/// Keeps `cell` for [`extract_shared`], the latest asked for first.
fn share(recent: &mut Vec<(SharedKey, SharedCell)>, key: SharedKey, cell: SharedCell) {
    recent.retain(|(k, _)| *k != key);
    recent.insert(0, (key, cell));
    recent.truncate(8);
}

/// `text` with `.x` put in at `end`, to ask what the expression ending there
/// is as a member's receiver. It declares what `text` does, so
/// [`extract_shared`] doesn't parse the whole copy again.
pub fn probe(lang: Lang, text: &str, end: usize) -> String {
    let probe = format!("{}.x{}", &text[..end], &text[end..]);
    let (mut symbols, anonymous) = shared_declared(lang, text);
    // What is declared further along the same line moves over.
    let (line, col) = super::nav::position(text, end);
    let moved = |s: &Symbol| s.line == line && s.col >= col;
    if symbols.iter().any(&moved) {
        std::sync::Arc::make_mut(&mut symbols).iter_mut().filter(|s| moved(s)).for_each(|s| s.col += 2);
    }
    if let Ok(mut recent) = shared().lock() {
        share(&mut recent, (lang, super::store::text_hash(&probe), probe.len()), std::sync::Arc::new(std::sync::OnceLock::from((symbols, anonymous))));
    }
    probe
}

/// What a file declares: its symbols, and its classes without a name.
#[derive(Clone, Debug, Default)]
pub struct Declared {
    pub symbols: Vec<Symbol>,
    pub anonymous: Vec<Anonymous>,
}

pub fn extract(lang: Lang, text: &str) -> Vec<Symbol> {
    declared(lang, text).symbols
}

pub fn declared(lang: Lang, text: &str) -> Declared {
    let Some(tree) = parse(lang, text) else { return Declared::default() };
    let first = declared_in(lang, text, &tree);
    if !misses(lang, text, &tree) {
        return first;
    }
    // One unfinished line (`val x = (1 + )`) can make the parser's
    // recovery swallow the rest of the file; IntelliJ's PSI keeps the
    // declarations around an error.
    let Some((repaired, tree)) = recovered(lang, text, &tree) else { return first };
    let again = declared_in(lang, &repaired, &tree);
    let (symbols, more) = (&first.symbols, &again.symbols);
    // What was swallowed can look like fields and functions, more of them
    // than there are: it is enough that no more than the unfinished one is
    // blanked.
    let blanked: Vec<bool> = text.lines().zip(repaired.lines()).map(|(line, now)| line != now).collect();
    let declares = |s: &&Symbol| s.kind.is_type() || s.kind.is_callable();
    let lost = symbols.iter().filter(declares).filter(|s| blanked.get(s.line as usize).is_some_and(|b| *b)).count();
    let types = |all: &[Symbol]| all.iter().filter(|s| s.kind.is_type()).count();
    if more.len() > symbols.len() || lost <= 1 && (!tree.root_node().has_error() || types(more) >= types(symbols)) { again } else { first }
}

/// Whether `tree` can lack declarations that `text` has.
pub fn misses(lang: Lang, text: &str, tree: &Tree) -> bool {
    tree.root_node().has_error() || lang == Lang::Kotlin && super::broken_bodies::cut_short(text)
}

/// Files bigger than this aren't parsed again to recover from errors.
const RECOVER_MAX: usize = 1 << 20;
/// How many times the error lines are blanked and the text parsed again.
const RECOVER_ROUNDS: usize = 5;

/// `text` with the lines of the syntax errors that made the parser swallow
/// code blanked out (spaces, so every other position holds), and its tree:
/// parsed again a few times while such errors remain. None when `tree`
/// (the parse of `text`) swallowed nothing.
pub fn recovered(lang: Lang, text: &str, tree: &Tree) -> Option<(String, Tree)> {
    if text.len() > RECOVER_MAX {
        return None;
    }
    // The unfinished statements in bodies first.
    let repaired = super::broken_bodies::blanked(lang, text, tree);
    let mut tree = match &repaired {
        Some(repaired) => parse_blanked(lang, text, tree, repaired)?,
        None => tree.clone(),
    };
    let mut blanked_any = repaired.is_some();
    // What `tree` is a parse of.
    let mut parsed = repaired.clone().unwrap_or_else(|| text.to_owned());
    let mut bytes = repaired.unwrap_or_else(|| text.to_owned()).into_bytes();
    for _ in 0..RECOVER_ROUNDS {
        let rows = error_rows(tree.root_node());
        let mut changed = false;
        for row in rows {
            changed |= blank_line(&mut bytes, row);
        }
        if !changed {
            break;
        }
        blanked_any = true;
        let blanked = std::str::from_utf8(&bytes).ok()?;
        tree = parse_blanked(lang, &parsed, &tree, blanked)?;
        parsed.clear();
        parsed.push_str(blanked);
        if !tree.root_node().has_error() {
            break;
        }
    }
    if !blanked_any {
        return None;
    }
    Some((String::from_utf8(bytes).ok()?, tree))
}

/// Whether an ERROR node spans more than this many rows: the parser's
/// recovery has swallowed declarations.
const SWALLOWED_ROWS: usize = 3;

/// The rows to blank for the error that made the parser swallow code: the
/// earliest short ERROR node (at most two lines) inside a long one. The
/// errors after it are often its echo, gone once it is. None while no
/// ERROR node is long (the declarations are all there).
pub fn error_rows(root: tree_sitter::Node) -> Vec<usize> {
    let mut first: Option<(usize, usize)> = None;
    // (node, inside a long ERROR)
    let mut stack = vec![(root, false)];
    while let Some((node, inside)) = stack.pop() {
        if !node.has_error() || first.is_some_and(|(row, _)| node.start_position().row > row) {
            continue;
        }
        let (start, end) = (node.start_position().row, node.end_position().row);
        let long = node.is_error() && end - start > SWALLOWED_ROWS;
        if node.is_error() && !long {
            if inside && first.is_none_or(|(row, _)| start < row) {
                first = Some((start, end.min(start + 1)));
            }
            continue;
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor).map(|c| (c, inside || long)));
    }
    first.map(|(start, end)| (start..=end).collect()).unwrap_or_default()
}

/// Replaces line `row`'s bytes (not its line break) with spaces; whether
/// anything changed.
pub(super) fn blank_line(bytes: &mut [u8], row: usize) -> bool {
    let mut start = 0;
    for _ in 0..row {
        match bytes[start..].iter().position(|b| *b == b'\n') {
            Some(i) => start += i + 1,
            None => return false,
        }
    }
    let end = bytes[start..].iter().position(|b| *b == b'\n' || *b == b'\r').map_or(bytes.len(), |i| start + i);
    let line = &mut bytes[start..end];
    let changed = line.iter().any(|b| *b != b' ');
    line.fill(b' ');
    changed
}

/// A parse of `new`, which is `old` (the text `tree` is of) with some of
/// its bytes blanked. Java's is made from `tree`: a few milliseconds in a
/// big file, where one from scratch takes twenty, on every key while a
/// line is unfinished. Kotlin's tree may be of a text read again.
fn parse_blanked(lang: Lang, old: &str, tree: &Tree, new: &str) -> Option<Tree> {
    let (was, is) = (readable(lang, old), readable(lang, new));
    if lang != Lang::Java || was.len() != is.len() {
        return parse_fresh(lang, new);
    }
    let mut edited = tree.clone();
    let mut at = 0;
    for (row, (a, b)) in was.as_bytes().split(|b| *b == b'\n').zip(is.as_bytes().split(|b| *b == b'\n')).enumerate() {
        if a.len() != b.len() {
            return parse_fresh(lang, new);
        }
        if a != b {
            let point = |column| tree_sitter::Point { row, column };
            edited.edit(&tree_sitter::InputEdit { start_byte: at, old_end_byte: at + a.len(), new_end_byte: at + b.len(), start_position: point(0), old_end_position: point(a.len()), new_end_position: point(b.len()) });
        }
        at += a.len() + 1;
    }
    let mut parser = Parser::new();
    parser.set_language(&lang.grammar()).ok()?;
    let tree = parser.parse(is.as_ref(), Some(&edited))?;
    // Where errors remain the two can recover differently.
    if has_error_node(tree.root_node()) { parse_fresh(lang, new) } else { Some(tree) }
}

fn has_error_node(node: Node) -> bool {
    if node.is_error() {
        return true;
    }
    let mut cursor = node.walk();
    let found = node.has_error() && node.children(&mut cursor).any(has_error_node);
    found
}

/// A parse of `text` that neither uses nor fills the recent trees.
pub(super) fn parse_fresh(lang: Lang, text: &str) -> Option<Tree> {
    let blanked = readable(lang, text);
    let mut parser = Parser::new();
    parser.set_language(&lang.grammar()).ok()?;
    let tree = parser.parse(blanked.as_ref(), None)?;
    Some(if lang == Lang::Kotlin { kotlin_reread(&blanked, &tree).unwrap_or(tree) } else { tree })
}

#[cfg(test)]
pub fn extract_from(lang: Lang, text: &str, tree: &Tree) -> Vec<Symbol> {
    declared_in(lang, text, tree).symbols
}

fn declared_in(lang: Lang, text: &str, tree: &Tree) -> Declared {
    let mut out = Declared::default();
    let mut walker = Walker { lang, text, kinds: kinds(lang, tree), containers: Vec::new(), within: None, depth: 0, in_object: false, out: &mut out.symbols, anonymous: &mut out.anonymous };
    walker.walk(&mut tree.walk(), false);
    if lang == Lang::Kotlin {
        name_imported_aliases(text, &mut out);
    }
    out
}

/// `import a.Base as Root`: a class extending `Root` extends `Base`, which is
/// what the index is searched by.
fn name_imported_aliases(text: &str, declared: &mut Declared) {
    if !text.contains(" as ") {
        return;
    }
    let aliases: std::collections::HashMap<String, String> = crate::domain::imports::header(text)
        .imports
        .into_iter()
        .filter_map(|(alias, qualified)| {
            let name = qualified.rsplit('.').next()?;
            (name != alias).then(|| (alias, name.to_owned()))
        })
        .collect();
    if aliases.is_empty() {
        return;
    }
    let classes = declared.anonymous.iter_mut().map(|a| &mut a.class.supers);
    for supers in declared.symbols.iter_mut().map(|s| &mut s.supers).chain(classes) {
        for name in supers {
            let (prefix, written) = match name.strip_prefix(EXTENDS) {
                Some(written) => (EXTENDS, written),
                None => ("", name.as_str()),
            };
            if let Some(real) = aliases.get(written) {
                *name = format!("{prefix}{real}");
            }
        }
    }
}

/// The class a `typealias` names (`OnEvent` of `= a.OnEvent<String>?`); none
/// for a function type.
fn aliased_class(declaration: &str) -> Option<String> {
    let (_, target) = declaration.split_once('=')?;
    let target = target.split("//").next()?.trim();
    let head = target.split(['<', '?', ' ', '\n']).next()?;
    let name = head.rsplit('.').next()?;
    let is_name = name.starts_with(char::is_uppercase) && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    (is_name && !target.contains("->")).then(|| name.to_owned())
}

/// What the walk does with a node, by its kind's id: a file has far more
/// nodes than declarations.
struct Kinds {
    rules: Vec<Option<Rule>>,
    bodies: Vec<bool>,
    /// It may be a class without a name.
    anonymous: Vec<bool>,
}

fn kinds(lang: Lang, tree: &Tree) -> std::sync::Arc<Kinds> {
    use std::sync::{Arc, LazyLock, Mutex};
    static KINDS: LazyLock<Mutex<std::collections::HashMap<Lang, Arc<Kinds>>>> = LazyLock::new(Default::default);
    let mut known = KINDS.lock().unwrap_or_else(|e| e.into_inner());
    let of = || {
        let language = tree.language();
        let names: Vec<&str> = (0..language.node_kind_count()).map(|id| language.node_kind_for_id(id as u16).unwrap_or_default()).collect();
        let rule = |name: &&str| rules(lang).iter().find(|r| r.node == *name).copied();
        Arc::new(Kinds { rules: names.iter().map(rule).collect(), bodies: names.iter().map(|name| is_body(name)).collect(), anonymous: names.iter().map(|name| anonymous::may_be(lang, name)).collect() })
    };
    known.entry(lang).or_insert_with(of).clone()
}

/// Nodes deeper than this are not walked: a recursion that follows an
/// unparsable file's tree (a C header's large table, read as statements one
/// inside another) would overflow the indexing thread's 2 MB stack.
const MAX_DEPTH: usize = 1000;

struct Walker<'a> {
    lang: Lang,
    text: &'a str,
    kinds: std::sync::Arc<Kinds>,
    containers: Vec<String>,
    /// The anonymous class whose members come next, by position, and how
    /// many bodies its own is read as.
    within: Option<(usize, usize)>,
    /// How deep the node walked is.
    depth: usize,
    /// Kotlin: whether the nearest declaration around is an `object` or a
    /// companion object, where IntelliJ draws a function as a function, not
    /// a method (`KotlinIconProvider`: only a `KtClass` parent makes one).
    in_object: bool,
    out: &'a mut Vec<Symbol>,
    anonymous: &'a mut Vec<Anonymous>,
}

impl Walker<'_> {
    /// Collects what the node at the cursor and those in it declare.
    fn walk(&mut self, cursor: &mut tree_sitter::TreeCursor, in_body: bool) {
        let mut pushed = false;
        let node = cursor.node();
        let within = self.within;
        if let Some(rule) = self.kinds.rules.get(node.kind_id() as usize).copied().flatten() {
            let from = self.out.len();
            if !(rule.top_only && in_body) {
                let names = self.names(node, rule.name);
                let kind = self.refine(node, rule.kind);
                for (name_node, name) in &names {
                    self.push(node, *name_node, name.clone(), kind, rule);
                }
                if rule.container {
                    if let Some((_, name)) = names.first() {
                        self.containers.push(name.clone());
                        pushed = true;
                    }
                }
            }
            if let Some((class, _)) = self.within.take() {
                self.anonymous[class].members.extend(from as u32..self.out.len() as u32);
            }
        }
        if self.kinds.anonymous.get(node.kind_id() as usize).is_some_and(|a| *a)
            && let Some(found) = anonymous::found(node, self.text)
        {
            let mut supers = Vec::new();
            match found.supers {
                Some(ty) if self.lang == Lang::Java => self.type_refs(ty, &mut supers),
                Some(object) => supers = self.supertypes(object),
                None => supers.extend(self.containers.last().cloned()),
            }
            let container = (!self.containers.is_empty()).then(|| self.containers.join("."));
            self.within = Some((self.anonymous.len(), found.bodies));
            self.anonymous.push(anonymous::anonymous(&found, self.text, node.end_position().row as u32, container, supers));
        }
        let outer = self.in_object;
        if self.lang == Lang::Kotlin {
            match node.kind() {
                "class_declaration" => self.in_object = is_kotlin_object(node, self.text),
                "object_declaration" | "companion_object" => self.in_object = true,
                "enum_entry" | "function_declaration" | "property_declaration" | "object_literal" | "source_file" => self.in_object = false,
                _ => {}
            }
        }
        if self.depth < MAX_DEPTH && cursor.goto_first_child() {
            self.depth += 1;
            loop {
                let child = cursor.node();
                if child.is_named() {
                    let body = self.kinds.bodies.get(child.kind_id() as usize).is_some_and(|b| *b);
                    let around = self.within;
                    if body {
                        // What a function's body declares is its own.
                        self.within = around.and_then(|(class, bodies)| Some((class, bodies.checked_sub(1)?)));
                    }
                    self.walk(cursor, in_body || body);
                    self.within = around;
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
            cursor.goto_parent();
            self.depth -= 1;
        }
        self.in_object = outer;
        if pushed {
            self.containers.pop();
        }
        self.within = within;
    }

    /// The declaration carries this modifier (`abstract`, `annotation`…).
    fn declared_with(&self, node: Node, modifier: &str) -> bool {
        let mut cursor = node.walk();
        let found = node.children(&mut cursor).any(|c| c.kind() == "modifiers" && self.text_of(c).split_whitespace().any(|m| m == modifier));
        found
    }

    fn text_of(&self, node: Node) -> &str {
        node.utf8_text(self.text.as_bytes()).unwrap_or_default()
    }

    /// Kinds the node kind alone can't tell: Swift's class_declaration covers
    /// struct / enum / extension; a function inside a class is a method.
    fn refine(&self, node: Node, kind: SymbolKind) -> SymbolKind {
        if self.lang == Lang::Swift && node.kind() == "class_declaration" {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                match child.kind() {
                    "struct" => return K::Struct,
                    "enum" => return K::Enum,
                    "extension" => return K::Extension,
                    "class" | "actor" => return K::Class,
                    _ => {}
                }
            }
        }
        // Kotlin's class_declaration covers interfaces and enum classes.
        if self.lang == Lang::Kotlin && node.kind() == "class_declaration" {
            if reread_from(node, self.text, "interface") {
                return K::Interface;
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                match child.kind() {
                    "interface" => return K::Interface,
                    "enum" | "enum_class_body" => return K::Enum,
                    _ => {}
                }
            }
        }
        if self.lang == Lang::Go && node.kind() == "type_spec" {
            let ty = node.child_by_field_name("type").map(|t| t.kind());
            return match ty {
                Some("interface_type") => K::Interface,
                Some("struct_type") => K::Struct,
                _ => K::TypeAlias,
            };
        }
        if kind == K::Function && !self.containers.is_empty() && !matches!(self.lang, Lang::C | Lang::Python) {
            return K::Method;
        }
        if self.lang == Lang::Python && kind == K::Function && !self.containers.is_empty() {
            return K::Method;
        }
        kind
    }

    fn push(&mut self, node: Node, name_node: Node, name: String, kind: SymbolKind, rule: Rule) {
        // `class A(private val x: Int)`: the keyword may follow modifiers.
        if node.kind() == "class_parameter" && binding_keyword(node, self.text).is_none() {
            return;
        }
        let quoted = self.lang == Lang::Kotlin && self.text[name_node.start_byte()..].starts_with('`');
        if name.is_empty() || !quoted && !name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '~' || c == '$') {
            return;
        }
        let pos = name_node.start_position();
        let line_start = self.text[..name_node.start_byte()].rfind('\n').map_or(0, |i| i + 1);
        let col = self.text[line_start..name_node.start_byte()].encode_utf16().count() as u32 + quoted as u32;
        let mut container = (!self.containers.is_empty()).then(|| self.containers.join("."));
        let mut name = name;
        // `A::b` defines b in A.
        if let Some((qualifier, last)) = name.rsplit_once("::") {
            let qualifier = qualifier.replace("::", ".");
            container = Some(match container {
                Some(c) => format!("{c}.{qualifier}"),
                None => qualifier,
            });
            name = last.to_owned();
        }
        let decl = self.is_declaration(node, kind, rule);
        let extended = (self.lang == Lang::Kotlin && matches!(node.kind(), "function_declaration" | "property_declaration")).then(|| self.extended(node)).flatten();
        let supers = if let Some((class, _)) = &extended {
            vec![format!("{EXTENDS}{class}")]
        } else if rule.container && kind != K::Namespace && kind != K::Module {
            self.supertypes(node)
        } else if self.lang == Lang::Kotlin && node.kind() == "type_alias" {
            // So a class extending the alias is found below what it names.
            aliased_class(self.text_of(node)).into_iter().collect()
        } else if kind.is_callable() {
            self.impl_trait(node).into_iter().collect()
        } else {
            Vec::new()
        };
        let detail = match rule.name {
            Selector => Some(selector(node, self.text)),
            _ if node.kind() == "impl_item" => node.child_by_field_name("trait").map(|t| format!("impl {}", self.text_of(t))),
            // What the Project view's class icons tell apart.
            _ if self.lang == Lang::Kotlin && is_kotlin_object(node, self.text) => Some("object".into()),
            _ if self.lang == Lang::Kotlin && node.kind() == "companion_object" => Some("companion".into()),
            _ if node.kind() == "annotation_type_declaration" => Some("annotation".into()),
            _ if self.lang == Lang::Kotlin && kind == K::Class && self.declared_with(node, "annotation") => Some("annotation".into()),
            // `fun interface`: a lambda may be passed for it.
            _ if self.lang == Lang::Kotlin && kind == K::Interface && {
                let mut cursor = node.walk();
                node.children(&mut cursor).any(|c| c.kind() == "fun")
            } => Some("fun".into()),
            _ if self.declared_with(node, "abstract") && kind == K::Class => Some("abstract".into()),
            // A Kotlin function's `suspend`, abstract, extension: its icon.
            _ if self.lang == Lang::Kotlin && node.kind() == "function_declaration" => {
                let abstract_ = self.declared_with(node, "abstract") || (kind == K::Method && decl);
                let words: Vec<&str> = [
                    (abstract_, "abstract"),
                    (self.declared_with(node, "suspend"), "suspend"),
                    (is_extension(node), "extension"),
                    (self.in_object, "in-object"),
                ]
                    .into_iter()
                    .filter_map(|(on, word)| on.then_some(word))
                    .collect();
                let words = words.into_iter().map(str::to_owned).chain(extended.map(|(_, words)| words));
                Some(words.collect::<Vec<_>>().join(" ")).filter(|words| !words.is_empty())
            }
            // A Kotlin property's `val` / `var`, for its icon.
            _ if self.lang == Lang::Kotlin && kind == K::Property => binding_keyword(node, self.text).map(|keyword| match extended {
                Some((_, words)) => format!("{keyword} extension{} {words}", if self.in_object { " in-object" } else { "" }),
                None => keyword.to_owned(),
            }),
            _ => None,
        };
        // An impl block is a container, not a symbol of its own; a bodiless
        // `struct S` is a use of the type.
        if node.kind() == "impl_item" || (decl && matches!(node.kind(), "struct_specifier" | "union_specifier" | "enum_specifier" | "class_specifier")) {
            return;
        }
        // The grammar puts a Kotlin property's accessors on lines of their
        // own next to it; they are part of it.
        let last = match (self.lang, node.kind()) {
            (Lang::Kotlin, "property_declaration") => std::iter::successors(node.next_named_sibling(), |n| n.next_named_sibling())
                .take_while(|n| matches!(n.kind(), "getter" | "setter" | "line_comment" | "multiline_comment"))
                .filter(|n| matches!(n.kind(), "getter" | "setter"))
                .last()
                .unwrap_or(node),
            _ => node,
        };
        self.out.push(Symbol { name, kind, line: pos.row as u32, col, end_line: last.end_position().row as u32, container, decl, detail, supers, deprecated: self.is_deprecated(node) });
    }

    fn is_deprecated(&self, node: Node) -> bool {
        if !matches!(self.lang, Lang::Kotlin | Lang::Java) {
            return false;
        }
        let mut cursor = node.walk();
        let modifiers = node.children(&mut cursor).find(|c| c.kind() == "modifiers");
        modifiers.is_some_and(|m| deprecation(self.text_of(m)).is_some())
            || self.lang == Lang::Java && node.prev_sibling().is_some_and(|doc| doc.kind() == "block_comment" && self.text_of(doc).starts_with("/**") && self.text_of(doc).contains("@deprecated"))
    }

    /// The class a Kotlin extension extends, by its simple name (`*` for a
    /// type parameter without a bound), and the words its [`Symbol::detail`]
    /// adds for completion: the receiver type (`on:Iterable<*>`, see
    /// [`super::extensions`]), what keeps it out of other files' reach.
    /// None for one on a function type.
    fn extended(&self, node: Node) -> Option<(String, String)> {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let receiver = children.iter().find(|c| c.kind() == "receiver_type")?;
        let mut cursor = receiver.walk();
        let ty = receiver.named_children(&mut cursor).find(|c| c.kind() != "type_modifiers")?;
        // Each type parameter and its bound.
        let mut bounds: Vec<(&str, Option<Node>)> = Vec::new();
        for list in children.iter().filter(|c| c.kind() == "type_parameters") {
            let mut cursor = list.walk();
            for parameter in list.named_children(&mut cursor) {
                let mut cursor = parameter.walk();
                let mut named = parameter.named_children(&mut cursor).skip_while(|c| c.kind() != "type_identifier");
                if let Some(name) = named.next() {
                    bounds.push((self.text_of(name), named.next()));
                }
            }
        }
        for list in children.iter().filter(|c| c.kind() == "type_constraints") {
            let mut cursor = list.walk();
            for constraint in list.named_children(&mut cursor) {
                let mut cursor = constraint.walk();
                let mut named = constraint.named_children(&mut cursor).skip_while(|c| c.kind() != "type_identifier");
                if let (Some(name), Some(bound)) = (named.next(), named.next())
                    && let Some(slot) = bounds.iter_mut().find(|(n, b)| *n == self.text_of(name) && b.is_none())
                {
                    slot.1 = Some(bound);
                }
            }
        }
        let class_of = |ty: &str| ty.split(['<', '?']).next().unwrap_or(ty).rsplit('.').next().unwrap_or(ty).trim().to_owned();
        let on = self.extended_type(ty, &bounds, 0)?;
        let class = match on.strip_prefix(':') {
            Some(bound) => bound.to_owned(),
            None => class_of(&on),
        };
        let mut words = format!("on:{on}");
        for modifier in ["private", "internal", "protected"] {
            if self.declared_with(node, modifier) {
                words.push(' ');
                words.push_str(modifier);
            }
        }
        let modifiers = children.iter().find(|c| c.kind() == "modifiers").map_or("", |c| self.text_of(*c));
        match deprecation(modifiers) {
            Some(true) => words.push_str(" hidden"),
            Some(false) => words.push_str(" deprecated"),
            None => {}
        }
        if in_function(node) {
            words.push_str(" local");
        }
        Some((class, words))
    }

    /// A type an extension's receiver has, without spaces: `*` for a type
    /// parameter, `:Bound` for one with a bound.
    fn extended_type(&self, ty: Node, bounds: &[(&str, Option<Node>)], depth: usize) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let mut cursor = ty.walk();
        match ty.kind() {
            "nullable_type" | "parenthesized_type" | "not_nullable_type" => {
                let inner = ty.named_children(&mut cursor).find(|c| !matches!(c.kind(), "quest" | "type_modifiers"))?;
                self.extended_type(inner, bounds, depth + 1)
            }
            "user_type" => {
                let names: Vec<&str> = ty.named_children(&mut cursor).filter(|c| c.kind() == "type_identifier").map(|c| self.text_of(c)).collect();
                let bound = |name: &str| bounds.iter().find(|(n, _)| *n == name).map(|(_, bound)| *bound);
                if let [name] = names[..]
                    && let Some(bound) = bound(name)
                {
                    let class = bound.and_then(|b| self.extended_type(b, bounds, depth + 1)).map(|b| b.split('<').next().unwrap_or_default().trim_start_matches(':').to_owned());
                    return Some(match class.as_deref() {
                        None | Some("*" | "Any" | "") => "*".to_owned(),
                        Some(class) => format!(":{}", class.rsplit('.').next().unwrap_or(class)),
                    });
                }
                // `kotlin.collections.Map` is Map; `Map.Entry` keeps its class.
                let from = names.iter().position(|n| n.starts_with(char::is_uppercase)).unwrap_or(names.len().checked_sub(1)?);
                let mut out = names[from..].join(".");
                let mut cursor = ty.walk();
                if let Some(list) = ty.named_children(&mut cursor).find(|c| c.kind() == "type_arguments") {
                    let mut cursor = list.walk();
                    let args = list.named_children(&mut cursor).map(|argument| {
                        let mut cursor = argument.walk();
                        let ty = argument.named_children(&mut cursor).find(|c| c.kind() != "type_projection_modifiers");
                        ty.and_then(|t| self.extended_type(t, bounds, depth + 1)).unwrap_or_else(|| "*".to_owned())
                    });
                    out.push_str(&format!("<{}>", args.collect::<Vec<_>>().join(",")));
                }
                Some(out)
            }
            _ => None,
        }
    }

    /// The supertypes a type declaration names: `extends` / `implements`
    /// clauses, Kotlin and Swift `:` lists, C++ base classes, Python bases.
    fn supertypes(&self, node: Node) -> Vec<String> {
        let mut out = Vec::new();
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            let heritage = matches!(
                child.kind(),
                "superclass" | "super_interfaces" | "extends_interfaces" | "interfaces" | "mixins" | "delegation_specifier" | "delegation_specifiers"
                    | "inheritance_specifier" | "base_class_clause" | "class_heritage" | "extends_type_clause" | "extends_clause"
                    | "implements_clause" | "protocol_reference_list" | "parameterized_arguments" | "argument_list"
            ) || (self.lang == Lang::ObjC && child.kind() == "identifier" && node.child_by_field_name("superclass") == Some(child));
            if heritage {
                self.type_refs(child, &mut out);
            }
        }
        out.dedup();
        out
    }

    /// The simple names of the types referred to under `node`, skipping
    /// type arguments and constructor arguments.
    fn type_refs(&self, node: Node, out: &mut Vec<String>) {
        match node.kind() {
            "type_identifier" | "identifier" | "simple_identifier" => {
                let name = self.text_of(node);
                if !name.is_empty() && !out.iter().any(|n| n == name) {
                    out.push(name.to_owned());
                }
            }
            "type_arguments" | "type_parameters" | "template_argument_list" | "value_arguments" | "arguments" | "keyword_argument"
            | "access_specifier" | "type_projection" | "comment" => {}
            // Dart parses `J<T>`'s argument as a `type` wrapping a `type`.
            "type" if self.lang == Lang::Dart && node.named_child(0).is_some_and(|c| c.kind() == "type") => {}
            // `a.b.C`: only C.
            "scoped_type_identifier" | "qualified_identifier" | "user_type" | "nested_type_identifier" | "member_expression" | "attribute"
            | "scoped_identifier" => {
                let mut cursor = node.walk();
                let last = node
                    .named_children(&mut cursor)
                    .filter(|c| !matches!(c.kind(), "type_arguments" | "template_argument_list"))
                    .last();
                if let Some(last) = last {
                    self.type_refs(last, out);
                }
            }
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.type_refs(child, out);
                }
            }
        }
    }

    /// The trait of the Rust `impl Trait for T` block a method is in.
    fn impl_trait(&self, node: Node) -> Option<String> {
        if self.lang != Lang::Rust {
            return None;
        }
        let list = node.parent().filter(|p| p.kind() == "declaration_list")?;
        let block = list.parent().filter(|p| p.kind() == "impl_item")?;
        let mut names = Vec::new();
        self.type_refs(block.child_by_field_name("trait")?, &mut names);
        names.pop()
    }

    fn is_declaration(&self, node: Node, kind: SymbolKind, rule: Rule) -> bool {
        match node.kind() {
            "declaration" | "field_declaration" if kind.is_callable() => true,
            "function_signature_item" | "method_declaration" if matches!(self.lang, Lang::Rust | Lang::ObjC) => true,
            "struct_specifier" | "union_specifier" | "enum_specifier" | "class_specifier" => node.child_by_field_name("body").is_none(),
            "method_declaration" if self.lang == Lang::Java => node.child_by_field_name("body").is_none(),
            "function_declaration" if self.lang == Lang::Kotlin || self.lang == Lang::Swift => {
                let mut cursor = node.walk();
                !node.named_children(&mut cursor).any(|c| c.kind() == "function_body")
            }
            "function_signature" => {
                // Dart: a bare signature (abstract or external) has no body sibling.
                let parent = node.parent().map(|p| if p.kind() == "method_signature" { p.parent().unwrap_or(p) } else { p });
                parent.is_some_and(|p| p.kind() != "function_declaration" && p.kind() != "method_declaration" || {
                    let mut cursor = p.walk();
                    !p.named_children(&mut cursor).any(|c| c.kind() == "function_body")
                })
            }
            "protocol_function_declaration" | "method_signature" | "abstract_method_signature" | "method_elem" | "method_spec" | "interface_method_definition" => true,
            _ => {
                let _ = rule;
                false
            }
        }
    }

    fn names<'t>(&self, node: Node<'t>, name: Name) -> Vec<(Node<'t>, String)> {
        let text = |n: Node| if self.lang == Lang::Kotlin { unquoted(self.text_of(n)).to_owned() } else { self.text_of(n).to_owned() };
        let one = |n: Option<Node<'t>>| n.map(|n| vec![(n, text(n))]).unwrap_or_default();
        match name {
            Field(field) => {
                // Go's const/var specs bind several names.
                let mut cursor = node.walk();
                let all: Vec<Node> = node.children_by_field_name(field, &mut cursor).collect();
                // A Dart named constructor `Foo.named` is called by its last name.
                if all.len() > 1 && node.kind() == "constructor_signature" {
                    return one(all.last().copied());
                }
                if all.len() > 1 && self.lang == Lang::Go {
                    return all.into_iter().map(|n| (n, self.text_of(n).to_owned())).collect();
                }
                let n = all.into_iter().next();
                // A Rust impl's type may be generic: `Foo<T>` names Foo.
                match n {
                    Some(n) if n.kind() == "generic_type" => one(n.child_by_field_name("type")),
                    Some(n) if n.kind() == "scoped_type_identifier" => one(n.child_by_field_name("name")),
                    other => one(other),
                }
            }
            Child(kinds) => {
                let mut cursor = node.walk();
                let found = node.children(&mut cursor).find(|c| kinds.contains(&c.kind()));
                one(found)
            }
            Declarator => self.declarator_names(node),
            Selector => {
                let mut cursor = node.walk();
                one(node.named_children(&mut cursor).find(|c| c.kind() == "identifier"))
            }
            SwiftType => match node.child_by_field_name("name") {
                Some(n) if n.kind() == "user_type" => {
                    let mut cursor = n.walk();
                    let last = n.named_children(&mut cursor).filter(|c| c.kind() == "type_identifier").last();
                    one(last)
                }
                other => one(other),
            },
            Pattern => {
                let mut cursor = node.walk();
                let mut out = Vec::new();
                for child in node.children_by_field_name("name", &mut cursor) {
                    if let Some(id) = child.child_by_field_name("bound_identifier") {
                        out.push((id, self.text_of(id).to_owned()));
                    } else if child.kind() == "simple_identifier" {
                        out.push((child, self.text_of(child).to_owned()));
                    }
                }
                out
            }
        }
    }

    /// Names in a C-style declarator: functions only for `declaration` and
    /// `field_declaration` (prototypes and methods), type names for typedefs.
    fn declarator_names<'t>(&self, node: Node<'t>) -> Vec<(Node<'t>, String)> {
        let kind = node.kind();
        let mut out = Vec::new();
        let mut cursor = node.walk();
        let declarators: Vec<Node> = match kind {
            // Kotlin / Java / ObjC hold names in child declarators.
            "property_declaration" if self.lang == Lang::Kotlin => {
                let mut c = node.walk();
                let mut found = Vec::new();
                for child in node.named_children(&mut c) {
                    if child.kind() == "variable_declaration" {
                        let mut c2 = child.walk();
                        if let Some(id) = child.named_children(&mut c2).find(|n| n.kind() == "simple_identifier") {
                            found.push((id, self.text_of(id).to_owned()));
                        }
                    }
                }
                return found;
            }
            "property_declaration" => {
                // ObjC: @property (...) int count; → struct_declaration > struct_declarator > identifier
                let mut c = node.walk();
                for child in node.named_children(&mut c) {
                    if child.kind() == "struct_declaration" {
                        let mut c2 = child.walk();
                        for d in child.named_children(&mut c2).filter(|n| n.kind() == "struct_declarator") {
                            if let Some(id) = innermost(d) {
                                out.push((id, self.text_of(id).to_owned()));
                            }
                        }
                    }
                }
                return out;
            }
            _ => node.children_by_field_name("declarator", &mut cursor).collect(),
        };
        for d in declarators {
            let is_function = contains_function_declarator(d);
            let wanted = match kind {
                "declaration" | "field_declaration" if self.lang != Lang::Java => is_function,
                _ => true,
            };
            if !wanted {
                continue;
            }
            // Java: variable_declarator name.
            let id = if d.kind() == "variable_declarator" { d.child_by_field_name("name") } else { innermost(d) };
            if let Some(id) = id {
                out.push((id, self.text_of(id).to_owned()));
            }
        }
        out
    }
}

/// What a Kotlin or Java declaration's annotations say of its use: some
/// true for `@Deprecated(…, level = DeprecationLevel.HIDDEN)`, which leaves it
/// to binaries only, some false for any other `@Deprecated`.
pub(super) fn deprecation(annotations: &str) -> Option<bool> {
    if ["DeprecationLevel.HIDDEN", "level = HIDDEN", "hiddenSince"].iter().any(|w| annotations.contains(w)) {
        return Some(true);
    }
    annotations.contains("@Deprecated").then_some(false)
}

/// Whether a Kotlin declaration is in a function's body.
fn in_function(node: Node) -> bool {
    let mut up = node.parent();
    while let Some(n) = up {
        match n.kind() {
            "function_body" | "lambda_literal" | "anonymous_initializer" => return true,
            "class_body" | "enum_class_body" | "source_file" => return false,
            _ => up = n.parent(),
        }
    }
    false
}

/// A Kotlin name without the backticks it is written in.
pub fn unquoted(name: &str) -> &str {
    name.strip_prefix('`').and_then(|n| n.strip_suffix('`')).filter(|n| !n.is_empty()).unwrap_or(name)
}

/// Whether a node declares an `object`, also one that [kotlin_reread] made a
/// class of.
pub fn is_kotlin_object(node: Node, text: &str) -> bool {
    node.kind() == "object_declaration" || reread_from(node, text, "object")
}

/// Whether a class is one that [kotlin_reread] made of an `object` or an
/// `interface`: the file still says so.
fn reread_from(node: Node, text: &str, keyword: &str) -> bool {
    let mut cursor = node.walk();
    let class = node.children(&mut cursor).find(|c| c.kind() == "class");
    node.kind() == "class_declaration" && class.is_some_and(|c| text[c.start_byte()..].starts_with(keyword))
}

/// A Kotlin `fun Receiver.name()`: a `.` before the name.
fn is_extension(node: Node) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "." => return true,
            "simple_identifier" => return false,
            _ => {}
        }
    }
    false
}

/// A Kotlin `val` / `var` declaration's keyword (a property, a local, a
/// constructor's `val x`).
pub fn binding_keyword<'a>(node: Node, text: &'a str) -> Option<&'a str> {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).find(|c| c.kind() == "binding_pattern_kind").and_then(|c| c.utf8_text(text.as_bytes()).ok());
    found.filter(|k| matches!(*k, "val" | "var"))
}

fn contains_function_declarator(node: Node) -> bool {
    let mut n = Some(node);
    while let Some(cur) = n {
        if cur.kind() == "function_declarator" {
            return true;
        }
        n = cur.child_by_field_name("declarator");
    }
    false
}

/// The name at the bottom of a declarator chain (`*(*f)(int)` → `f`).
fn innermost(node: Node) -> Option<Node> {
    let mut cur = node;
    loop {
        match cur.kind() {
            "identifier" | "field_identifier" | "type_identifier" | "qualified_identifier" | "destructor_name" | "operator_name"
            | "primitive_type" => return Some(cur),
            _ => {}
        }
        if let Some(next) = cur.child_by_field_name("declarator") {
            cur = next;
            continue;
        }
        let mut cursor = cur.walk();
        let next = cur
            .named_children(&mut cursor)
            .find(|c| matches!(c.kind(), "identifier" | "field_identifier" | "type_identifier" | "qualified_identifier" | "parenthesized_declarator" | "pointer_declarator" | "function_declarator" | "array_declarator" | "reference_declarator"));
        cur = next?;
    }
}

/// An Objective-C method's full selector, `initWithName:age:`.
pub fn selector(node: Node, text: &str) -> String {
    let mut out = String::new();
    let mut cursor = node.walk();
    let mut has_params = false;
    let mut pending: Option<String> = None;
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "identifier" => {
                if let Some(p) = pending.take() {
                    out.push_str(&p);
                }
                pending = Some(child.utf8_text(text.as_bytes()).unwrap_or_default().to_owned());
            }
            "method_parameter" => {
                has_params = true;
                if let Some(p) = pending.take() {
                    out.push_str(&p);
                }
                out.push(':');
            }
            _ => {}
        }
    }
    if let Some(p) = pending {
        if !has_params {
            out.push_str(&p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deeply_nested_tree_is_walked_without_overflowing() {
        // On an indexing thread's stack.
        let text = format!("int a = 1{};\nint after(void) {{ return 0; }}\n", " + 1".repeat(20_000));
        let symbols = std::thread::Builder::new().stack_size(2 << 20).spawn(move || declared(Lang::Cpp, &text).symbols).unwrap().join().unwrap();
        assert!(symbols.iter().any(|s| s.name == "after"));
    }

    #[test]
    fn a_big_text_parsed_again_gives_its_own_tree() {
        let text: String = (0..2000).map(|i| format!("fun f{i}() {{}}\n")).collect();
        let edited = text.replacen("fun f1000()", "val v1000 = 1", 1);
        let tree = |text: &str| parse(Lang::Kotlin, text).unwrap().root_node().to_sexp();
        let (first, other) = (tree(&text), tree(&edited));
        assert_ne!(first, other);
        assert_eq!((tree(&text), tree(&edited)), (first, other));
    }

    #[test]
    fn a_probe_declares_what_its_text_does() {
        let text = "class A {\n    val é = list(); val b = 1\n    fun f() {}\n}\n";
        let end = text.find("list()").unwrap() + "list()".len();
        let probe = probe(Lang::Kotlin, text, end);
        assert!(probe.contains("list().x; val b"));
        let at = |symbols: &[Symbol]| symbols.iter().map(|s| (s.name.clone(), s.line, s.col, s.end_line)).collect::<Vec<_>>();
        assert_eq!(at(&extract_shared(Lang::Kotlin, &probe)), at(&extract(Lang::Kotlin, &probe)));
    }

    #[test]
    fn a_delegating_class_keeps_its_body() {
        for header in ["class L : B.Item by adapter() {", "class L : Item by impl, Other by Impl(\"{\") {", "class L(a: A) : Item by a.items\n    .first()\n{", "class L : Item by lazy({ Impl() }) {"] {
            let text = format!("{header}\n    override fun onClick() {{\n        dismiss()\n    }}\n}}\nfun after() {{}}\n");
            let declared = declared(Lang::Kotlin, &text);
            let found: Vec<(&str, Option<&str>)> = declared.symbols.iter().map(|s| (s.name.as_str(), s.container.as_deref())).collect();
            assert_eq!(found, [("L", None), ("onClick", Some("L")), ("after", None)], "{header}");
            assert!(declared.symbols[0].supers.iter().any(|s| s == "Item"), "{header}");
            assert!(!declared.symbols[0].supers.iter().any(|s| s == "dismiss"), "{header}");
        }
    }

    #[test]
    fn a_reread_reads_like_a_parse_from_scratch() {
        let one = "internal data object D{i} {\n    val gap = Gap()\n}\n\nclass L{i} : Item by adapter() {\n    override fun onClick() {}\n}\n\nfun f{i}() {\n    val context = create(project)\n    (tool as Inspection).level = level\n}\n\n";
        let text: String = (0..40).map(|i| one.replace("{i}", &i.to_string())).collect();
        let mut parser = Parser::new();
        parser.set_language(&Lang::Kotlin.grammar()).unwrap();
        let first = parser.parse(&text, None).unwrap();
        let reread = kotlin_reread(&text, &first).unwrap();
        // The same rounds, each from scratch.
        let mut bytes = text.clone().into_bytes();
        let mut scratch = first;
        for _ in 0..REREAD_ROUNDS {
            let edits = misreadings(std::str::from_utf8(&bytes).unwrap(), scratch.root_node());
            if edits.is_empty() {
                break;
            }
            for (span, with) in edits {
                bytes[span.clone()].iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
                bytes[span.start..span.start + with.len()].copy_from_slice(with.as_bytes());
            }
            scratch = parser.parse(&bytes, None).unwrap();
        }
        assert!(!reread.root_node().has_error());
        assert_eq!(reread.root_node().to_sexp(), scratch.root_node().to_sexp());
    }

    #[test]
    fn kotlin_declarations_misread_as_expressions_are_reread() {
        let text = "@Composable\nprivate fun RowScope.DayHeaderLine() {\n    HorizontalDivider()\n}\n\n@Preview(widthDp = 259)\nprivate annotation class Previews\n\n/** Docs. */\n@Previews\n@Composable\nprivate fun LayoutPreview() {\n    val context = LocalContext.current\n}\n\ninternal data object Defaults {\n    val gap = Gap()\n}\n\nfun last() {}\n";
        let tree = parse(Lang::Kotlin, text).unwrap();
        let root = tree.root_node();
        let kinds: Vec<&str> = root.named_children(&mut root.walk()).map(|n| n.kind()).collect();
        assert_eq!(kinds, ["function_declaration", "class_declaration", "multiline_comment", "function_declaration", "object_declaration", "function_declaration"], "{}", root.to_sexp());
        let names: Vec<(String, SymbolKind)> = extract(Lang::Kotlin, text).into_iter().map(|s| (s.name, s.kind)).collect();
        for name in ["DayHeaderLine", "Previews", "LayoutPreview", "Defaults", "gap", "last"] {
            assert!(names.iter().any(|(n, _)| n == name), "{name}: {names:?}");
        }
        // The modifier that tells the kind stays; a visibility one goes.
        let class = root.named_child(1).unwrap();
        let modifiers = class.named_children(&mut class.walk()).find(|c| c.kind() == "modifiers").unwrap();
        assert!(text[modifiers.byte_range()].contains("annotation"), "{}", class.to_sexp());
        // A script's top-level calls are left alone.
        let script = "plugins {\n    id(\"app\")\n}\nprivate val x = 1\n";
        let tree = parse(Lang::Kotlin, script).unwrap();
        assert_eq!(tree.root_node().named_child(0).unwrap().kind(), "call_expression");
    }

    #[test]
    fn kotlin_when_conditions_in_parentheses_are_not_calls() {
        let text = "fun DpSize.layout(): Layout {\n    return when {\n        (width <= 300.dp) -> Layout.VERTICAL\n        (width <= 700.dp), (height < 10.dp) -> Layout.HORIZONTAL\n        else -> Layout.LARGE\n    }\n}\n\nfun other() {\n    val x = foo\n    (bar)\n}\n";
        let tree = parse(Lang::Kotlin, text).unwrap();
        let root = tree.root_node();
        assert!(!root.has_error(), "{}", root.to_sexp());
        let sexp = root.to_sexp();
        assert_eq!(sexp.matches("(when_entry (when_condition (parenthesized_expression").count(), 2, "{sexp}");
        // Outside a `when` nothing changes.
        assert!(glued_when_conditions(text, root).is_empty());
        let other = &text[text.find("fun other").unwrap()..];
        let tree = parse(Lang::Kotlin, other).unwrap();
        assert!(tree.root_node().to_sexp().contains("call_suffix"), "{}", tree.root_node().to_sexp());
    }

    #[test]
    fn what_javas_grammar_does_not_have() {
        let text = "import module java.sql;\nclass A {\n    void f(int a, @X String @NotNull @Size(max = 2) ... all) {}\n    void g(Object o) {\n        if (o instanceof Shape.Point(B.Of(int x), @A var y)) {}\n        switch (o) { case a.b.Box(String s) -> {} case A.B -> {} default -> {} }\n    }\n    /** {@code a ...} */\n    void h(String... b) { x.f(\"...\"); }\n}\n";
        let blanked = blank_unread(text);
        assert_eq!(blanked.len(), text.len());
        assert!(blanked.contains(&format!("@X String{}... all", " ".repeat(25))) && blanked.contains("instanceof       Point(  Of(int x),    var y)") && blanked.contains("case     Box(String s)"), "{blanked}");
        assert!(blanked.contains("case A.B ->") && blanked.contains("{@code a ...}") && blanked.starts_with("import        java.sql;"), "{blanked}");
        assert!(!parse(Lang::Java, text).unwrap().root_node().has_error());
        assert!(matches!(blank_unread("class A { void f(String... a) {} }"), std::borrow::Cow::Borrowed(_)));
    }

    /// Accessors on lines of their own are part of their property.
    #[test]
    fn kotlin_property_ends_with_its_accessors() {
        let src = "val List<Int>.empty: Boolean\n    get() = isEmpty()\n\nclass C {\n    var x = 0\n        // why\n        private set\n    var y = 1\n        get() {\n            return field\n        }\n        set(v) {\n            field = v\n        }\n    val z = 2\n}\n";
        let ends: Vec<(String, u32, u32)> = extract(Lang::Kotlin, src).into_iter().filter(|s| s.kind == SymbolKind::Property).map(|s| (s.name, s.line, s.end_line)).collect();
        assert_eq!(ends, [("empty".into(), 0, 1), ("x".into(), 4, 6), ("y".into(), 7, 13), ("z".into(), 14, 14)]);
    }

    #[test]
    fn kotlin_annotated_function_types_parse() {
        let text = "@Composable\nfun Bar(\n    icon: @Composable () -> Unit,\n    label: @Composable (() -> Unit)? = null,\n    header: @androidx.compose.runtime.Composable (ColumnScope.() -> Unit)? = null,\n    content: @Composable (desc: String) -> Unit,\n    map: Map<String, @Composable () -> Unit>,\n    @Suppress(\"x\") onClick: () -> Unit,\n) {\n    Text(\"@Ann (x)\")\n}\n";
        let blanked = blank_type_annotations(text);
        assert_eq!(blanked.len(), text.len());
        assert!(blanked.contains("icon:             () -> Unit"), "{blanked}");
        // Declaration annotations and ones followed by their arguments stay.
        assert!(blanked.starts_with("@Composable\nfun") && blanked.contains("@Suppress(\"x\")"), "{blanked}");
        assert_eq!(blanked.matches('@').count(), 3, "{blanked}");
        let tree = parse(Lang::Kotlin, text).unwrap();
        assert!(!tree.root_node().has_error(), "{}", tree.root_node().to_sexp());
        assert!(matches!(blank_type_annotations("fun f(x: Int) = 1"), std::borrow::Cow::Borrowed(_)));
    }

    /// Read as expressions by the grammar, each for a reason of its own.
    #[test]
    fn kotlin_declarations_misread_as_expressions() {
        let all = |src: &str| {
            let tree = parse(Lang::Kotlin, src).unwrap();
            assert!(!tree.root_node().has_error(), "{}", tree.root_node().to_sexp());
            names(Lang::Kotlin, src)
        };
        assert_eq!(all("data object Loading {\n    val a = 1\n}\nclass After\n"), ["class:Loading", "property:a@Loading", "class:After"]);
        // Its body reads as a lambda's; it is an object all the same.
        let nested = "object Deps {\n  @Internal\n  abstract class Bfs<V> {\n    fun seen(v: V) = v in all\n  }\n}\nfun after() {}\n";
        assert_eq!(all(nested), ["class:Deps", "class:Bfs@Deps", "method:seen@Deps.Bfs", "function:after"]);
        assert_eq!(extract(Lang::Kotlin, nested)[0].detail.as_deref(), Some("object"));
        // The standard library's, after two annotations with arguments.
        let source = "@SinceKotlin(\"1.9\")\n@WasExperimental(\n    ExperimentalTime::class,\n)\npublic interface TimeSource {\n    public fun markNow(): TimeMark\n\n    @SinceKotlin(\"1.9\")\n    public object Monotonic : TimeSource.WithComparableMarks {\n        override fun markNow(): ValueTimeMark = MonotonicTimeSource.markNow()\n    }\n\n    public companion object {}\n}\nfun after() {}\n";
        assert_eq!(all(source), ["interface:TimeSource", "method:markNow@TimeSource decl", "class:Monotonic@TimeSource", "method:markNow@TimeSource.Monotonic", "function:after"]);
        assert_eq!(extract(Lang::Kotlin, source)[0].line, 4);
        // A primary constructor on a line of its own, a comment before it.
        for between in ["", "// Doesn't clone data.\n", "/**\n * Shares it.\n */\n"] {
            let src = format!("expect open class ByteString\n{between}internal constructor(\n  data: ByteArray,\n) : Comparable<ByteString> {{\n  internal constructor(a: Int)\n  internal val data: ByteArray\n}}\nfun after() {{}}\n");
            assert_eq!(all(&src), ["class:ByteString", "property:data@ByteString", "function:after"], "{between}");
            let lines = between.matches('\n').count() as u32;
            assert_eq!(extract(Lang::Kotlin, &src)[1].line, 5 + lines);
        }
        // More than one annotation on a function type.
        let types = "fun Layout(\n    content: @Composable @UiComposable () -> Unit,\n    label:\n        @Composable\n        (Int) -> Unit,\n) {}\nfun after() {}\n";
        assert_eq!(all(types), ["function:Layout", "function:after"]);
    }

    #[test]
    fn a_syntax_error_keeps_the_declarations_around_it() {
        // nowinandroid's NiaAppState.kt with an unfinished line typed in.
        let text = "@Composable\nfun rememberNiaAppState(\n    networkMonitor: NetworkMonitor,\n    userNewsResourceRepository: UserNewsResourceRepository,\n    timeZoneMonitor: TimeZoneMonitor,\n    deepLinkKey: NavKey? = null,\n    coroutineScope: CoroutineScope = rememberCoroutineScope(),\n): NiaAppState {\n    val navigationState = rememberNavigationState(\n    val broken = (1 + )\n        startKey = ForYouNavKey(),\n        topLevelKeys = TOP_LEVEL_NAV_ITEMS.keys,\n        deepLinkKey = deepLinkKey,\n    )\n\n    NavigationTrackingSideEffect(navigationState)\n\n    return remember(\n        navigationState,\n        coroutineScope,\n        networkMonitor,\n        userNewsResourceRepository,\n        timeZoneMonitor,\n    ) {\n        NiaAppState(\n            navigationState = navigationState,\n            coroutineScope = coroutineScope,\n            networkMonitor = networkMonitor,\n            userNewsResourceRepository = userNewsResourceRepository,\n            timeZoneMonitor = timeZoneMonitor,\n        )\n    }\n}\n\n@Stable\nclass NiaAppState(\n    val navigationState: NavigationState,\n) {\n    val isOffline = 1\n}\n";
        let names: Vec<String> = extract(Lang::Kotlin, text).into_iter().map(|s| s.name).collect();
        // The parse alone loses what follows the error.
        let plain = extract_from(Lang::Kotlin, text, &parse(Lang::Kotlin, text).unwrap());
        assert!(plain.len() < names.len(), "{plain:?}");
        for name in ["rememberNiaAppState", "NiaAppState", "navigationState", "isOffline"] {
            assert!(names.iter().any(|n| n == name), "{name} missing from {names:?}");
        }
        // Positions are the text's own.
        let class = extract(Lang::Kotlin, text).into_iter().find(|s| s.name == "NiaAppState").unwrap();
        assert_eq!(class.line, 35);
        // The structure view's texts too.
        let texts = crate::index::presentation::member_texts(Lang::Kotlin, text);
        assert_eq!(texts.get(&(1, "rememberNiaAppState".to_owned())).map(String::as_str), Some("rememberNiaAppState(NetworkMonitor, UserNewsResourceRepository, TimeZoneMonitor, NavKey?, CoroutineScope): NiaAppState"));
        // A file without errors is untouched.
        assert_eq!(extract(Lang::Kotlin, "class A {\n    fun f() = 1\n}\n").len(), 2);
        let mut bytes = b"one\ntwo\r\nthree".to_vec();
        assert!(blank_line(&mut bytes, 1));
        assert_eq!(bytes, b"one\n   \r\nthree");
        assert!(!blank_line(&mut bytes, 5));
    }

    #[test]
    fn reparses_a_recent_big_file_incrementally() {
        let fresh = |lang: Lang, text: &str| {
            let mut parser = Parser::new();
            parser.set_language(&lang.grammar()).unwrap();
            parser.parse(text, None).unwrap().root_node().to_sexp()
        };
        let body: String = (0..800).map(|i| format!("    fun f{i}(x: Int): Int = x + {i}\n")).collect();
        let text = format!("class A {{\n{body}}}\n");
        assert!(text.len() > RECENT_MIN);
        assert_eq!(parse(Lang::Kotlin, &text).unwrap().root_node().to_sexp(), fresh(Lang::Kotlin, &text));
        // The same text, then edits: typed, deleted, a multi-byte char, a new line.
        let edits = [text.replacen("x + 400", "x + 4000", 1), text.replacen("x + 400", "x + 40", 1), text.replacen("f12(", "fé12(", 1), text.replacen("f12(x: Int): Int = x + 12\n", "f12(x: Int): Int =\n        x + 12\n    val y = 1\n", 1), text.clone()];
        for edited in edits {
            let tree = parse(Lang::Kotlin, &edited).unwrap();
            assert_eq!(tree.root_node().to_sexp(), fresh(Lang::Kotlin, &edited));
            assert_eq!(tree.root_node().end_byte(), edited.len());
            let names = extract_from(Lang::Kotlin, &edited, &tree).len();
            assert_eq!(names, extract(Lang::Kotlin, &edited).len());
        }
        let edit = edit_between("ab\ncd\nef", "ab\ncXd\nef").unwrap();
        assert_eq!((edit.start_byte, edit.old_end_byte, edit.new_end_byte), (4, 4, 5));
        assert_eq!((edit.start_position.row, edit.start_position.column), (1, 1));
        assert!(edit_between(&"a".repeat(10_000), "b").is_none());
    }

    fn names(lang: Lang, src: &str) -> Vec<String> {
        extract(lang, src)
            .into_iter()
            .map(|s| {
                let mut out = format!("{}:{}", s.kind.label(), s.name);
                if let Some(c) = s.container {
                    out = format!("{out}@{c}");
                }
                if s.decl {
                    out.push_str(" decl");
                }
                out
            })
            .collect()
    }

    #[test]
    fn c_and_cpp() {
        let c = names(Lang::C, "#define MAX 3\nint add(int a, int b);\nstatic int add(int a, int b) { int local = 1; return a + b; }\nstruct S { int x; };\ntypedef struct S S_t;\nenum E { A, B };\nint counter = 0;\n");
        assert_eq!(c, ["macro:MAX", "function:add decl", "function:add", "struct:S", "type alias:S_t", "enum:E", "enum member:A", "enum member:B"]);
        let cpp = names(Lang::Cpp, "namespace ns { class Foo { public: void bar(); int x; }; }\nvoid ns::Foo::bar() {}\ntemplate<typename T> T id(T t) { return t; }\nusing Alias = int;\n");
        assert_eq!(cpp, ["namespace:ns", "class:Foo@ns", "method:bar@ns.Foo decl", "function:bar@ns.Foo", "function:id", "type alias:Alias"]);
    }

    #[test]
    fn objc() {
        let src = "@interface Foo : NSObject\n- (instancetype)initWithName:(NSString *)name age:(int)age;\n+ (void)shared;\n@property (nonatomic) int count;\n@end\n@implementation Foo\n- (void)run:(int)x { }\n@end\n@protocol P\n- (void)go;\n@end\nint cfunc(int a) { return a; }\n";
        let syms = extract(Lang::ObjC, src);
        let init = syms.iter().find(|s| s.name == "initWithName").unwrap();
        assert_eq!(init.detail.as_deref(), Some("initWithName:age:"));
        assert_eq!(init.container.as_deref(), Some("Foo"));
        assert_eq!(
            names(Lang::ObjC, src),
            ["class:Foo", "method:initWithName@Foo decl", "method:shared@Foo decl", "property:count@Foo", "class:Foo", "method:run@Foo", "protocol:P", "method:go@P decl", "function:cfunc"]
        );
    }

    #[test]
    fn rust() {
        let src = "mod m { pub fn inner() {} }\npub struct Point { x: i32 }\nimpl Point { pub fn len(&self) -> i32 { let y = 1; 0 } }\nimpl<T> Display for Wrapper<T> { fn fmt(&self) {} }\ntrait Shape { fn area(&self) -> f64; }\nenum E { A }\nconst N: u8 = 1;\nmacro_rules! m { () => {} }\nextern \"C\" { fn c_add(a: i32) -> i32; }\n";
        assert_eq!(
            names(Lang::Rust, src),
            ["module:m", "method:inner@m", "struct:Point", "field:x@Point", "method:len@Point", "method:fmt@Wrapper", "trait:Shape", "method:area@Shape decl", "enum:E", "enum member:A@E", "constant:N", "macro:m", "function:c_add decl"]
        );
    }

    #[test]
    fn go_java_kotlin() {
        assert_eq!(
            names(Lang::Go, "package p\ntype Point struct { X int }\ntype Shape interface { Area() float64 }\nfunc (p Point) Len() int { x := 1; return x }\nfunc Add(a, b int) int { return a + b }\nconst A, B = 1, 2\n"),
            ["struct:Point", "field:X", "interface:Shape", "method:Area decl", "method:Len", "function:Add", "constant:A", "constant:B"]
        );
        assert_eq!(
            names(Lang::Java, "package a; public class Foo { private int x, y; public native int nat(int a); Foo() {} void bar() { int local = 0; } interface I { void m(); } enum E { A } }"),
            ["class:Foo", "field:x@Foo", "field:y@Foo", "method:nat@Foo decl", "constructor:Foo@Foo", "method:bar@Foo", "interface:I@Foo", "method:m@Foo.I decl", "enum:E@Foo", "enum member:A@Foo.E"]
        );
        assert_eq!(
            names(Lang::Kotlin, "package a.b\nclass Foo {\n  external fun nat(x: Int): Int\n  fun bar() { val local = 1 }\n  val p = 1\n}\nobject O\nfun top(): Int = 1\ntypealias T = Int\n"),
            ["class:Foo", "method:nat@Foo decl", "method:bar@Foo", "property:p@Foo", "class:O", "function:top", "type alias:T"]
        );
    }

    #[test]
    fn swift_dart_v() {
        assert_eq!(
            names(Lang::Swift, "class Foo: NSObject { func bar(x: Int) {} \n var p = 1 }\nstruct S { let a: Int }\nprotocol P { func go() }\nenum E { case a }\nextension Foo { func baz() {} }\nfunc add(_ a: Int) -> Int { a }\n"),
            ["class:Foo", "method:bar@Foo", "property:p@Foo", "struct:S", "property:a@S", "protocol:P", "method:go@P decl", "enum:E", "enum member:a@E", "extension:Foo", "method:baz@Foo", "function:add"]
        );
        assert_eq!(
            names(Lang::Dart, "class Foo extends Bar { int x = 0; void run() { var y = 1; } Foo.named(); }\nint top(int a) => a;\nexternal int twice(int x);\nenum E { a }\nmixin M {}\n"),
            ["class:Foo", "field:x@Foo", "method:run@Foo", "constructor:named@Foo", "function:top", "function:twice decl", "enum:E", "enum member:a@E", "class:M"]
        );
        assert_eq!(
            names(Lang::V, "module main\npub fn add(a int, b int) int { return a }\nstruct Point { x int }\nfn (p Point) len() int { return 0 }\nenum Color { red }\ninterface Shape { area() f64 }\nconst pi = 3.14\ntype MyInt = int\n"),
            ["function:add", "struct:Point", "field:x@Point", "function:len", "enum:Color", "enum member:red@Color", "interface:Shape", "method:area@Shape decl", "constant:pi", "type alias:MyInt"]
        );
    }

    #[test]
    fn js_ts_python() {
        assert_eq!(
            names(Lang::TypeScript, "export class Foo { bar(): void {} }\nfunction add(a: number) { const local = 1; return a }\nconst handler = () => 1;\ninterface I { m(): void }\ntype T = string;\nenum E { A }\n"),
            ["class:Foo", "method:bar@Foo", "function:add", "variable:handler", "interface:I", "method:m@I decl", "type alias:T", "enum:E"]
        );
        assert_eq!(names(Lang::Python, "class A:\n    def m(self):\n        pass\ndef f():\n    pass\n"), ["class:A", "method:m@A", "function:f"]);
    }
}

#[cfg(test)]
mod kotlin_kinds {
    use super::*;

    #[test]
    fn kotlin_functions_keep_their_flavor() {
        let src = "suspend fun load() {}\nfun String.shout() = uppercase()\ninterface Repo {\n    fun all(): List<Int>\n    suspend fun sync(): Boolean\n    fun size() = 0\n}\nabstract class Base {\n    abstract fun Int.twice(): Int\n    fun plain() {}\n}\n";
        let got: Vec<String> = extract(Lang::Kotlin, src).into_iter().filter(|s| s.kind.is_callable()).map(|s| format!("{}:{}", s.name, s.detail.unwrap_or_default())).collect();
        assert_eq!(got, ["load:suspend", "shout:extension on:String", "all:abstract", "sync:abstract suspend", "size:", "twice:abstract extension on:Int", "plain:"]);
    }

    #[test]
    fn kotlin_extensions_keep_their_receiver() {
        let src = "fun <T, R> Iterable<T>.map(transform: (T) -> R): List<R> = x\npublic inline fun <T : Any, C : MutableCollection<in T>> Iterable<T?>.to(d: C): C = d\nfun <T : Comparable<T>> Iterable<T>.max(): T = x\nfun <T> T.takes() where T : CharSequence, T : Any {}\nfun <T> T.let() {}\nfun Map.Entry<String, out List<Int>>.a() {}\nprivate fun kotlin.String?.b() {}\ninternal val <T> Array<T>.last: Int get() = 1\nvar @A Foo.c: Int\nfun (() -> Int).d() {}\nfun <S, T : S> Iterable<T>.reduce() {}\n@Deprecated(\"\", level = DeprecationLevel.HIDDEN)\nfun Int.e() {}\n@Deprecated(\"\")\nfun Int.f() {}\nclass Duration {\n    companion object {\n        val Int.seconds: Duration get() = x\n    }\n}\n";
        let got: Vec<String> = extract(Lang::Kotlin, src).into_iter().filter(|s| !s.kind.is_type()).map(|s| format!("{}|{}|{}", s.name, s.supers.join(","), s.detail.unwrap_or_default())).collect();
        assert_eq!(
            got,
            [
                "map|ext:Iterable|extension on:Iterable<*>",
                "to|ext:Iterable|extension on:Iterable<*>",
                "max|ext:Iterable|extension on:Iterable<:Comparable>",
                "takes|ext:CharSequence|extension on::CharSequence",
                "let|ext:*|extension on:*",
                "a|ext:Entry|extension on:Map.Entry<String,List<Int>>",
                "b|ext:String|extension on:String private",
                "last|ext:Array|val extension on:Array<*> internal",
                "c|ext:Foo|var extension on:Foo",
                "d||extension",
                "reduce|ext:Iterable|extension on:Iterable<*>",
                "e|ext:Int|extension on:Int hidden",
                "f|ext:Int|extension on:Int deprecated",
                "seconds|ext:Int|val extension in-object on:Int",
            ]
        );
    }

    #[test]
    fn kotlin_functions_in_objects_are_marked() {
        let src = "object Util {
    fun a() {}
    suspend fun b() {}
}
class C {
    fun c() {}
    companion object {
        fun d() {}
    }
}
";
        let got: Vec<String> = extract(Lang::Kotlin, src).into_iter().filter(|s| s.kind.is_callable()).map(|s| format!("{}:{}", s.name, s.detail.unwrap_or_default())).collect();
        assert_eq!(got, ["a:in-object", "b:suspend in-object", "c:", "d:in-object"]);
    }

    #[test]
    fn kotlin_properties_keep_val_or_var() {
        let src = "val top = 1\nclass A(val id: Int, var name: String, plain: Int, private val dao: Dao, @Ann override var x: Int) {\n    var count = 0\n    private val items: List<Int> get() = emptyList()\n}\n";
        let got: Vec<String> = extract(Lang::Kotlin, src).into_iter().filter(|s| s.kind == SymbolKind::Property).map(|s| format!("{}:{}", s.name, s.detail.unwrap_or_default())).collect();
        assert_eq!(got, ["top:val", "id:val", "name:var", "dao:val", "x:var", "count:var", "items:val"]);
    }

    #[test]
    fn a_blanked_java_text_parses_as_from_scratch() {
        let text = "class A {\n  void f() {\n    foo(\"x\n  }\n  int b;\n  void g() {\n    a.b(\n  }\n}\n";
        let tree = parse_fresh(Lang::Java, text).unwrap();
        // One line blanked, with an error left, then both.
        let one = text.replace("    foo(\"x", "          ");
        let both = one.replace("    a.b(", "        ");
        let first = parse_blanked(Lang::Java, text, &tree, &one).unwrap();
        let second = parse_blanked(Lang::Java, &one, &first, &both).unwrap();
        for (parsed, of) in [(&first, &one), (&second, &both)] {
            assert_eq!(parsed.root_node().to_sexp(), parse_fresh(Lang::Java, of).unwrap().root_node().to_sexp());
        }
        assert!(!second.root_node().has_error());
    }

    #[test]
    fn kinds_and_tags() {
        let src = "package a\npublic sealed interface Map<K> { }\npublic enum class Mode { A, B }\nannotation class Exp\nabstract class Base\ninternal object Utils { }\nclass Plain\n";
        let got: Vec<String> = extract(Lang::Kotlin, src).into_iter().filter(|s| s.kind.is_type()).map(|s| format!("{}:{}:{}", s.kind.label(), s.name, s.detail.unwrap_or_default())).collect();
        assert_eq!(got, ["interface:Map:", "enum:Mode:", "class:Exp:annotation", "class:Base:abstract", "class:Utils:object", "class:Plain:"]);
    }
}



