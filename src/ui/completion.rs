//! The editor's completion popup over the code index (IntelliJ's basic
//! completion): autopopup while typing an identifier or after `.`, and
//! Ctrl+Space. The composition root of the completion feature: it builds
//! the index code model and runs the use case off the main thread.

use std::rc::Rc;

use gpui_kit::component::input::{CompletionProvider, Rope, RopeExt as _};
use gpui_kit::{App, AppContext as _, Entity, Task, Window};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionItemLabelDetails, CompletionResponse, CompletionTextEdit, CompletionTriggerKind,
    InsertTextFormat, TextEdit,
};

use crate::domain::completion::{CandidateKind, Scope};
use crate::index::java_semicolon::{self, Semicolon};
use crate::index::service::CodeIndex;
use crate::infra::index_code_model::IndexCodeModel;
use crate::usecase::{complete_code, complete_doc};

/// Android Studio's kind icons left of each completion item.
pub fn init(cx: &mut App) {
    cx.set_global(gpui_kit::component::input::CompletionKindIcons(Rc::new(|item| item_icon(item).map(Into::into))));
}

/// Where an index item keeps its type's icon: (class flavor, Kotlin).
const TYPE_ICON: &str = "junction_type_icon";

/// A type's own icon (a Kotlin class, an `object`, an abstract class), as
/// IntelliJ's `KotlinIconProvider` and the Project view draw it; else the
/// item kind's.
fn item_icon(item: &CompletionItem) -> Option<crate::ui::as_icons::AsIcon> {
    use crate::ui::as_icons as icons;
    let typed = item.data.as_ref().and_then(|d| d.get(TYPE_ICON)).and_then(|v| serde_json::from_value::<(crate::ui::project_view::ClassIcon, bool)>(v.clone()).ok());
    if let Some((flavor, kotlin)) = typed {
        return Some(crate::ui::project_view::class_icon(flavor, kotlin));
    }
    match item.data.as_ref().and_then(|d| d.get(FLAVOR_ICON)).and_then(|v| v.as_str()) {
        Some("field-value") => Some(icons::FIELD_VALUE),
        Some("field-variable") => Some(icons::FIELD_VARIABLE),
        Some("value") => Some(icons::VALUE),
        Some("function") => Some(icons::FUNCTION),
        Some("suspend-function") => Some(icons::SUSPEND_FUNCTION),
        Some("suspend-method") => Some(icons::SUSPEND_METHOD),
        Some("method-abstract") => Some(icons::METHOD_ABSTRACT),
        Some("abstract-extension-function") => Some(icons::ABSTRACT_EXTENSION_FUNCTION),
        _ => item.kind.and_then(kind_icon),
    }
}

/// Where an index item keeps the icon its flavor picks.
const FLAVOR_ICON: &str = "junction_flavor_icon";

/// The icon IntelliJ's `KotlinIconProvider` picks for a Kotlin `val` /
/// `var` or a `suspend`, abstract or extension function, when it isn't the
/// kind's: a property's `val` is FIELD_VAL, a local `val` VAL (a local
/// `var` the platform's Variable); an extension function is a Function
/// (an abstract one ABSTRACT_EXTENSION_FUNCTION); a `suspend` member is
/// SUSPEND_METHOD, a top-level one SUSPEND_FUNCTION; an abstract member
/// the platform's abstract method.
fn flavor_icon(kind: CandidateKind, f: crate::domain::completion::Flavor) -> Option<&'static str> {
    Some(match kind {
        CandidateKind::Property => match f.read_only? {
            true => "field-value",
            false => "field-variable",
        },
        CandidateKind::Local if f.read_only == Some(true) => "value",
        CandidateKind::Function | CandidateKind::Method if f.extension => if f.is_abstract { "abstract-extension-function" } else { "function" },
        CandidateKind::Method if f.suspend => "suspend-method",
        CandidateKind::Method if f.is_abstract => "method-abstract",
        CandidateKind::Function if f.suspend => "suspend-function",
        _ => return None,
    })
}

/// What an index item's icon needs beyond its kind.
fn icon_data(flavor: Option<(crate::ui::project_view::ClassIcon, bool)>, candidate: &crate::domain::completion::Candidate) -> Option<serde_json::Value> {
    if let Some(f) = flavor.and_then(|f| serde_json::to_value(f).ok()) {
        return Some(serde_json::json!({ TYPE_ICON: f }));
    }
    flavor_icon(candidate.kind, candidate.flavor).map(|icon| serde_json::json!({ FLAVOR_ICON: icon }))
}

/// The declaration of a type candidate, for its icon: (flavor, Kotlin).
fn type_flavor(index: &crate::index::store::ProjectIndex, c: &crate::domain::completion::Candidate) -> Option<(crate::ui::project_view::ClassIcon, bool)> {
    // A type parameter isn't the class of its name.
    if c.scope == Scope::Local || !matches!(c.kind, CandidateKind::Class | CandidateKind::Interface | CandidateKind::Enum | CandidateKind::Constructor) {
        return None;
    }
    let owned = |s: &crate::index::symbols::Symbol| match (&c.owner, s.container.as_deref()) {
        (Some(owner), Some(container)) => container == owner || container.ends_with(&format!(".{owner}")),
        (Some(_), None) => false,
        (None, _) => true,
    };
    let types: Vec<_> = index.symbols_named(&c.name).filter(|(_, _, s)| s.kind.is_type()).collect();
    let (_, entry, symbol) = types.iter().find(|(_, _, s)| owned(s)).or_else(|| types.first())?;
    Some((crate::ui::project_view::class_kind(symbol), entry.lang == crate::index::lang::Lang::Kotlin))
}

fn kind_icon(kind: CompletionItemKind) -> Option<crate::ui::as_icons::AsIcon> {
    use crate::ui::as_icons as icons;
    Some(match kind {
        CompletionItemKind::CLASS | CompletionItemKind::STRUCT | CompletionItemKind::CONSTRUCTOR => icons::CLASS,
        CompletionItemKind::INTERFACE => icons::INTERFACE,
        CompletionItemKind::ENUM => icons::ENUM,
        CompletionItemKind::FUNCTION => icons::FUNCTION,
        CompletionItemKind::METHOD => icons::METHOD,
        CompletionItemKind::FIELD | CompletionItemKind::ENUM_MEMBER => icons::FIELD,
        CompletionItemKind::PROPERTY => icons::PROPERTY,
        CompletionItemKind::VARIABLE => icons::VARIABLE,
        CompletionItemKind::VALUE => icons::PARAMETER,
        CompletionItemKind::CONSTANT => icons::CONSTANT,
        CompletionItemKind::MODULE => icons::PACKAGE,
        CompletionItemKind::TYPE_PARAMETER => icons::TYPE_ALIAS,
        // Live and postfix templates.
        CompletionItemKind::SNIPPET => icons::TEMPLATE,
        _ => return None,
    })
}

pub struct IndexCompletion {
    pub index: Entity<CodeIndex>,
    /// The edited file, as the index keys it.
    pub path: String,
    /// The index alone, not the file's language server (which would take
    /// the text it's given as the file's).
    pub index_only: bool,
    /// Set while typing shouldn't pop completion up (the editor's rename
    /// in place); Ctrl+Space still opens it.
    pub quiet: Rc<std::cell::Cell<bool>>,
}

/// Completion in a code fragment typed outside its file (Evaluate
/// Expression's field): the fragment is completed as if written at the
/// start of a line of `context` (the paused frame's line), so the locals
/// and members in scope there are offered; the edits come back in the
/// fragment's own positions.
pub struct FragmentCompletion {
    pub inner: IndexCompletion,
    pub context: String,
    /// Where the fragment goes in `context`.
    pub at: usize,
}

impl CompletionProvider for FragmentCompletion {
    fn completions(&self, rope: &Rope, offset: usize, trigger: CompletionContext, window: &mut Window, cx: &mut App) -> Task<anyhow::Result<CompletionResponse>> {
        let fragment = rope.to_string();
        let at = self.at.min(self.context.len());
        let combined = Rope::from_str(&format!("{}{fragment}\n{}", &self.context[..at], &self.context[at..]));
        let task = self.inner.completions(&combined, at + offset, trigger, window, cx);
        let rope = rope.clone();
        let len = fragment.len();
        cx.background_spawn(async move {
            let CompletionResponse::Array(items) = task.await? else { return Ok(CompletionResponse::Array(Vec::new())) };
            let back = |p: lsp_types::Position| combined.position_to_offset(&p).checked_sub(at).filter(|o| *o <= len).map(|o| rope.offset_to_position(o));
            let items = items
                .into_iter()
                .filter_map(|mut item| {
                    if let Some(CompletionTextEdit::Edit(edit)) = &mut item.text_edit {
                        edit.range = lsp_types::Range { start: back(edit.range.start)?, end: back(edit.range.end)? };
                    }
                    // An import would go into the file, not the fragment.
                    item.additional_text_edits = None;
                    Some(item)
                })
                .collect();
            Ok(CompletionResponse::Array(items))
        })
    }

    fn is_completion_trigger(&self, offset: usize, new_text: &str, cx: &mut App) -> bool {
        self.inner.is_completion_trigger(offset, new_text, cx)
    }
}

impl CompletionProvider for IndexCompletion {
    fn completions(&self, rope: &Rope, offset: usize, trigger: CompletionContext, _: &mut Window, cx: &mut App) -> Task<anyhow::Result<CompletionResponse>> {
        let text = rope.to_string();
        if self.path.ends_with(".xml") {
            return Task::ready(Ok(CompletionResponse::Array(xml_value_completions(&self.index, &self.path, &text, offset, rope, cx))));
        }
        if let Some(items) = catalog_completions(&self.index.read(cx).catalogs.read().unwrap(), &self.path, &text, offset, rope) {
            return Task::ready(Ok(CompletionResponse::Array(items)));
        }
        // `R.string.`: the project's resources.
        if let Some(items) = CodeIndex::lang_of(&self.path, &text).and_then(|lang| super::resource_completion::completions(self.index.read(cx), lang, &self.path, &text, offset, rope)) {
            return Task::ready(Ok(CompletionResponse::Array(items)));
        }
        if crate::index::groovy_scripts::is_groovy_script(&self.path) {
            return Task::ready(Ok(CompletionResponse::Array(groovy_completions(&self.index.read(cx).index.read().unwrap(), &text, offset, rope))));
        }
        let Some(lang) = CodeIndex::lang_of(&self.path, &text) else { return Task::ready(Ok(CompletionResponse::Array(Vec::new()))) };
        let explicit = trigger.trigger_kind == CompletionTriggerKind::INVOKED;
        // The colon of a type, not yet of `x::name`.
        if !explicit && text[..offset].ends_with(':') && !text[..offset].ends_with("::") {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }
        // In a KDoc or Javadoc comment: the names it has, from the index.
        if crate::index::doc_completion::is_in(lang, &text, offset) {
            let (index, path, rope) = (self.index.read(cx).index.clone(), self.path.clone(), rope.clone());
            return cx.background_spawn(async move {
                let Ok(index) = index.read() else { return Ok(CompletionResponse::Array(Vec::new())) };
                Ok(CompletionResponse::Array(doc_items(&index, lang, &path, &text, offset, explicit, &rope)))
            });
        }
        // Those only a comment pops up at.
        if !explicit && text[..offset].ends_with(['@', '#']) {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }
        // A language server for the file answers first; without one, or
        // when it doesn't answer in time, the index does.
        let server = if self.index_only { Task::ready(None) } else { self.index.read(cx).server_completions(self.path.clone(), text.clone(), offset, cx) };
        // At a Kotlin call's argument: its parameters, as named arguments.
        let named = (lang == crate::index::lang::Lang::Kotlin)
            .then(|| crate::domain::named_arguments::site(&text, offset))
            .flatten()
            .map(|site| {
                let code = self.index.read(cx);
                (code.go_to(self.path.clone(), text.clone(), site.call.name_at, cx), code.reader(), site)
            });
        let index = self.index.read(cx).index.clone();
        let path = self.path.clone();
        let rope = rope.clone();
        // `expr.nn`: postfix templates, where an editor can expand them.
        let templates_expand = !self.index_only;
        let postfix = templates_expand && matches!(lang, crate::index::lang::Lang::Kotlin | crate::index::lang::Lang::Java);
        cx.background_spawn(async move {
            let named = match named {
                Some((targets, reader, site)) => named_argument_items(targets.await, &path, &reader, &site, &text, offset, &rope),
                None => Vec::new(),
            };
            let postfix = match index.read() {
                Ok(index) if postfix => postfix_items(&index, lang, &text, offset, &rope),
                _ => Vec::new(),
            };
            // Compose's live templates are listed where Compose is on.
            let compose = lang == crate::index::lang::Lang::Kotlin && index.read().is_ok_and(|index| crate::index::compose::compose_file(&index.modules, &path, &text));
            if let Some(items) = server.await {
                let items = named.into_iter().chain(server_items(lang, &text, offset, explicit, &rope, items, postfix, compose)).collect();
                return Ok(CompletionResponse::Array(if explicit { items } else { unless_meaningless(items, &text, offset, &rope) }));
            }
            let (found, flavors) = {
                let Ok(index) = index.read() else { return Ok(CompletionResponse::Array(Vec::new())) };
                let model = IndexCodeModel::new(&index, lang, &path);
                let found = complete_code::complete(&model, &text, offset, explicit, IndexCodeModel::import_style(lang));
                let flavors: Vec<_> = found.items.iter().map(|c| type_flavor(&index, &c.candidate)).collect();
                (found, flavors)
            };
            let range = lsp_types::Range { start: rope.offset_to_position(found.replace.start), end: rope.offset_to_position(found.replace.end) };
            // A call is followed by `(` already: complete the name alone.
            // The popup highlights this many leading characters of each name.
            let typed = text[found.replace.clone()].to_owned();
            // After `"$name` comes text.
            let template = found.template;
            let follows = if template.is_some() { "" } else { text[offset..].trim_start() };
            let call_follows = follows.starts_with('(');
            let reference = found.reference;
            // Java's `void` call is a statement, which ends with a `;`.
            let semicolon = (lang == crate::index::lang::Lang::Java && templates_expand && !reference && !call_follows).then(|| java_semicolon::after_call(&text, found.replace.start, offset)).flatten();
            // The index's names typed this far: templates that aren't an
            // exact match go after them.
            let starting = found.items.iter().filter(|c| c.candidate.name.starts_with(&typed) || c.candidate.kind == CandidateKind::LambdaParameters).count();
            let templates: Vec<_> = if found.only || reference || template.is_some() { Vec::new() } else { template_items(lang, &text, found.replace.start, &typed, range, compose).into_iter().chain(postfix).collect() };
            let mut items: Vec<CompletionItem> = found
                .items
                .into_iter()
                .zip(flavors)
                .map(|(c, flavor)| {
                    let callable = c.candidate.kind.is_callable() && !call_follows && !reference;
                    let name = c.candidate.name.clone();
                    // A member whose declaration was read: its parameters
                    // greyed after the name and its type at the right, as
                    // IntelliJ's lookup shows them, instead of the owner.
                    let signature = (c.candidate.tail.is_some() || c.candidate.type_text.is_some())
                        .then(|| CompletionItemLabelDetails { detail: c.candidate.tail.clone(), description: c.candidate.type_text.clone().filter(|t| !t.is_empty()) });
                    let detail = match (&c.candidate.location, &c.candidate.owner) {
                        _ if signature.is_some() => None,
                        (Some(location), _) => Some(location.clone()),
                        (None, Some(owner)) if c.candidate.kind != CandidateKind::Keyword => Some(owner.clone()),
                        _ => None,
                    };
                    // `x.let { … }` already: the name alone.
                    let brace_follows = follows.starts_with('{');
                    let callable = callable && !(c.candidate.trailing.is_some() && brace_follows);
                    let lambda = c.candidate.lambda && callable;
                    // `fold { acc, topic -> }`: the names, to go through.
                    let parameters = if lambda && templates_expand { crate::index::name_suggestions::lambda_parameters(c.candidate.tail.as_deref().unwrap_or_default(), &c.candidate.lambda_names) } else { Vec::new() };
                    let parameters = (parameters.len() > 1).then(|| lambda_tail(&parameters));
                    let parens = callable && c.candidate.tail.is_none();
                    // Found by its getter's name: nothing of its own is typed.
                    let own = c.candidate.aliases.is_empty() || crate::domain::completion::match_score(&typed, &name).is_some();
                    // A Kotlin name in backticks where it needs them, or
                    // after one that is typed.
                    let named = lang == crate::index::lang::Lang::Kotlin && !matches!(c.candidate.kind, CandidateKind::Keyword | CandidateKind::LambdaParameters) && !name.contains('@');
                    let written = |name: String| match () {
                        _ if !named => name,
                        _ if text[..found.replace.start].ends_with('`') => if text[offset..].starts_with('`') { name } else { name + "`" },
                        _ => crate::domain::rename::quoted(&name),
                    };
                    let mut additional: Vec<TextEdit> = Vec::new();
                    let mut insert = |at: usize, text: String| {
                        let at = rope.offset_to_position(at);
                        additional.push(TextEdit { range: lsp_types::Range { start: at, end: at }, new_text: text });
                    };
                    if let Some((at, text)) = c.import {
                        insert(at, text);
                    }
                    c.imports.into_iter().for_each(|(at, text)| insert(at, text));
                    let how = match c.candidate.tail.as_deref() {
                        _ if c.candidate.kind == CandidateKind::LambdaParameters => Inserted::Arrow,
                        _ if !callable || parameters.is_some() => Inserted::Name,
                        _ if lambda => Inserted::Lambda,
                        Some(tail) if tail.starts_with("()") => Inserted::Call,
                        _ => Inserted::Arguments,
                    };
                    // `"$user.name"` gets its braces.
                    let braces = template.filter(|_| c.braces);
                    if let Some(template) = braces {
                        insert(template.start, "{".to_owned());
                    }
                    let mut text = c.qualifier + &written(name.clone());
                    // `class.java`, shown as `class` with the rest greyed.
                    if c.candidate.kind == CandidateKind::Keyword {
                        text.push_str(c.candidate.tail.as_deref().unwrap_or_default());
                    }
                    let (mut new_text, mut snippet) = inserted(text, how, braces.is_some());
                    let mut range = range;
                    // An override takes what of it is typed, the caret at
                    // the end of its body's first line.
                    if let Some(written) = &c.candidate.overriding {
                        range.start = rope.offset_to_position(written.from);
                        new_text = written.code.clone();
                        snippet = !new_text.contains(['$', '\\']);
                        if let Some(end) = new_text.match_indices('\n').nth(1).map(|(i, _)| i).filter(|_| snippet) {
                            new_text.insert_str(end, "$0");
                        }
                    }
                    if callable && c.candidate.type_text.as_deref() == Some("void") {
                        match semicolon {
                            Some(Semicolon::Missing) => new_text.push(';'),
                            // The caret goes past the one there.
                            Some(Semicolon::Present) if !snippet => {
                                new_text.push(';');
                                range.end = rope.offset_to_position(offset + 1);
                            }
                            _ => {}
                        }
                    }
                    CompletionItem {
                        label: if parens { format!("{name}()") } else { name.clone() },
                        label_details: signature,
                        filter_text: Some(if own { typed.clone() } else { String::new() }),
                        kind: Some(kind_of(c.candidate.kind)),
                        detail,
                        insert_text_format: snippet.then_some(InsertTextFormat::SNIPPET),
                        text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
                        additional_text_edits: (!additional.is_empty()).then_some(additional),
                        command: parameters,
                        deprecated: c.candidate.deprecated.then_some(true),
                        data: icon_data(flavor, &c.candidate),
                        ..Default::default()
                    }
                })
                .collect();
            for (exact, item) in templates.into_iter().rev() {
                items.insert(if exact { 0 } else { starting.min(items.len()) }, item);
            }
            let items = named.into_iter().chain(items).collect();
            Ok(CompletionResponse::Array(if explicit { items } else { unless_meaningless(items, &text, offset, &rope) }))
        })
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _: &mut App) -> bool {
        if self.quiet.get() {
            return false;
        }
        // IntelliJ pops up while an identifier is typed and after a dot; in
        // XML also on an attribute's value: after `=` (which adds the
        // quotes), a quote, `@`, `/`, `:`, `+` and a flag's `|`; in Kotlin
        // after `::`; in their doc comments at a tag, and at Java's `A#`.
        let java = self.path.ends_with(".java");
        let xml = self.path.ends_with(".xml");
        let kotlin = self.path.ends_with(".kt") || self.path.ends_with(".kts");
        let mut chars = new_text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => c.is_alphanumeric() || c == '_' || c == '.' || c == '$' || kotlin && c == ':' || (kotlin || java) && c == '@' || java && c == '#' || xml && matches!(c, '<' | '?' | '=' | '"' | '\'' | '@' | '/' | ':' | '+' | '|'),
            _ => false,
        }
    }
}

/// IntelliJ's `hideAutopopupIfMeaningless`: when everything an autopopup
/// would offer is already typed, and none of it says more than its name (a
/// parameter list, a package, a template, an import), nothing pops up, so
/// Enter breaks the line.
fn unless_meaningless(items: Vec<CompletionItem>, text: &str, offset: usize, rope: &Rope) -> Vec<CompletionItem> {
    use CompletionItemKind as Kind;
    let meaningless = |item: &CompletionItem| {
        let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else { return false };
        let start = rope.position_to_offset(&edit.range.start);
        let name = item.label.trim_end_matches("()");
        let typed = start <= offset && text.get(start..).is_some_and(|rest| rest.starts_with(name));
        let says_more = item.label_details.as_ref().is_some_and(|d| d.detail.is_some())
            || item.additional_text_edits.is_some()
            || item.command.is_some()
            || matches!(item.kind, Some(Kind::FUNCTION | Kind::METHOD | Kind::CONSTRUCTOR | Kind::CLASS | Kind::INTERFACE | Kind::ENUM | Kind::STRUCT | Kind::MODULE | Kind::TYPE_PARAMETER | Kind::SNIPPET));
        typed && !says_more
    };
    if items.iter().all(meaningless) { Vec::new() } else { items }
}

/// What a picked name comes with.
#[derive(Clone, Copy)]
enum Inserted {
    Name,
    /// ` -> `, after a lambda's parameters.
    Arrow,
    /// `()`, with nothing to pass: the caret goes after it.
    Call,
    /// `()` with the caret inside.
    Arguments,
    /// ` {  }` with the caret inside.
    Lambda,
}

/// The text a pick puts in, `$0` where the caret goes, and whether it has
/// one; in the `braces` of a string template the caret stays in them.
fn inserted(name: String, how: Inserted, braces: bool) -> (String, bool) {
    let (text, caret) = match how {
        Inserted::Name => (name, false),
        Inserted::Arrow => (format!("{name} -> "), false),
        Inserted::Call => (format!("{name}()"), false),
        Inserted::Arguments => (format!("{name}($0)"), true),
        Inserted::Lambda => (format!("{name} {{ $0 }}"), true),
    };
    match (braces, caret) {
        (false, _) => (text, caret),
        (true, true) => (text + "}", true),
        (true, false) => (text + "$0}", true),
    }
}

/// The callee's parameters not passed yet, as `name =` items matching the
/// typed word (IntelliJ lists these first), the type at the right. The
/// parameters come from each declaration Go to Declaration finds.
fn named_argument_items(targets: crate::index::service::Nav, own: &str, reader: &crate::index::service::FileReader, site: &crate::domain::named_arguments::Site, text: &str, offset: usize, rope: &Rope) -> Vec<CompletionItem> {
    use crate::domain::parameter_info as pi;
    let crate::index::service::Nav::Targets(targets) = targets else { return Vec::new() };
    let mut overloads = Vec::new();
    for t in targets {
        // The lines are those of the text as the editors have it.
        let Some(source) = (if t.path == own { Some(text.to_owned()) } else { reader.read(&t.path) }) else { continue };
        let at = crate::index::call_hierarchy::offset_of(&source, t.line, t.col);
        overloads.extend(pi::declaration_parameters(&source, at));
    }
    let start = offset - text[..offset].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').map(char::len_utf8).sum::<usize>();
    let typed = &text[start..offset];
    let range = lsp_types::Range { start: rope.offset_to_position(start), end: rope.offset_to_position(offset) };
    crate::domain::named_arguments::candidates(&overloads, site)
        .into_iter()
        .filter(|(name, _)| crate::domain::completion::match_score(typed, name).is_some())
        .map(|(name, ty)| {
            // IntelliJ's insert handler: the caret may go before a `,` it adds.
            let (new_text, caret) = crate::domain::named_arguments::insertion(text, start, offset, &name);
            let snippet = caret < new_text.len();
            let new_text = if snippet { format!("{}$0{}", &new_text[..caret], &new_text[caret..]) } else { new_text };
            CompletionItem {
                label: format!("{name} ="),
                filter_text: Some(typed.to_owned()),
                kind: Some(CompletionItemKind::VALUE),
                detail: (!ty.is_empty()).then_some(ty),
                insert_text_format: snippet.then_some(InsertTextFormat::SNIPPET),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
                ..Default::default()
            }
        })
        .collect()
}

/// The command a server completion carries when it needs resolving once
/// picked (its auto-import); the editor runs it with the item as JSON.
pub const RESOLVE_COMMAND: &str = "junction.resolveCompletion";

/// The command an XML attribute name's completion carries when it adds
/// `=""`: the editor then pops up the value's completions, as IntelliJ's
/// `XmlAttributeInsertHandler` schedules the auto-popup.
pub const VALUE_POPUP_COMMAND: &str = "junction.xmlValuePopup";

/// A language server's completions as the popup lists them: those matching
/// the typed word in IntelliJ's order (see `order_server`), their edits in
/// the editor's positions, `name()` for a call with the caret inside, the
/// type or package at the right; live templates among them as for the
/// index's.
fn server_items(lang: crate::index::lang::Lang, text: &str, offset: usize, explicit: bool, rope: &Rope, items: Vec<CompletionItem>, postfix: Vec<(bool, CompletionItem)>, compose: bool) -> Vec<CompletionItem> {
    use crate::domain::completion::{order_server, plain_snippet};
    let start = offset - text[..offset].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').map(char::len_utf8).sum::<usize>();
    let typed = &text[start..offset];
    // `x::name` names a function, without a call.
    let reference = matches!(lang, crate::index::lang::Lang::Kotlin | crate::index::lang::Lang::Java) && text[..start].ends_with("::");
    if typed.is_empty() && !explicit && !text[..start].ends_with('.') && !reference {
        return Vec::new();
    }
    if crate::index::nav::comments_and_strings(text, lang).iter().any(|r| r.start < start && start < r.end) {
        return Vec::new();
    }
    let keys: Vec<(&str, &str, &str)> = items.iter().map(|i| (i.label.as_str(), i.filter_text.as_deref().unwrap_or(&i.label), i.sort_text.as_deref().unwrap_or(&i.label))).collect();
    let order = order_server(typed, &keys, 100);
    let call_follows = text[offset..].trim_start().starts_with('(');
    // Servers count UTF-16 units; the editor counts characters.
    let position = |p: lsp_types::Position| rope.offset_to_position(crate::index::call_hierarchy::offset_of(text, p.line, p.character));
    let range_of = |r: lsp_types::Range| lsp_types::Range { start: position(r.start), end: position(r.end) };
    let word = lsp_types::Range { start: rope.offset_to_position(start), end: rope.offset_to_position(offset) };
    let mut out: Vec<CompletionItem> = order
        .into_iter()
        .map(|i| {
            let item = &items[i];
            let (range, new_text) = match &item.text_edit {
                Some(CompletionTextEdit::Edit(e)) => (range_of(e.range), e.new_text.clone()),
                Some(CompletionTextEdit::InsertAndReplace(e)) => (range_of(e.insert), e.new_text.clone()),
                None => (word, item.insert_text.clone().unwrap_or_else(|| item.label.clone())),
            };
            let (mut new_text, mut caret) = if item.insert_text_format == Some(InsertTextFormat::SNIPPET) { plain_snippet(&new_text) } else { (new_text, None) };
            let callable = matches!(item.kind, Some(CompletionItemKind::FUNCTION | CompletionItemKind::METHOD | CompletionItemKind::CONSTRUCTOR));
            let parens = callable && caret.is_none() && !call_follows && !reference && !new_text.contains('(');
            if parens {
                new_text.push_str("()");
                caret = Some(new_text.len() - 1);
            }
            let detail = item.label_details.as_ref().and_then(|d| d.description.clone()).or_else(|| item.detail.clone()).and_then(|d| d.lines().next().map(str::to_owned)).filter(|d| !d.is_empty());
            let resolve = item.additional_text_edits.is_none() && item.data.is_some();
            CompletionItem {
                label: if parens && !item.label.contains('(') { format!("{}()", item.label) } else { item.label.clone() },
                filter_text: Some(typed.to_owned()),
                kind: item.kind,
                detail,
                insert_text_format: caret.is_some().then_some(InsertTextFormat::SNIPPET),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range,
                    new_text: match caret {
                        Some(at) => format!("{}$0{}", &new_text[..at], &new_text[at..]),
                        None => new_text,
                    },
                })),
                additional_text_edits: item.additional_text_edits.as_ref().map(|edits| edits.iter().map(|e| TextEdit { range: range_of(e.range), new_text: e.new_text.clone() }).collect()),
                command: resolve.then(|| lsp_types::Command {
                    title: String::new(),
                    command: RESOLVE_COMMAND.to_owned(),
                    arguments: serde_json::to_string(item).ok().map(|json| vec![serde_json::Value::String(json)]),
                }),
                ..Default::default()
            }
        })
        .collect();
    // The same method through a `Deref` (a `Vec`'s and its slice's `len`).
    let mut seen = std::collections::HashSet::new();
    out.retain(|i| seen.insert((i.label.clone(), i.detail.clone())));
    let starting = out.iter().filter(|i| i.label.starts_with(typed)).count();
    for (exact, item) in template_items(lang, text, start, typed, word, compose).into_iter().chain(postfix).rev() {
        out.insert(if exact { 0 } else { starting.min(out.len()) }, item);
    }
    out
}

/// The postfix templates whose key starts with the word typed before
/// `offset` (`user.n`), where the expression's type takes them, as
/// IntelliJ's popup lists them: the key, its example greyed at the right;
/// picked, the editor expands it. Whether each key is the word exactly
/// (listed first) comes with it.
fn postfix_items(index: &crate::index::store::ProjectIndex, lang: crate::index::lang::Lang, text: &str, offset: usize, rope: &Rope) -> Vec<(bool, CompletionItem)> {
    let Some(found) = crate::index::postfix::templates(index, lang, text, offset, crate::domain::postfix_templates::Match::Prefix) else { return Vec::new() };
    let typed = &text[found.dot + 1..offset];
    let range = lsp_types::Range { start: rope.offset_to_position(found.dot + 1), end: rope.offset_to_position(offset) };
    let mut templates: Vec<_> = found.templates.iter().map(|t| t.postfix).collect();
    templates.sort_by_key(|p| p.key.to_lowercase());
    templates
        .into_iter()
        .map(|postfix| {
            let item = CompletionItem {
                label: postfix.key.to_owned(),
                label_details: Some(CompletionItemLabelDetails { detail: None, description: Some(postfix.example.to_owned()) }),
                filter_text: Some(typed.to_owned()),
                kind: Some(CompletionItemKind::SNIPPET),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: postfix.key.to_owned() })),
                command: Some(lsp_types::Command {
                    title: postfix.example.to_owned(),
                    command: crate::ui::file_editor::postfix::POSTFIX_COMMAND.to_owned(),
                    arguments: Some(vec![serde_json::Value::String(postfix.example.to_owned())]),
                }),
                ..Default::default()
            };
            (postfix.key.eq_ignore_ascii_case(typed), item)
        })
        .collect()
}

/// Live templates whose abbreviation starts with the typed word, where
/// they apply, as IntelliJ lists them: the abbreviation with the
/// description at the right; picking one expands it (the editor runs the
/// item's command). Whether each matches the word exactly comes with it.
fn template_items(lang: crate::index::lang::Lang, text: &str, start: usize, typed: &str, range: lsp_types::Range, compose: bool) -> Vec<(bool, CompletionItem)> {
    use crate::domain::live_templates as lt;
    let Some(style) = IndexCodeModel::import_style(lang) else { return Vec::new() };
    let kotlin = style == crate::domain::imports::ImportStyle::Kotlin;
    // After a dot a member is typed, not an expression.
    if !lt::any_starts_with(kotlin, typed) || text[..start].ends_with('.') {
        return Vec::new();
    }
    let contexts = crate::index::introduce::template_contexts(lang, text, start);
    lt::completing(kotlin, typed, &contexts, compose)
        .into_iter()
        .map(|t| {
            let item = CompletionItem {
                label: t.name.to_string(),
                filter_text: Some(typed.to_owned()),
                kind: Some(CompletionItemKind::SNIPPET),
                detail: Some(t.description.to_string()),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: t.name.to_string() })),
                command: Some(lsp_types::Command { title: t.description.to_string(), command: lt::EXPAND_COMMAND.to_owned(), arguments: None }),
                ..Default::default()
            };
            (t.name == typed, item)
        })
        .collect()
}

/// What a doc comment has at `offset` ([complete_doc]).
fn doc_items(index: &crate::index::store::ProjectIndex, lang: crate::index::lang::Lang, path: &str, text: &str, offset: usize, explicit: bool, rope: &Rope) -> Vec<CompletionItem> {
    use crate::index::doc_completion::{NAME, erased};
    let Some(style) = IndexCodeModel::import_style(lang) else { return Vec::new() };
    let model = IndexCodeModel::new(index, lang, path);
    let Some(found) = complete_doc::complete(&model, text, offset, explicit, style, &erased, NAME) else { return Vec::new() };
    let typed = &text[found.typed.clone()];
    let position = |at: usize| rope.offset_to_position(at);
    let item = |item: complete_doc::DocItem| {
        let c = item.candidate;
        let signature = (c.tail.is_some() || c.type_text.is_some()).then(|| CompletionItemLabelDetails { detail: c.tail.clone(), description: c.type_text.clone().filter(|t| !t.is_empty()) });
        // The parameters' types go in selected.
        let (mut new_text, rest) = match &item.parameters {
            Some(parameters) => (item.text[..parameters.start].to_owned(), Some((item.text[parameters.start..].to_owned(), parameters.len()))),
            None => (item.text, None),
        };
        if let Some(caret) = item.caret {
            new_text.insert_str(caret, "$0");
        }
        CompletionItem {
            label: c.name.clone(),
            detail: c.location.clone().or(c.owner.clone()).filter(|_| signature.is_none()),
            label_details: signature,
            filter_text: Some(typed.to_owned()),
            kind: Some(kind_of(c.kind)),
            insert_text_format: item.caret.map(|_| InsertTextFormat::SNIPPET),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range: lsp_types::Range { start: position(item.range.start), end: position(item.range.end) }, new_text })),
            command: rest.map(|(text, selected)| tail_command(DOC_TYPES_COMMAND, &text, &[[0, selected]])),
            deprecated: c.deprecated.then_some(true),
            data: icon_data(type_flavor(index, &c), &c),
            ..Default::default()
        }
    };
    found.items.into_iter().map(item).collect()
}

/// Puts a Java method's parameter types after its name in a comment, as a
/// value to type over.
pub const DOC_TYPES_COMMAND: &str = "junction.docParameterTypes";

/// A command that puts `text` at the caret and goes through the `values`,
/// where they are in it.
fn tail_command(command: &str, text: &str, values: &[[usize; 2]]) -> lsp_types::Command {
    lsp_types::Command { title: String::new(), command: command.to_owned(), arguments: Some(vec![serde_json::Value::String(serde_json::json!({ "text": text, "values": values }).to_string())]) }
}

/// Puts a lambda and its parameters' names after a picked call, the names
/// to go through; its argument is the text and where they are in it.
pub const LAMBDA_COMMAND: &str = "junction.trailingLambda";

fn lambda_tail(parameters: &[String]) -> lsp_types::Command {
    let mut text = " { ".to_owned();
    let mut values = Vec::new();
    for name in parameters {
        if !values.is_empty() {
            text.push_str(", ");
        }
        values.push([text.len(), text.len() + name.len()]);
        text.push_str(name);
    }
    text.push_str(" ->  }");
    tail_command(LAMBDA_COMMAND, &text, &values)
}

fn kind_of(kind: CandidateKind) -> CompletionItemKind {
    match kind {
        CandidateKind::Keyword => CompletionItemKind::KEYWORD,
        CandidateKind::Local => CompletionItemKind::VARIABLE,
        // LSP has no kind for a parameter; VALUE stands in, drawn as one.
        CandidateKind::Parameter => CompletionItemKind::VALUE,
        CandidateKind::Class => CompletionItemKind::CLASS,
        CandidateKind::Interface => CompletionItemKind::INTERFACE,
        CandidateKind::Enum => CompletionItemKind::ENUM,
        CandidateKind::EnumMember => CompletionItemKind::ENUM_MEMBER,
        CandidateKind::TypeAlias => CompletionItemKind::TYPE_PARAMETER,
        CandidateKind::Function => CompletionItemKind::FUNCTION,
        CandidateKind::Method => CompletionItemKind::METHOD,
        CandidateKind::Constructor => CompletionItemKind::CONSTRUCTOR,
        CandidateKind::Field => CompletionItemKind::FIELD,
        CandidateKind::Property => CompletionItemKind::PROPERTY,
        CandidateKind::Constant => CompletionItemKind::CONSTANT,
        CandidateKind::Module => CompletionItemKind::MODULE,
        CandidateKind::Macro => CompletionItemKind::FUNCTION,
        // Drawn without an icon.
        CandidateKind::LambdaParameters => CompletionItemKind::TEXT,
    }
}

/// In a Groovy build script, after a `buildSrc` type (`Deps.`): its members.
fn groovy_completions(index: &crate::index::store::ProjectIndex, text: &str, offset: usize, rope: &Rope) -> Vec<CompletionItem> {
    let Some((replace, members)) = crate::index::groovy_scripts::completions(index, text, offset) else { return Vec::new() };
    let typed = &text[replace.clone()];
    let range = lsp_types::Range { start: rope.offset_to_position(replace.start), end: rope.offset_to_position(replace.end) };
    let mut members: Vec<(i32, String, crate::index::symbols::SymbolKind, String)> = members
        .into_iter()
        .filter_map(|(name, kind, owner)| Some((crate::domain::completion::match_score(typed, &name)?, name, kind, owner)))
        .collect();
    members.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    members
        .into_iter()
        .map(|(_, name, kind, owner)| CompletionItem {
            label: name.clone(),
            filter_text: Some(typed.to_owned()),
            kind: Some(match kind {
                crate::index::symbols::SymbolKind::Function | crate::index::symbols::SymbolKind::Method => CompletionItemKind::METHOD,
                crate::index::symbols::SymbolKind::Class | crate::index::symbols::SymbolKind::Interface | crate::index::symbols::SymbolKind::Enum => CompletionItemKind::CLASS,
                _ => CompletionItemKind::PROPERTY,
            }),
            detail: Some(owner),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: name })),
            ..Default::default()
        })
        .collect()
}

/// In a build script, after `libs.`: the version catalog's next accessor
/// segments, as Gradle's generated accessors offer them.
/// The `android:` attributes' formats and values, and each styleable's
/// attributes.
pub(crate) type FrameworkAttrs = std::sync::Arc<(std::collections::HashMap<String, crate::domain::xml_value_completion::AttrInfo>, std::collections::HashMap<String, Vec<String>>)>;

/// The SDK's `attrs.xml` read once per platform: the `android:`
/// attributes' formats and values.
pub(crate) fn framework_attrs(res_dir: &std::path::Path) -> FrameworkAttrs {
    sdk_attrs(res_dir.join("values/attrs.xml"))
}

/// The same of `attrs_manifest.xml`, whose attributes are the manifest's.
pub(crate) fn manifest_attrs(res_dir: &std::path::Path) -> FrameworkAttrs {
    sdk_attrs(res_dir.join("values/attrs_manifest.xml"))
}

fn sdk_attrs(file: std::path::PathBuf) -> FrameworkAttrs {
    use std::sync::{Arc, Mutex};
    static READ: Mutex<Vec<(std::path::PathBuf, FrameworkAttrs)>> = Mutex::new(Vec::new());
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, attrs)) = read.iter().find(|(f, _)| *f == file) {
        return attrs.clone();
    }
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let attrs: FrameworkAttrs = Arc::new((crate::domain::xml_value_completion::parse_attrs(&text), crate::domain::xml_value_completion::parse_styleables(&text)));
    read.push((file, attrs.clone()));
    attrs
}

/// Quick Documentation for the XML attribute name at `offset`
/// (`android:layout_width`, `app:barWidth`), from the SDK's or the
/// project's `attrs.xml`, as Android Studio's
/// `AndroidXmlDocumentationProvider` shows it.
pub fn xml_attribute_doc(index: &Entity<CodeIndex>, path: &str, text: &str, offset: usize, cx: &App) -> Option<String> {
    use crate::domain::xml_value_completion as xv;
    let (name, _) = xv::attribute_name_at(text, offset)?;
    let code = index.read(cx);
    if let Some(local) = name.strip_prefix("android:") {
        let framework = code.framework.read().ok().and_then(|f| f.clone())?;
        let attrs = if path.ends_with("AndroidManifest.xml") { manifest_attrs(&framework.0) } else { framework_attrs(&framework.0) };
        return attrs.0.get(local).map(|info| xv::attribute_doc(&name, info));
    }
    let (prefix, local) = name.split_once(':')?;
    if Some(prefix) != xv::res_auto_prefix(text).as_deref() {
        return None;
    }
    let table = code.resources.read().ok()?;
    project_attr_formats(&table, code.root()).into_iter().find(|(n, _)| n == local).map(|(_, info)| xv::attribute_doc(&name, &info))
}

/// The project's `<declare-styleable>`s (and those of library resources
/// it read), by name, from the files declaring them (each parsed once,
/// none over 512 KB).
fn project_styleables(table: &crate::usecase::android_resources::ResourceTable, root: Option<&std::path::Path>) -> std::collections::HashMap<String, Vec<String>> {
    use crate::domain::android_resources::ResourceRef;
    let mut files = std::collections::HashSet::new();
    let mut out = std::collections::HashMap::new();
    for r in table.resources().filter(|r| &*r.kind == "styleable") {
        for d in table.declarations(&ResourceRef::new("styleable", &r.name)) {
            if !files.insert(d.path.to_string()) {
                continue;
            }
            let path = std::path::Path::new(&*d.path);
            let Some(path) = (if path.is_absolute() { Some(path.to_path_buf()) } else { root.map(|r| r.join(path)) }) else { continue };
            if std::fs::metadata(&path).is_ok_and(|m| m.len() <= 512 * 1024) {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    out.extend(crate::domain::xml_value_completion::parse_styleables(&text));
                }
            }
        }
    }
    out
}

/// A tag's class (simple name) and the classes it extends in the index,
/// nearest first, for the styleables named after them.
fn project_class_chain(code: &CodeIndex, tag: &str) -> Vec<String> {
    use crate::index::symbols::SymbolKind;
    let simple = |name: &str| name.split(['<', '(']).next().unwrap_or_default().rsplit('.').next().unwrap_or_default().trim().to_owned();
    let mut chain = vec![simple(tag)];
    let Ok(store) = code.index.read() else { return chain };
    while chain.len() < 10 {
        let current = chain.last().cloned().unwrap_or_default();
        let parent = store.symbols_named(&current).find(|(_, _, s)| s.kind == SymbolKind::Class).and_then(|(_, _, s)| s.supers.first().map(|p| simple(p)));
        match parent {
            Some(p) if !p.is_empty() && !chain.contains(&p) => chain.push(p),
            _ => break,
        }
    }
    chain
}

/// The project's `<attr>`s with their formats, read from the files that
/// declare them (each parsed once; a file over 512 KB, as a library's
/// merged values can be, leaves its formats unknown).
fn project_attr_formats(table: &crate::usecase::android_resources::ResourceTable, root: Option<&std::path::Path>) -> Vec<(String, crate::domain::xml_value_completion::AttrInfo)> {
    use crate::domain::android_resources::ResourceRef;
    use crate::domain::xml_value_completion as xv;
    let mut parsed: std::collections::HashMap<String, Option<std::collections::HashMap<String, xv::AttrInfo>>> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for r in table.resources().filter(|r| &*r.kind == "attr") {
        let mut info = xv::AttrInfo::default();
        for d in table.declarations(&ResourceRef::new("attr", &r.name)) {
            let attrs = parsed.entry(d.path.to_string()).or_insert_with(|| {
                let path = std::path::Path::new(&*d.path);
                let path = if path.is_absolute() { path.to_path_buf() } else { root?.join(path) };
                (std::fs::metadata(&path).ok()?.len() <= 512 * 1024).then(|| std::fs::read_to_string(&path).ok()).flatten().map(|t| xv::parse_attrs(&t))
            });
            if let Some(found) = attrs.as_ref().and_then(|a| a.get(&*r.name)).filter(|i| !i.formats.is_empty()) {
                info = found.clone();
                break;
            }
        }
        out.push((r.name.to_string(), info));
    }
    out
}

/// A style's name as XML spells it (`Theme.App`), read where it is
/// declared: the table keeps `R`'s spelling (`Theme_App`).
fn style_xml_name(root: Option<&std::path::Path>, d: &crate::domain::android_resources::Declaration) -> Option<String> {
    let path = std::path::Path::new(&*d.path);
    let path = if path.is_absolute() { path.to_path_buf() } else { root?.join(path) };
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().nth(d.line as usize)?;
    let rest: String = line.chars().skip(d.col as usize).collect();
    let name: String = rest.chars().take_while(|&c| c != '"' && c != '\'').collect();
    (!name.is_empty()).then_some(name)
}

/// An attribute value's completions in an XML file (Android Studio's
/// `AndroidDomUtil` / `ResourceReferenceConverter`): the attribute's enum
/// or flag values, `true` / `false`, and `@` references to resources of the
/// types its format takes, the framework's after `@android:`.
fn xml_value_completions(index: &Entity<CodeIndex>, path: &str, text: &str, offset: usize, rope: &Rope, cx: &App) -> Vec<CompletionItem> {
    use crate::domain::android_resources::ResourceRef;
    use crate::domain::xml_value_completion as xv;
    let code = index.read(cx);
    let manifest = path.rsplit('/').next() == Some("AndroidManifest.xml");
    if manifest {
        if let Some(items) = crate::ui::manifest_completion::completions(&code, path, text, offset, rope) {
            return items;
        }
    }
    let framework = code.framework.read().ok().and_then(|f| f.clone());
    let attrs = framework.as_ref().map(|(dir, _)| if manifest { manifest_attrs(dir) } else { framework_attrs(dir) });
    let Some(site) = xv::value_site(text, offset) else {
        // A layout's tag and attribute names (AS's `AndroidDomExtender`).
        let in_layout = path.split('/').rev().nth(1).is_some_and(|folder| folder == "layout" || folder.starts_with("layout-"));
        if !in_layout {
            return Vec::new();
        }
        if let Some(site) = xv::tag_site(text, offset) {
            return tag_name_completions(&code, &site, text, offset, rope);
        }
        let Some(site) = xv::name_site(text, offset) else { return Vec::new() };
        let mut names: Vec<(xv::Item, String, bool)> = attrs.map(|a| xv::attribute_names(&site, &a.1, offset)).unwrap_or_default().into_iter().map(|(i, s)| (i, s, false)).collect();
        // The project's own (`app:`), declaring their namespace if need be.
        let resources = code.resources.clone();
        let styleables = resources.read().ok().map(|t| project_styleables(&t, code.root())).unwrap_or_default();
        let mut declare = None;
        if !styleables.is_empty() {
            let prefix = xv::res_auto_prefix(text);
            if prefix.is_none() {
                declare = xv::xmlns_insertion(text, "app");
            }
            let prefix = prefix.unwrap_or_else(|| "app".to_owned());
            let chain = project_class_chain(&code, &site.tag);
            let parent_chain = site.parent.as_deref().map(|p| project_class_chain(&code, p)).unwrap_or_default();
            names.extend(xv::app_attribute_names(&site, &chain, &parent_chain, &styleables, &prefix, offset).into_iter().map(|(i, s)| (i, s, true)));
        }
        names.sort_by(|a, b| b.0.score.cmp(&a.0.score).then_with(|| a.0.text.cmp(&b.0.text)));
        let declaration = declare.map(|(at, insert)| TextEdit { range: lsp_types::Range { start: rope.offset_to_position(at), end: rope.offset_to_position(at) }, new_text: insert });
        return names
            .into_iter()
            .map(|(item, snippet, own)| {
                let quotes = snippet.contains("$0");
                let range = lsp_types::Range { start: rope.offset_to_position(item.replace.start), end: rope.offset_to_position(item.replace.end) };
                // The popup highlights this many leading characters: none
                // when the typed text matched the local name (`te`).
                let typed = &text[item.replace.clone()];
                let lead = if item.text.to_lowercase().starts_with(&typed.to_lowercase()) { typed.to_owned() } else { String::new() };
                CompletionItem {
                    label: item.text,
                    filter_text: Some(lead),
                    kind: Some(CompletionItemKind::PROPERTY),
                    insert_text_format: Some(InsertTextFormat::SNIPPET),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: snippet })),
                    command: quotes.then(|| lsp_types::Command { title: String::new(), command: VALUE_POPUP_COMMAND.to_owned(), arguments: None }),
                    additional_text_edits: own.then(|| declaration.clone()).flatten().map(|e| vec![e]),
                    ..Default::default()
                }
            })
            .collect();
    };
    // A project attribute's (`app:barWidth`) formats and values.
    let project_info = site.attribute.split_once(':').filter(|(p, _)| Some(*p) == xv::res_auto_prefix(text).as_deref()).and_then(|(_, name)| {
        let table = code.resources.read().ok()?;
        project_attr_formats(&table, code.root()).into_iter().find(|(n, _)| n == name).map(|(_, i)| i)
    });
    let info = site.android_name().and_then(|n| attrs.as_ref()?.0.get(n)).or(project_info.as_ref());
    let mut items = xv::own_values(&site, info, offset);
    items.sort_by_key(|i| std::cmp::Reverse(i.score));
    let own = items.len();
    if site.typed.starts_with('@') || site.typed.is_empty() {
        let kinds = xv::reference_kinds(info);
        let in_framework = site.typed.starts_with("@android:");
        let resources = code.resources.clone();
        let project = resources.read().ok();
        let table = if in_framework { framework.as_ref().map(|(_, t)| &**t) } else { project.as_deref() };
        if let Some(table) = table {
            let mut refs = xv::references(&site, kinds.as_deref(), in_framework, table.resources().map(|r| (&*r.kind, &*r.name, None)), offset);
            refs.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.text.cmp(&b.text)));
            refs.truncate(300);
            let root = code.root().map(|r| r.to_path_buf());
            for item in &mut refs {
                let Some((kind, name)) = item.text.trim_start_matches("@+").trim_start_matches('@').trim_start_matches("android:").split_once('/') else { continue };
                let r = ResourceRef::new(kind, name);
                if kind == "style" {
                    if let Some(name) = table.declarations(&r).first().and_then(|d| style_xml_name(root.as_deref(), d)) {
                        item.text = format!("{}style/{name}", if in_framework { "@android:" } else { "@" });
                    }
                }
                item.detail = table.value(&r).map(|v| if v.chars().count() > 60 { format!("{}…", v.chars().take(60).collect::<String>()) } else { v });
            }
            items.extend(refs);
        }
    }
    if site.typed.starts_with('?') {
        let resources = code.resources.clone();
        let project = resources.read().ok();
        let none = std::collections::HashMap::new();
        let project_attrs = project.as_deref().map(|t| project_attr_formats(t, code.root())).unwrap_or_default();
        let mut attrs = xv::theme_attributes(&site, info, &project_attrs, attrs.as_ref().map_or(&none, |a| &a.0), offset);
        attrs.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.text.cmp(&b.text)));
        attrs.truncate(300);
        items.extend(attrs);
    }
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let range = lsp_types::Range { start: rope.offset_to_position(item.replace.start), end: rope.offset_to_position(item.replace.end) };
            CompletionItem {
                label: item.text.clone(),
                // None highlighted when only the name matched (`?colorP`).
                filter_text: Some(Some(&text[item.replace.clone()]).filter(|t| item.text.to_lowercase().starts_with(&t.to_lowercase())).unwrap_or_default().to_owned()),
                kind: Some(if i < own { CompletionItemKind::ENUM_MEMBER } else { CompletionItemKind::REFERENCE }),
                detail: item.detail,
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: item.text })),
                ..Default::default()
            }
        })
        .collect()
}

/// The command a layout tag's completion carries when the tag is still
/// unfinished: the editor adds its required attributes (the argument, as
/// JSON `{"text", "values"}`) and fills in their values one by one, as
/// IntelliJ's `XmlTagInsertHandler` runs its template.
pub const TAG_TAIL_COMMAND: &str = "junction.xmlTagTail";

/// A layout's tag names at `site`: the framework's views, the special
/// tags and the project's views (`project_views`), each with its tail.
fn tag_name_completions(code: &CodeIndex, site: &crate::domain::xml_value_completion::TagSite, text: &str, offset: usize, rope: &Rope) -> Vec<CompletionItem> {
    use crate::domain::xml_value_completion as xv;
    let views = project_views(code);
    let unit = crate::domain::surround::indent_unit(text);
    let mut names = xv::tag_names(site, &views, &unit, offset);
    names.sort_by(|a, b| b.0.score.cmp(&a.0.score).then_with(|| a.0.text.cmp(&b.0.text)));
    names
        .into_iter()
        .map(|(item, tail)| {
            let range = lsp_types::Range { start: rope.offset_to_position(item.replace.start), end: rope.offset_to_position(item.replace.end) };
            let typed = &text[item.replace.clone()];
            let lead = if item.text.to_lowercase().starts_with(&typed.to_lowercase()) { typed.to_owned() } else { String::new() };
            let command = tail.map(|t| {
                let values: Vec<[usize; 2]> = t.values.iter().map(|r| [r.start, r.end]).collect();
                lsp_types::Command { title: String::new(), command: TAG_TAIL_COMMAND.to_owned(), arguments: Some(vec![serde_json::Value::String(serde_json::json!({ "text": t.text, "values": values }).to_string())]) }
            });
            CompletionItem {
                label: item.text.clone(),
                filter_text: Some(lead),
                kind: Some(CompletionItemKind::CLASS),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: item.text })),
                command,
                ..Default::default()
            }
        })
        .collect()
}

/// The project's views (and those of library sources it indexed): the
/// concrete classes extending a framework view at any depth, qualified,
/// at most 300.
fn project_views(code: &CodeIndex) -> Vec<String> {
    use crate::index::store::ProjectIndex;
    use crate::index::symbols::SymbolKind;
    const LIMIT: usize = 300;
    let Ok(store) = code.index.read() else { return Vec::new() };
    let root = code.root().map(|r| r.to_path_buf()).unwrap_or_default();
    let mut queue: std::collections::VecDeque<String> = crate::domain::xml_value_completion::framework_views().into_iter().chain(["ViewGroup", "AdapterView", "AbsListView", "AbsSpinner", "AbsSeekBar", "CompoundButton"]).map(str::to_owned).collect();
    let mut seen: std::collections::HashSet<String> = queue.iter().cloned().collect();
    let mut texts: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    let mut out = Vec::new();
    while let Some(parent) = queue.pop_front() {
        for (path, _, symbol) in store.subtypes_of(&parent) {
            if symbol.kind != SymbolKind::Class || !seen.insert(symbol.name.clone()) {
                continue;
            }
            queue.push_back(symbol.name.clone());
            let text = texts.entry(path.to_owned()).or_insert_with(|| std::fs::read_to_string(if ProjectIndex::is_external(path) { std::path::PathBuf::from(path) } else { root.join(path) }).ok());
            let Some(text) = text.as_deref() else { continue };
            // Not an abstract (or sealed) class.
            let line = text.lines().nth(symbol.line as usize).unwrap_or_default();
            let head = line.find(&format!("class {}", symbol.name)).map_or(line, |i| &line[..i]);
            if head.split(|c: char| !c.is_alphanumeric()).any(|w| w == "abstract" || w == "sealed") {
                continue;
            }
            let package = crate::domain::debugger::package_of(text);
            out.push(if package.is_empty() { symbol.name.clone() } else { format!("{package}.{}", symbol.name) });
            if out.len() == LIMIT {
                return out;
            }
        }
    }
    out
}

fn catalog_completions(catalogs: &[crate::domain::version_catalog::Catalog], path: &str, text: &str, offset: usize, rope: &Rope) -> Option<Vec<CompletionItem>> {
    use crate::domain::version_catalog as vc;
    if !vc::is_build_script(path) {
        return None;
    }
    let (name, typed) = vc::completion_prefix(text, offset, catalogs.iter().map(|c| c.name.as_str()))?;
    let catalog = catalogs.iter().find(|c| c.name == name)?;
    let (done, word) = typed.rsplit_once('.').map_or(("", typed.as_str()), |(d, w)| (d, w));
    let done = if done.is_empty() { String::new() } else { format!("{done}.") };
    let start = offset - word.len();
    let range = lsp_types::Range { start: rope.offset_to_position(start), end: rope.offset_to_position(offset) };
    let mut segments: Vec<(i32, String, Option<&vc::Entry>)> = catalog
        .next_segments(&done)
        .into_iter()
        .filter_map(|(segment, entry)| Some((crate::domain::completion::match_score(word, &segment)?, segment, entry)))
        .collect();
    segments.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let items = segments
        .into_iter()
        .map(|(_, segment, entry)| CompletionItem {
            label: segment.clone(),
            filter_text: Some(word.to_owned()),
            kind: Some(if entry.is_some() { CompletionItemKind::PROPERTY } else { CompletionItemKind::MODULE }),
            detail: entry.map(|e| catalog.describe(e)).filter(|d| !d.is_empty() && !d.contains('\n')),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: segment })),
            ..Default::default()
        })
        .collect();
    Some(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_an_autopopup_with_nothing_new() {
        let text = "return second";
        let rope = Rope::from_str(text);
        let item = |label: &str, kind, detail: Option<&str>| CompletionItem {
            label: label.to_owned(),
            kind: Some(kind),
            label_details: Some(CompletionItemLabelDetails { detail: detail.map(str::to_owned), description: Some("Int".to_owned()) }),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range: lsp_types::Range { start: rope.offset_to_position(7), end: rope.offset_to_position(13) },
                new_text: label.to_owned(),
            })),
            ..Default::default()
        };
        let shown = |items| unless_meaningless(items, text, text.len(), &rope).len();
        // The word itself, and nothing to add to it.
        assert_eq!(shown(vec![item("second", CompletionItemKind::VARIABLE, None)]), 0);
        // A call still needs its parentheses; a longer name is a choice.
        assert_eq!(shown(vec![item("second", CompletionItemKind::FUNCTION, Some("()"))]), 1);
        assert_eq!(shown(vec![item("second", CompletionItemKind::VARIABLE, None), item("secondary", CompletionItemKind::VARIABLE, None)]), 2);
    }
}
