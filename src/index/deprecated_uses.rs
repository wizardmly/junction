//! Where Kotlin and Java code uses what is `@Deprecated`, and what IntelliJ
//! says there: the Kotlin compiler's `DEPRECATION` (`FirDeprecationChecker`)
//! and the inspections "Deprecated API usage" and "Usage of API marked for
//! removal" for Java (`DeprecationInspection`, `MarkedForRemovalInspection`).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use tree_sitter::{Node, Tree};

use super::extract_method::children;
use super::kotlin_signature::{arguments, closing};
use super::kotlin_syntax::{Used, references};
use super::lang::Lang;
use super::nav::{self, Target};
use super::presentation::{CompletionText, completion_texts, squash};
use super::store::{FileEntry, ProjectIndex};
use super::symbols::{self, Symbol, SymbolKind};
use super::overloads::{self, Scope};
use super::{extensions, hierarchy, implicit_receivers, nested_types, sources};
use crate::domain::{imports, java_in_kotlin};

/// A name that means something deprecated, or that overrides it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeprecatedUse {
    pub range: Range<usize>,
    pub message: String,
    /// Kotlin's `DeprecationLevel.ERROR`, Java's `forRemoval`.
    pub error: bool,
    /// The name of a declaration overriding something deprecated.
    pub overrides: bool,
}

/// Those of the Kotlin or Java file at `path`, in order. `index` gives the
/// project's for one name at a time, None to give up.
pub fn uses<'i, G: std::ops::Deref<Target = ProjectIndex>>(index: impl Fn() -> Option<G> + 'i, path: &str, text: &str) -> Option<Vec<DeprecatedUse>> {
    let lang = if path.ends_with(".java") { Lang::Java } else { Lang::Kotlin };
    let _keeping = super::file_facts::keep(text);
    let mut finder = Finder { path, lang, text, tree: None, names: HashMap::new(), declared: HashMap::new(), files: HashMap::new() };
    let mut out = Vec::new();
    let names = match lang {
        Lang::Java => finder.java_names(),
        _ => references(text, path.ends_with(".kts")).into_iter().filter(|r| r.used != Used::Import).map(|r| (r.range, !r.called && r.used != Used::Type)).collect(),
    };
    for (range, property) in names {
        let index = index()?;
        if let Some(found) = finder.at(&index, range, property) {
            out.push(found);
        }
    }
    let index = index()?;
    out.extend(finder.overridden(&index));
    out.sort_by_key(|one| one.range.start);
    Some(out)
}

struct Finder<'a> {
    path: &'a str,
    lang: Lang,
    text: &'a str,
    tree: Option<Option<Tree>>,
    /// Whether something deprecated has the name, for one that may be a
    /// Java getter's property too.
    names: HashMap<(&'a str, bool), bool>,
    /// By where a declaration is, and whether it is used as a property.
    declared: HashMap<(String, u32, u32, bool), Option<Said>>,
    files: HashMap<String, Option<Arc<Source>>>,
}

/// A file with deprecated declarations.
struct Source {
    text: String,
    tree: Tree,
}

/// What a declaration's deprecation says where it is used.
#[derive(Clone)]
struct Said {
    message: String,
    error: bool,
}

impl<'a> Finder<'a> {
    fn tree(&mut self) -> Option<Tree> {
        self.tree.get_or_insert_with(|| symbols::parse(self.lang, self.text)).clone()
    }

    /// The names a Java file uses.
    fn java_names(&mut self) -> Vec<(Range<usize>, bool)> {
        let Some(tree) = self.tree() else { return Vec::new() };
        let mut out = Vec::new();
        let mut cursor = tree.walk();
        loop {
            let node = cursor.node();
            // What an `import` or `package` names isn't told about.
            let skipped = matches!(node.kind(), "package_declaration" | "import_declaration");
            if matches!(node.kind(), "identifier" | "type_identifier") && !cursor.field_name().is_some_and(|field| field == "name" && node.parent().is_some_and(|p| declares(p.kind()))) {
                out.push((node.byte_range(), false));
            }
            if !skipped && cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return out;
                }
            }
        }
    }

    /// The deprecated declaration the name in `range` means, when it can
    /// only mean deprecated ones.
    fn target<'i>(&mut self, index: &'i ProjectIndex, range: &Range<usize>, property: bool) -> Option<(String, &'i FileEntry, &'i Symbol)> {
        let word = self.text[range.clone()].trim_matches('`');
        let maybe = *self.names.entry((word, property)).or_insert_with(|| {
            let any = |name: &str| index.symbols_named(name).any(|(_, e, s)| s.deprecated && matches!(e.lang, Lang::Kotlin | Lang::Java));
            any(word) || property && java_in_kotlin::getters(word).iter().any(|getter| any(getter))
        });
        if !maybe {
            return None;
        }
        let found = |target: &Target| {
            let entry = index.file(&target.path)?;
            let symbol = entry.symbols.iter().find(|s| s.line == target.line && s.col == target.col)?;
            let symbol = deprecated(entry, symbol)?;
            (!has_actual(index, &target.path, symbol)).then_some((entry, symbol))
        };
        let targets = nav::definitions_until(index, self.path, self.lang, self.text, range.start, &mut |targets| !targets.iter().any(|target| found(target).is_some()));
        // Those that may be meant are all deprecated.
        let first = targets.first()?;
        if !targets.iter().all(|target| found(target).is_some()) {
            return None;
        }
        if !targets.iter().all(|target| self.is_certain(index, range, target)) {
            return None;
        }
        let (entry, symbol) = found(first)?;
        if symbol.kind.is_type() && !self.text[..range.start].ends_with('.') && self.is_type_parameter(range.start, word) {
            return None;
        }
        // A parameter or variable of the name.
        if super::locals::resolve(self.lang, self.text, range.start).is_some_and(|local| first.path != self.path || nav::position(self.text, local.decl) != (first.line, first.col)) {
            return None;
        }
        Some((first.path.clone(), entry, symbol))
    }

    fn at(&mut self, index: &ProjectIndex, range: Range<usize>, property: bool) -> Option<DeprecatedUse> {
        let (path, entry, symbol) = self.target(index, &range, property)?;
        let word = self.text[range.clone()].trim_matches('`');
        let property = (property && entry.lang == Lang::Java && symbol.kind.is_callable() && word != symbol.name).then_some(word);
        let said = self.said(index, &path, entry, symbol, property)?;
        if self.lang == Lang::Java && path == self.path && same_outermost(entry, symbol, self.text, range.start) {
            return None;
        }
        if self.is_quiet(range.start, said.error, false) {
            return None;
        }
        Some(DeprecatedUse { range, message: said.message, error: said.error, overrides: false })
    }

    /// The declarations that override something deprecated: the Kotlin
    /// compiler's `OVERRIDE_DEPRECATION`, which an override that is
    /// deprecated itself doesn't get, and the Java inspections' "Overrides
    /// deprecated method", which by default leaves out an abstract one of a
    /// class that isn't deprecated.
    fn overridden(&mut self, index: &ProjectIndex) -> Vec<DeprecatedUse> {
        let declared = symbols::declared(self.lang, self.text);
        let mut out = Vec::new();
        for symbol in &declared.symbols {
            let member = matches!(symbol.kind, SymbolKind::Method | SymbolKind::Property) && symbol.container.is_some();
            if !member || self.lang == Lang::Kotlin && symbol.deprecated {
                continue;
            }
            let property = self.lang == Lang::Kotlin && symbol.kind == SymbolKind::Property;
            if !self.named_deprecated(index, &symbol.name, property) {
                continue;
            }
            let Some(at) = crate::domain::rename::offset_of(self.text, symbol.line, symbol.col) else { continue };
            if self.lang == Lang::Kotlin && !self.says_override(at) {
                continue;
            }
            let Some((_, targets)) = hierarchy::super_targets(index, self.path, self.text, &declared, symbol.line) else { continue };
            let said = targets.iter().find_map(|target| {
                let entry = index.file(&target.path)?;
                let above = entry.symbols.iter().find(|s| s.line == target.line && s.col == target.col && s.deprecated)?;
                self.override_of(index, &target.path, entry, above)
            });
            let Some(said) = said else { continue };
            if !self.is_quiet(at, said.error, true) {
                out.push(DeprecatedUse { range: at..at + symbol.name.len(), message: said.message, error: said.error, overrides: true });
            }
        }
        out
    }

    /// Whether something deprecated has the name `word`, or for a property
    /// the name of a Java getter of it.
    fn named_deprecated(&self, index: &ProjectIndex, word: &str, property: bool) -> bool {
        let any = |name: &str| index.symbols_named(name).any(|(_, e, s)| s.deprecated && matches!(e.lang, Lang::Kotlin | Lang::Java));
        any(word) || property && java_in_kotlin::getters(word).iter().any(|getter| any(getter))
    }

    /// Whether the declaration named at `at` is written `override`.
    fn says_override(&mut self, at: usize) -> bool {
        let Some(tree) = self.tree() else { return false };
        let declaration = std::iter::successors(tree.root_node().descendant_for_byte_range(at, at), |n| n.parent())
            .find(|n| matches!(n.kind(), "function_declaration" | "property_declaration" | "class_parameter"));
        let text = self.text;
        declaration.is_some_and(|d| {
            // A parameter's modifiers may stand in it unwrapped.
            let head = modifiers(d).map_or_else(|| &text[d.start_byte()..at], |m| &text[m.byte_range()]);
            head.split_whitespace().any(|word| word == "override")
        })
    }

    /// What to say at an override of the deprecated `above`.
    fn override_of(&mut self, index: &ProjectIndex, path: &str, entry: &FileEntry, above: &Symbol) -> Option<Said> {
        let source = self.source(index, path, entry)?;
        if self.lang == Lang::Kotlin {
            let message = "This declaration overrides a deprecated member but is not marked as deprecated itself. Add the '@Deprecated' annotation or suppress the diagnostic.";
            return Some(Said { message: message.to_owned(), error: false });
        }
        let class = above.container.clone()?;
        let outer = class.rsplit('.').next().unwrap_or(&class);
        if above.decl && !entry.symbols.iter().any(|s| s.kind.is_type() && s.name == outer && s.deprecated) {
            return None;
        }
        let package = sources::package(&source.text).unwrap_or_default();
        let class = if package.is_empty() { class } else { format!("{package}.{class}") };
        let removal = entry.lang == Lang::Java && said_in_java(index, entry.lang, &source, above).is_some_and(|said| said.error);
        let what = if removal { "method that is deprecated and marked for removal" } else { "deprecated method" };
        Some(Said { message: format!("Overrides {what} in '{class}'"), error: removal })
    }

    /// The parsed file at `path`, read once.
    fn source(&mut self, index: &ProjectIndex, path: &str, entry: &FileEntry) -> Option<Arc<Source>> {
        if let Some(source) = self.files.get(path) {
            return source.clone();
        }
        let source = index.read_text(path).and_then(|text| Some(Arc::new(Source { tree: symbols::parse(entry.lang, &text)?, text: text.to_string() })));
        self.files.insert(path.to_owned(), source.clone());
        source
    }

    /// Whether `word` at `at` is a type parameter of what is around it.
    fn is_type_parameter(&mut self, at: usize, word: &str) -> bool {
        let Some(tree) = self.tree() else { return false };
        let names = |around: Node| children(around).into_iter().find(|c| c.kind() == "type_parameters").is_some_and(|list| type_parameters(list, self.text).contains(&word));
        std::iter::successors(tree.root_node().descendant_for_byte_range(at, at), |n| n.parent()).any(names)
    }

    /// Whether the name can only be the declaration at `target`, which Go to
    /// Declaration may offer for having the name alone: what the name is on
    /// is known to have it, or the file sees it.
    fn is_certain(&self, index: &ProjectIndex, range: &Range<usize>, target: &Target) -> bool {
        let (lang, text, start) = (self.lang, self.text, range.start);
        let Some((entry, source)) = index.file(&target.path).zip(index.read_text(&target.path)) else { return false };
        let Some(symbol) = entry.symbols.iter().find(|s| s.line == target.line && s.col == target.col) else { return false };
        let word = text[range.clone()].trim_matches('`');
        let before = &text[..nav::code_before(text, start)];
        let on = nav::qualifier(text, start);
        let accessed = before.ends_with('.') || before.ends_with("::") && on.is_some();
        // `a.b.C` of `a.b.C.d`.
        let written = before.strip_suffix('.').map_or("", |b| &b[b.rfind(|c: char| !(nav::is_word_char(c) || c == '.')).map_or(0, |i| i + 1)..]);
        let is_lowercase = |part: &str| part.starts_with(|c: char| c.is_ascii_lowercase());
        let receivers = || nav::member_receivers(index, lang, text, start).unwrap_or_default();
        let around = || implicit_receivers::classes(index, lang, text, start);
        let package = sources::package(&source).unwrap_or_default();
        if symbol.kind.is_type() || symbol.kind == SymbolKind::Constructor {
            let class = if symbol.kind.is_type() { nested_types::path_of(symbol) } else { symbol.container.clone().unwrap_or_default() };
            let outer = class.rsplit_once('.').map(|(outer, _)| outer);
            let holder = [package.replace('.', "/")].into_iter().chain(outer.map(|o| o.replace('.', "/"))).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
            // `a.b.C`.
            if !written.is_empty() && written.split('.').all(is_lowercase) {
                return written == holder.replace('/', ".");
            }
            if target.path == self.path || nav::jvm_type_scopes(lang, text, start, word).into_iter().flatten().any(|p| p == holder) {
                return true;
            }
            return match outer.map(|o| o.rsplit('.').next().unwrap_or(o)) {
                Some(outer) if accessed => on.is_some_and(|(q, _)| q.rsplit('.').next() == Some(outer)),
                Some(outer) => around().iter().any(|class| class == outer),
                None => holder.is_empty() && facts_package(lang, text).is_empty(),
            };
        }
        let scope = || Scope::of(text).level(word, symbol, &source) < Scope::UNKNOWN;
        if symbol.supers.iter().any(|s| s.starts_with(symbols::EXTENDS)) {
            let on_value = if accessed {
                !extensions::value_types(index, text, start, &receivers()).is_empty()
            } else if let Some((left, _)) = overloads::infix(text, range) {
                super::kotlin_types::type_ending(index, text, left).is_some()
            } else {
                !around().is_empty() || before.ends_with("::")
            };
            return on_value && match symbol.container.as_deref() {
                Some(container) => scope() || around().iter().any(|class| nav::owned_by(Some(container), class)),
                None => scope(),
            };
        }
        let Some(container) = symbol.container.as_deref() else {
            return if accessed { on.is_some_and(|(q, _)| lang == Lang::Java && nav::is_facade(index, &target.path, &q) || q == package) } else { scope() };
        };
        let owned = |classes: Vec<String>| {
            let class = container.strip_suffix(".Companion").unwrap_or(container);
            classes.iter().any(|c| nav::owned_by(Some(container), c) || nav::owned_by(Some(class), c))
        };
        if accessed {
            // `a.b.C.d`, not of another package's `C`.
            let class = written.rsplit('.').next().is_some_and(|c| !is_lowercase(c));
            let named: Vec<&str> = written.split('.').take_while(|part| class && is_lowercase(part)).collect();
            return (named.is_empty() || named.join(".") == package) && owned(receivers());
        }
        if let Some((left, _)) = (lang == Lang::Kotlin).then(|| overloads::infix(text, range)).flatten() {
            return super::kotlin_types::type_ending(index, text, left).is_some_and(|ty| owned(nav::with_supers(index, super::kotlin_types::class_name(&ty))));
        }
        owned(around()) || scope()
    }

    fn said(&mut self, index: &ProjectIndex, path: &str, entry: &FileEntry, symbol: &Symbol, property: Option<&str>) -> Option<Said> {
        let key = (path.to_owned(), symbol.line, symbol.col, property.is_some());
        if let Some(known) = self.declared.get(&key) {
            return known.clone();
        }
        let source = self.source(index, path, entry);
        let said = source.and_then(|source| match self.lang {
            Lang::Java => said_in_java(index, entry.lang, &source, symbol),
            _ => said_in_kotlin(entry, &source, symbol, property),
        });
        self.declared.insert(key, said.clone());
        said
    }

    /// Whether the code at `at` asked not to be told: by an annotation, in
    /// Java also in what is deprecated itself.
    fn is_quiet(&mut self, at: usize, error: bool, overriding: bool) -> bool {
        let Some(tree) = self.tree() else { return false };
        let text = self.text;
        let suppresses = |words: &str| {
            let of = |ids: &[&str]| ids.iter().any(|id| words.to_ascii_lowercase().contains(&format!("\"{id}\"")));
            match self.lang {
                Lang::Java if words.contains("SuppressWarnings") => of(&["all", if error { "removal" } else { "deprecation" }]),
                Lang::Java => !error && !overriding && symbols::deprecation(words).is_some(),
                _ if overriding => words.contains("Suppress") && of(&["override_deprecation", "warnings"]),
                _ => words.contains("Suppress") && (of(&[if error { "deprecation_error" } else { "deprecation" }]) || !error && of(&["warnings"])),
            }
        };
        let mut node = tree.root_node().descendant_for_byte_range(at, at);
        while let Some(around) = node {
            let mut annotated: Vec<Node> = Vec::new();
            for child in children(around) {
                match child.kind() {
                    "modifiers" => annotated.extend(children(child)),
                    "file_annotation" => annotated.push(child),
                    _ => {}
                }
            }
            // `@Suppress("DEPRECATION") a.b()`, a parameter's own.
            for before in children(around).into_iter().rev().skip_while(|c| c.end_byte() > at) {
                match before.kind() {
                    "annotation" => annotated.push(before),
                    "parameter_modifiers" => annotated.extend(children(before)),
                    _ => break,
                }
            }
            // An accessor on its own line stands next to its property.
            if matches!(around.kind(), "getter" | "setter") {
                let property = std::iter::successors(around.prev_named_sibling(), |n| n.prev_named_sibling()).find(|n| !matches!(n.kind(), "getter" | "setter") && !n.kind().ends_with("comment"));
                annotated.extend(property.filter(|p| p.kind() == "property_declaration").and_then(modifiers).into_iter().flat_map(children));
            }
            annotated.retain(|a| a.kind().ends_with("annotation"));
            if annotated.iter().any(|a| suppresses(&text[a.byte_range()])) {
                return true;
            }
            // `symbols::parse` may have blanked a class's annotation.
            let name = (around.kind() == "class_declaration" && self.lang == Lang::Kotlin).then(|| children(around).into_iter().find(|c| c.kind() == "type_identifier")).flatten();
            if name.is_some_and(|name| suppresses(&text[around.start_byte()..name.start_byte()])) {
                return true;
            }
            if self.lang == Lang::Java && !error && !overriding && is_javadoc_deprecated(around, text) {
                return true;
            }
            node = around.parent();
        }
        false
    }
}

/// The deprecated Kotlin declaration that the name in `range` of the Kotlin
/// file at `path` means: its file and symbol.
pub(super) fn kotlin_target<'i>(index: &'i ProjectIndex, path: &str, text: &str, range: &Range<usize>, property: bool) -> Option<(String, &'i FileEntry, &'i Symbol)> {
    let _keeping = super::file_facts::keep(text);
    let mut finder = Finder { path, lang: Lang::Kotlin, text, tree: None, names: HashMap::new(), declared: HashMap::new(), files: HashMap::new() };
    finder.target(index, range, property).filter(|(_, entry, _)| entry.lang == Lang::Kotlin)
}

/// The declaration whose deprecation the use of `symbol` is told about: its
/// own, or for a constructor its class's.
fn deprecated<'e>(entry: &'e FileEntry, symbol: &'e Symbol) -> Option<&'e Symbol> {
    if symbol.deprecated {
        return Some(symbol);
    }
    let class = symbol.container.as_deref().filter(|_| symbol.kind == SymbolKind::Constructor)?;
    entry.symbols.iter().find(|s| s.deprecated && s.kind.is_type() && nested_types::path_of(s) == class)
}

/// Whether a multiplatform library's `expect` has the JVM's `actual`, whose
/// deprecation counts then: `kotlin.jvm.Synchronized` has none.
fn has_actual(index: &ProjectIndex, path: &str, symbol: &Symbol) -> bool {
    let is = |path: &str, symbol: &Symbol, word| index.read_text(path).is_some_and(|text| overloads::modified(&text, symbol, word));
    if !path.ends_with(".kt") || !is(path, symbol, "expect") {
        return false;
    }
    let package = |path: &str| index.read_text(path).and_then(|text| sources::package(&text).map(str::to_owned));
    let own = package(path);
    index
        .symbols_named(&symbol.name)
        .any(|(other, e, s)| e.lang == Lang::Kotlin && s.container == symbol.container && s.supers.first() == symbol.supers.first() && !s.deprecated && is(other, s, "actual") && package(other) == own)
}

/// Kinds of nodes whose `name` declares something.
fn declares(kind: &str) -> bool {
    kind.ends_with("_declaration") || kind.ends_with("_declarator") || kind.ends_with("_parameter") || matches!(kind, "enum_constant" | "resource" | "type_pattern" | "instanceof_expression")
}

fn is_javadoc_deprecated(node: Node, text: &str) -> bool {
    node.kind().ends_with("_declaration") && node.prev_sibling().is_some_and(|doc| doc.kind() == "block_comment" && text[doc.byte_range()].starts_with("/**") && text[doc.byte_range()].contains("@deprecated"))
}

/// The package the file is in, empty for none.
fn facts_package(lang: Lang, text: &str) -> String {
    super::file_facts::of(lang, text).header().package.clone()
}

/// Whether `at` is in the class at the top of the file that `symbol` is in.
fn same_outermost(entry: &FileEntry, symbol: &Symbol, text: &str, at: usize) -> bool {
    let line = nav::position(text, at).0;
    entry.symbols.iter().any(|top| top.container.is_none() && top.kind.is_type() && [line, symbol.line].iter().all(|l| (top.line..=top.end_line).contains(l)))
}

/// The names in `<T, R : A>`.
fn type_parameters<'t>(list: Node, text: &'t str) -> Vec<&'t str> {
    let name = |p: Node| children(p).into_iter().find(|c| matches!(c.kind(), "type_identifier" | "identifier" | "simple_identifier")).map(|n| &text[n.byte_range()]);
    children(list).into_iter().filter(|c| c.kind() == "type_parameter").filter_map(name).collect()
}

fn modifiers(node: Node) -> Option<Node> {
    children(node).into_iter().find(|c| c.kind() == "modifiers")
}

/// The declaration of `symbol`, and its annotations and modifiers.
pub(super) fn declaration<'t>(tree: &'t Tree, text: &'t str, symbol: &Symbol) -> Option<(Node<'t>, &'t str)> {
    let at = crate::domain::rename::offset_of(text, symbol.line, symbol.col)?;
    let mut node = tree.root_node().descendant_for_byte_range(at, at)?;
    while !(node.kind().ends_with("_declaration") || matches!(node.kind(), "enum_constant" | "enum_entry" | "class_parameter" | "companion_object" | "type_alias")) || node.kind() == "variable_declaration" {
        node = node.parent()?;
    }
    let modifiers = modifiers(node);
    Some((node, modifiers.map_or("", |m| &text[m.byte_range()])))
}

/// `''{0}'' is deprecated` of `JavaErrorBundle`.
fn said_in_java(index: &ProjectIndex, lang: Lang, source: &Source, symbol: &Symbol) -> Option<Said> {
    static SINCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bsince\s*=\s*"([^"]+)""#).unwrap());
    static FOR_REMOVAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bforRemoval\s*=\s*true\b").unwrap());
    let (node, modifiers) = declaration(&source.tree, &source.text, symbol)?;
    if lang == Lang::Kotlin && symbols::deprecation(modifiers) == Some(true) {
        return None;
    }
    let (since, error) = match modifiers.find("@Deprecated").filter(|_| lang == Lang::Java) {
        Some(at) => {
            let arguments = &modifiers[at + "@Deprecated".len()..];
            let arguments = if arguments.trim_start().starts_with('(') { &arguments[..closing(arguments, arguments.find('(')?)?] } else { "" };
            (SINCE.captures(arguments).map(|c| c[1].to_owned()), FOR_REMOVAL.is_match(arguments))
        }
        None => (None, false),
    };
    let mut name = symbol.name.clone();
    if symbol.kind.is_type() {
        let package = sources::package(&source.text).filter(|p| !p.is_empty()).map(|p| format!("{p}.")).unwrap_or_default();
        name = format!("{package}{}", nested_types::path_of(symbol));
    } else if symbol.kind.is_callable() && node.parent().is_none_or(|body| body.kind() != "annotation_type_body") {
        let types: Vec<String> = match lang {
            Lang::Java => children(node.child_by_field_name("parameters")?)
                .into_iter()
                .filter(|p| p.kind().ends_with("_parameter") && p.kind() != "receiver_parameter")
                .map(|p| {
                    let variadic = if p.kind() == "spread_parameter" { "..." } else { "" };
                    let ty = p.child_by_field_name("type").or_else(|| children(p).into_iter().find(|c| !matches!(c.kind(), "modifiers" | "variable_declarator")));
                    format!("{}{variadic}", ty.map_or_else(String::new, |ty| qualified(index, &source.text, node, &source.text[ty.byte_range()])))
                })
                .collect(),
            _ => super::overloads::parameters(lang, &source.text, symbol)?.into_iter().map(|p| qualified(index, &source.text, node, &as_java(&p.ty))).collect(),
        };
        name = format!("{name}({})", types.join(", "));
    }
    let since = since.map(|since| format!(" since version {since}")).unwrap_or_default();
    Some(Said { message: format!("'{name}' is deprecated{since}{}", if error { " and marked for removal" } else { "" }), error })
}

/// The Kotlin type of a parameter as Java sees it, most of the time.
fn as_java(ty: &str) -> String {
    static VARIANCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(in|out) ").unwrap());
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(Any|Int|Char|Mutable(?:List|Set|Map|Collection))\b\??").unwrap());
    let primitive = match ty {
        "Int" => "int",
        "Long" => "long",
        "Short" => "short",
        "Byte" => "byte",
        "Char" => "char",
        "Float" => "float",
        "Double" => "double",
        "Boolean" => "boolean",
        _ => "",
    };
    if !primitive.is_empty() {
        return primitive.to_owned();
    }
    let ty = VARIANCE.replace_all(ty, |m: &regex::Captures| if &m[1] == "in" { "? super " } else { "? extends " });
    let ty = KNOWN.replace_all(&ty, |m: &regex::Captures| match &m[1] {
        "Any" => "Object".to_owned(),
        "Int" => "Integer".to_owned(),
        "Char" => "Character".to_owned(),
        mutable => mutable.trim_start_matches("Mutable").to_owned(),
    });
    let mut out = String::new();
    for (i, c) in ty.char_indices() {
        // `A?`, not the `?` of `<? super A>`.
        if c != '?' || ty[i + 1..].starts_with(' ') {
            out.push(c);
        }
    }
    out
}

/// The Java type `ty` of the method `node`, its classes with their packages.
fn qualified(index: &ProjectIndex, text: &str, node: Node, ty: &str) -> String {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@?[A-Za-z_$][\w$.]*").unwrap());
    let header = imports::header(text);
    let own = header.package.clone();
    let generic = |name: &str| std::iter::successors(Some(node), |n| n.parent()).any(|n| children(n).into_iter().filter(|c| c.kind() == "type_parameters").any(|list| type_parameters(list, text).contains(&name)));
    NAME.replace_all(&squash(ty), |found: &regex::Captures| {
        let name = &found[0];
        let first = name.split('.').next().unwrap_or(name);
        if !first.starts_with(|c: char| c.is_ascii_uppercase()) || generic(first) {
            return name.to_owned();
        }
        if let Some((_, import)) = header.imports.iter().find(|(n, _)| n == first) {
            return format!("{}{name}", import.strip_suffix(first).unwrap_or_default());
        }
        let packages: Vec<String> = index.symbols_named(first).filter(|(_, e, s)| s.kind.is_type() && matches!(e.lang, Lang::Java | Lang::Kotlin)).filter_map(|(path, _, s)| Some((index.read_text(path)?, s))).map(|(text, s)| [sources::package(&text).unwrap_or_default().to_owned()].into_iter().chain(s.container.clone()).collect::<Vec<_>>().join(".")).collect();
        let in_scope = |p: &&String| **p == own || *p == "java.lang" || p.starts_with(&format!("{own}.")) || header.wildcards.contains(p);
        match packages.iter().find(in_scope) {
            Some(package) if !package.is_empty() => format!("{package}.{name}"),
            _ => name.to_owned(),
        }
    })
    .into_owned()
}

/// `''{0}'' is deprecated.{1}` of `FirErrorsDefaultMessages`.
fn said_in_kotlin(entry: &FileEntry, source: &Source, symbol: &Symbol, property: Option<&str>) -> Option<Said> {
    let (node, modifiers) = declaration(&source.tree, &source.text, symbol)?;
    let (mut error, mut message) = (false, Some("Deprecated in Java".to_owned()));
    if entry.lang == Lang::Kotlin {
        if symbols::deprecation(modifiers) != Some(false) {
            return None;
        }
        error = ["DeprecationLevel.ERROR", "level = ERROR", "errorSince"].iter().any(|w| modifiers.contains(w));
        message = reason(modifiers);
    }
    let message = message.filter(|m| !m.trim().is_empty()).map(|m| format!(" {m}{}", if m.ends_with(['.', '!', '?', ',', ';', ':']) { "" } else { "." })).unwrap_or_default();
    let shown = match property {
        Some(property) => {
            let setter = java_in_kotlin::setter(&symbol.name);
            let settable = entry.symbols.iter().any(|s| s.name == setter && s.container == symbol.container);
            let ty = completion_texts(Lang::Java, &source.text, Some(symbol.line)).remove(&(symbol.line, symbol.name.clone())).and_then(|t| t.in_kotlin).map(|(_, ty)| format!(": {ty}"));
            format!("{} {property}{}", if settable { "var" } else { "val" }, ty.unwrap_or_default())
        }
        None => kotlin_declaration(entry.lang, source, node, modifiers, symbol)?,
    };
    Some(Said { message: format!("'{shown}' is deprecated.{message}"), error })
}

/// The text of the `message` of a Kotlin `@Deprecated`.
fn reason(modifiers: &str) -> Option<String> {
    let at = modifiers.find("@Deprecated")?;
    let open = at + modifiers[at..].find('(')?;
    let arguments = arguments(modifiers, open + 1..closing(modifiers, open)?);
    let (_, value) = arguments.iter().find(|(name, _)| name.as_deref() == Some("message")).or(arguments.first().filter(|(name, _)| name.is_none()))?;
    string_value(&modifiers[value.clone()])
}

/// The value of a string expression of literals: `"a" + """b"""`.
pub(super) fn string_value(expression: &str) -> Option<String> {
    let (mut out, mut rest) = (String::new(), expression.trim());
    loop {
        if let Some(raw) = rest.strip_prefix("\"\"\"") {
            let end = raw.find("\"\"\"")?;
            out.push_str(&raw[..end]);
            rest = &raw[end + 3..];
        } else {
            let mut chars = rest.strip_prefix('"')?.char_indices();
            loop {
                match chars.next()? {
                    (i, '"') => {
                        rest = &rest[i + 2..];
                        break;
                    }
                    (_, '\\') => match chars.next()?.1 {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        c => out.push(c),
                    },
                    // A template: what it is isn't known.
                    (i, '$') if rest[i + 2..].starts_with(|c: char| c == '{' || c.is_alphabetic()) => return None,
                    (_, c) => out.push(c),
                }
            }
        }
        rest = rest.trim_start();
        match rest.strip_prefix('+') {
            Some(more) => rest = more.trim_start(),
            None => return rest.is_empty().then_some(out),
        }
    }
}

/// A declaration as the Kotlin compiler names it in messages
/// (`FirDiagnosticRenderers.SYMBOL`): `fun String.size(a: Int): Int`,
/// `val x: Int`, `class A : Any`.
fn kotlin_declaration(lang: Lang, source: &Source, node: Node, modifiers: &str, symbol: &Symbol) -> Option<String> {
    use SymbolKind as S;
    let word = |w: &str| modifiers.split_whitespace().any(|m| m == w);
    let mut out = String::new();
    for modifier in ["expect", "actual", "static", "inner", "data", "suspend"] {
        if word(modifier) {
            out.push_str(modifier);
            out.push(' ');
        }
    }
    let name = &symbol.name;
    let row = symbol.line;
    let shown = || completion_texts(lang, &source.text, Some(row)).remove(&(row, name.clone())).unwrap_or_default();
    let typed = |ty: Option<String>| ty.map(|ty| format!(": {ty}")).unwrap_or_default();
    let generics = |t: &CompletionText| if t.type_params.is_empty() { String::new() } else { format!("<{}> ", t.type_params.join(", ")) };
    let detail = symbol.detail.as_deref().unwrap_or_default();
    if symbol.kind == S::TypeAlias {
        return Some(source.text[node.byte_range()].find("typealias").map(|at| squash(&source.text[node.start_byte() + at..node.end_byte()]))?);
    }
    if symbol.kind.is_type() {
        let kind = match symbol.kind {
            S::Interface if detail == "annotation" => "annotation class",
            S::Interface => "interface",
            S::Enum => "enum class",
            _ if detail == "annotation" => "annotation class",
            _ if matches!(detail, "object" | "companion") => "object",
            _ => "class",
        };
        let supers = if symbol.supers.is_empty() { if detail == "annotation" { "Annotation".to_owned() } else { "Any".to_owned() } } else { symbol.supers.join(", ") };
        return Some(format!("{out}{kind} {name} : {supers}"));
    }
    if lang == Lang::Java {
        if symbol.kind == S::EnumMember {
            return Some(format!("enum entry {name}{}", typed(symbol.container.as_deref().map(|c| c.rsplit('.').next().unwrap_or(c).to_owned()))));
        }
        if symbol.kind == S::Constructor {
            let types = children(node.child_by_field_name("parameters")?).into_iter().filter(|p| p.kind().ends_with("_parameter") && p.kind() != "receiver_parameter");
            let types: Vec<String> = types.map(|p| java_in_kotlin::parameter(&source.text[p.byte_range()])).collect();
            return Some(format!("constructor({}): {name}", types.join(", ")));
        }
        let text = shown();
        let (params, ty) = text.in_kotlin.clone().unzip();
        return Some(match params.flatten() {
            Some(params) => format!("{out}fun {}{name}{params}{}", generics(&text), typed(ty)),
            None => format!("{out}field {name}{}", typed(ty)),
        });
    }
    let text = shown();
    let receiver = text.receiver.as_deref().map(|r| format!("{r}.")).unwrap_or_default();
    Some(match symbol.kind {
        S::EnumMember => format!("enum entry {name}{}", typed(symbol.container.as_deref().map(|c| c.rsplit('.').next().unwrap_or(c).to_owned()))),
        kind if kind.is_callable() => format!("{out}fun {}{receiver}{name}{}{}", generics(&text), text.params.as_deref().unwrap_or("()"), typed(text.ty.clone())),
        _ => format!("{out}{} {}{receiver}{name}{}", if detail.starts_with("var") { "var" } else { "val" }, generics(&text), typed(text.ty.clone())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::nav::tests::project;

    /// What is said of each name, `!` for errors.
    fn said(files: &[(&str, &str)]) -> Vec<String> {
        let (path, text) = files[files.len() - 1];
        let (dir, index) = project(files);
        let found = uses(|| Some(&index), path, text).unwrap();
        assert_eq!(uses(|| None::<&ProjectIndex>, path, text), None);
        std::fs::remove_dir_all(&dir).ok();
        found.into_iter().map(|one| format!("{}{} {}", if one.error { "!" } else { "" }, &text[one.range], one.message)).collect()
    }

    const OLD: &str = "package a\n\n@Deprecated(\"Use area()\", ReplaceWith(\"area()\"))\nfun size(width: Int, height: Int = 1): Int = width\n@Deprecated(\"Gone.\", level = DeprecationLevel.ERROR)\nfun gone() = 1\n@Deprecated(message = \"Old \" + \"one\")\nclass Figure(val name: String)\n\
                       class Shape {\n    @Deprecated(\"\")\n    var label: String = \"\"\n    @Deprecated(\"Not said\", level = DeprecationLevel.HIDDEN)\n    fun hidden() {}\n    fun size() = 1\n}\n@Deprecated(\"x\")\nfun String.cut(): String = this\n";
    const JAVA: &str = "package a;\n\npublic class Old {\n    /** @deprecated since long */\n    public String getName() { return \"\"; }\n    @Deprecated(since = \"9\", forRemoval = true)\n    public Old(int i, String s) {}\n    @Deprecated\n    public static int COUNT = 1;\n    @Deprecated(since = \"3\")\n    public static <T> void run(java.util.List<T> list, Old[] old, int... more) {}\n}\n";

    #[test]
    fn overriding_something_deprecated_is_told() {
        let base = "package a\n\nabstract class Base {\n    @Deprecated(\"x\")\n    open fun old() {}\n    @Deprecated(\"x\")\n    open val size: Int = 0\n    @Deprecated(\"x\")\n    abstract fun gone()\n    open fun fine() {}\n}\n";
        let kotlin = "package a\n\nclass Sub : Base() {\n    override fun old() {}\n    override val size: Int = 1\n    @Deprecated(\"x\")\n    override fun gone() {}\n    override fun fine() {}\n}\nclass Quiet : Base() {\n    @Suppress(\"OVERRIDE_DEPRECATION\")\n    override fun old() {}\n    override fun gone() {}\n}\n";
        let message = "This declaration overrides a deprecated member but is not marked as deprecated itself. Add the '@Deprecated' annotation or suppress the diagnostic.";
        assert_eq!(said(&[("a/Base.kt", base), ("a/Sub.kt", kotlin)]), [format!("old {message}"), format!("size {message}"), format!("gone {message}")]);

        let old = "package a;\n\npublic abstract class Old {\n    @Deprecated\n    public void old() {}\n    @Deprecated(forRemoval = true)\n    public void gone() {}\n    @Deprecated\n    public abstract void later();\n}\n";
        let java = "package a;\n\nclass Sub extends Old {\n    @Deprecated\n    public void old() {}\n    public void gone() {}\n    public void later() {}\n}\n@SuppressWarnings(\"deprecation\")\nclass Quiet extends Old {\n    public void old() {}\n    public void later() {}\n}\n";
        assert_eq!(said(&[("a/Old.java", old), ("a/Sub.java", java)]), ["old Overrides deprecated method in 'a.Old'", "!gone Overrides method that is deprecated and marked for removal in 'a.Old'"]);
    }

    #[test]
    fn kotlin_says_what_its_compiler_says() {
        let text = "package a\n\nimport a.Figure\n\nfun use(shape: Shape, old: Old) {\n    size(1, 2)\n    shape.size()\n    shape.label = \"b\".cut()\n    val figure: Figure = Figure(\"\")\n    gone()\n    shape.hidden()\n    old.name\n    Old(1, \"\")\n    Old.COUNT\n    val size = 1\n    print(size)\n    unknown.label\n}\n";
        let found = said(&[("a/Old.kt", OLD), ("a/Old.java", JAVA), ("a/Use.kt", text)]);
        let expected = [
            "size 'fun size(width: Int, height: Int = ...): Int' is deprecated. Use area().",
            "label 'var label: String' is deprecated.",
            "cut 'fun String.cut(): String' is deprecated. x.",
            "Figure 'class Figure : Any' is deprecated. Old one.",
            "Figure 'class Figure : Any' is deprecated. Old one.",
            "!gone 'fun gone(): Int' is deprecated. Gone.",
            "name 'val name: String!' is deprecated. Deprecated in Java.",
            "Old 'constructor(i: Int, s: String!): Old' is deprecated. Deprecated in Java.",
            "COUNT 'static field COUNT: Int' is deprecated. Deprecated in Java.",
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn java_says_what_the_inspection_says() {
        let text = "package b;\n\nimport a.Old;\nimport a.OldKt;\n\nclass Use<Figure> {\n    Figure figure;\n    void f(Old old) {\n        old.getName();\n        new Old(1, \"\");\n        int COUNT = Old.COUNT + 1;\n        Old.run(null, null, 1);\n        OldKt.size(1, COUNT);\n        a.c.Figure other; a.c.Late late;\n        b.c.Old.run(null, null, 1);\n    }\n    @SuppressWarnings(\"deprecation\")\n    void g(Old old) {\n        old.getName();\n        new Old(1, \"\");\n    }\n    @Deprecated\n    void h(Old old) { old.getName(); }\n    void i() { h(null); }\n}\n";
        let found = said(&[("a/Old.kt", OLD), ("a/Old.java", JAVA), ("a/c/Figure.java", "package a.c;\n\n@Deprecated\npublic class Figure {}\n"), ("a/Late.java", "package a;\n\n@Deprecated\npublic class Late {}\n"), ("b/Use.java", text)]);
        let expected = [
            "getName 'getName()' is deprecated",
            "!Old 'Old(int, String)' is deprecated since version 9 and marked for removal",
            "COUNT 'COUNT' is deprecated",
            "run 'run(java.util.List<T>, a.Old[], int...)' is deprecated since version 3",
            "size 'size(int, int)' is deprecated",
            "Figure 'a.c.Figure' is deprecated",
            "!Old 'Old(int, String)' is deprecated since version 9 and marked for removal",
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn suppressed_where_written() {
        let text = "package a\n\n@Suppress(\"DEPRECATION\")\nval a: Figure\n    get() = Figure(\"\")\n\nfun f(@Suppress(\"DEPRECATION\") figure: Figure) {\n    @Suppress(\"DEPRECATION\") size(1)\n    size(2)\n}\n\n@Suppress(\"DEPRECATION\", \"DEPRECATION_ERROR\")\nfun g() = gone() + size(1)\n\n@Suppress(\"DEPRECATION\")\nfun h() = gone()\n";
        let found = said(&[("a/Old.kt", OLD), ("a/Use.kt", text)]);
        assert_eq!(found, ["size 'fun size(width: Int, height: Int = ...): Int' is deprecated. Use area().", "!gone 'fun gone(): Int' is deprecated. Gone."]);
    }
}
