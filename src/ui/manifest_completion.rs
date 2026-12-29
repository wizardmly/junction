//! AndroidManifest.xml's completions of element names, attribute names and
//! the names `android:name` takes; its other attribute values complete like
//! any XML's.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui_kit::component::input::{Rope, RopeExt as _};
use lsp_types::{CompletionItem, CompletionItemKind, CompletionTextEdit, InsertTextFormat, TextEdit};

use crate::domain::manifest_xml as mx;
use crate::domain::xml_value_completion as xv;
use crate::index::service::CodeIndex;

/// What this file completes at `offset`; `None` leaves it to the XML
/// values' completion.
pub(crate) fn completions(code: &CodeIndex, path: &str, text: &str, offset: usize, rope: &Rope) -> Option<Vec<CompletionItem>> {
    let framework = code.framework.read().ok().and_then(|f| f.clone()).map(|(dir, _)| dir);
    if let Some(site) = xv::value_site(text, offset) {
        if site.attribute.starts_with("android:") && !site.typed.starts_with(['@', '?', '$']) {
            let tag = xv::tag_of(text, site.start)?;
            let bases = mx::component_bases(&tag, &site.attribute);
            if !bases.is_empty() {
                return Some(class_names(code, path, text, bases, &site.typed, site.start, offset, rope));
            }
            if site.attribute == "android:name" && !mx::name_lists(&tag).is_empty() {
                return Some(sdk_names(framework.as_deref()?, &tag, &site.typed, site.start, offset, rope));
            }
        }
        return None;
    }
    if let Some(site) = xv::tag_site(text, offset) {
        let parent = xv::parent_element(text, site.start - 1);
        let items = mx::tag_names(&site.typed, parent.as_deref(), site.start, offset);
        return Some(list(items.into_iter().map(|i| (i, None)), CompletionItemKind::CLASS, text, rope));
    }
    let Some(site) = xv::name_site(text, offset) else { return Some(Vec::new()) };
    let attrs = framework.as_deref().map(crate::ui::completion::manifest_attrs);
    let names = attrs.map(|a| mx::attribute_names(&site, &a.1, offset)).unwrap_or_default();
    Some(list(names.into_iter().map(|(i, s)| (i, Some(s))), CompletionItemKind::PROPERTY, text, rope))
}

/// The items best first; one with a snippet adds its quotes and opens
/// their values' popup.
fn list(items: impl Iterator<Item = (xv::Item, Option<String>)>, kind: CompletionItemKind, text: &str, rope: &Rope) -> Vec<CompletionItem> {
    let mut items: Vec<_> = items.collect();
    items.sort_by(|a, b| b.0.score.cmp(&a.0.score).then_with(|| a.0.text.cmp(&b.0.text)));
    items
        .into_iter()
        .map(|(item, snippet)| {
            let range = lsp_types::Range { start: rope.offset_to_position(item.replace.start), end: rope.offset_to_position(item.replace.end) };
            // The popup highlights this many leading characters.
            let typed = &text[item.replace.clone()];
            let lead = if item.text.to_lowercase().starts_with(&typed.to_lowercase()) { typed.to_owned() } else { String::new() };
            let quotes = snippet.as_ref().is_some_and(|s| s.contains("$0"));
            CompletionItem {
                label: item.text.clone(),
                detail: item.detail,
                filter_text: Some(lead),
                kind: Some(kind),
                insert_text_format: snippet.is_some().then_some(InsertTextFormat::SNIPPET),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: snippet.unwrap_or(item.text) })),
                command: quotes.then(|| lsp_types::Command { title: String::new(), command: crate::ui::completion::VALUE_POPUP_COMMAND.to_owned(), arguments: None }),
                ..Default::default()
            }
        })
        .collect()
}

/// The names the SDK lists for `tag`'s `android:name`, each file read once.
fn sdk_names(res_dir: &Path, tag: &str, typed: &str, start: usize, offset: usize, rope: &Rope) -> Vec<CompletionItem> {
    type Names = Arc<Vec<String>>;
    static READ: Mutex<Option<HashMap<PathBuf, Names>>> = Mutex::new(None);
    let Some(data) = res_dir.parent() else { return Vec::new() };
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    let read = read.get_or_insert_with(HashMap::new);
    let mut items = Vec::new();
    for file in mx::name_lists(tag) {
        let names = read.entry(data.join(file)).or_insert_with_key(|path| Arc::new(mx::listed_names(file, &std::fs::read_to_string(path).unwrap_or_default())));
        // `INTERNET` finds `android.permission.INTERNET`.
        items.extend(names.iter().filter_map(|name| {
            let short = name.rsplit('.').next().unwrap_or(name);
            let score = crate::domain::completion::match_score(typed, name).or_else(|| crate::domain::completion::match_score(typed, short).map(|s| s - 1))?;
            Some(xv::Item { text: name.clone(), replace: start..offset, detail: None, score })
        }));
    }
    items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.text.cmp(&b.text)));
    items.dedup_by(|a, b| a.text == b.text);
    items.into_iter().map(|item| value_item(item.text, None, typed, start, offset, CompletionItemKind::CONSTANT, rope)).collect()
}

fn value_item(text: String, detail: Option<String>, typed: &str, start: usize, offset: usize, kind: CompletionItemKind, rope: &Rope) -> CompletionItem {
    let range = lsp_types::Range { start: rope.offset_to_position(start), end: rope.offset_to_position(offset) };
    let lead = if text.to_lowercase().starts_with(&typed.to_lowercase()) { typed.to_owned() } else { String::new() };
    CompletionItem { label: text.clone(), detail, filter_text: Some(lead), kind: Some(kind), text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: text })), ..Default::default() }
}

/// The concrete classes extending one of `bases` at any depth, the
/// project's first, written as the module's manifest names them.
#[allow(clippy::too_many_arguments)]
fn class_names(code: &CodeIndex, path: &str, text: &str, bases: &[&str], typed: &str, start: usize, offset: usize, rope: &Rope) -> Vec<CompletionItem> {
    use crate::index::store::ProjectIndex;
    use crate::index::symbols::SymbolKind;
    const LIMIT: usize = 100;
    let namespace = namespace(code, path, text);
    let Ok(store) = code.index.read() else { return Vec::new() };
    let mut queue: VecDeque<String> = bases.iter().map(|b| (*b).to_owned()).collect();
    let mut seen: HashSet<String> = queue.iter().cloned().collect();
    let mut texts: HashMap<String, Option<String>> = HashMap::new();
    let mut found = Vec::new();
    while let Some(parent) = queue.pop_front() {
        for (file, _, symbol) in store.subtypes_of(&parent) {
            if symbol.kind != SymbolKind::Class || !seen.insert(symbol.name.clone()) {
                continue;
            }
            queue.push_back(symbol.name.clone());
            let source = texts.entry(file.to_owned()).or_insert_with(|| store.read_text(file));
            let Some(source) = source.as_deref() else { continue };
            // Not an abstract class.
            let line = source.lines().nth(symbol.line as usize).unwrap_or_default();
            let head = line.find(&format!("class {}", symbol.name)).map_or(line, |i| &line[..i]);
            if head.split(|c: char| !c.is_alphanumeric()).any(|w| w == "abstract") {
                continue;
            }
            let package = crate::domain::debugger::package_of(source);
            let qualified = [package.as_str(), symbol.container.as_deref().unwrap_or(""), &symbol.name].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(".");
            let written = mx::written_class(&qualified, namespace.as_deref());
            let Some(score) = crate::domain::completion::match_score(typed, &written).or_else(|| crate::domain::completion::match_score(typed, &symbol.name).map(|s| s - 1)) else { continue };
            found.push((ProjectIndex::is_external(file), std::cmp::Reverse(score), written, package));
        }
    }
    found.sort();
    found.truncate(LIMIT);
    found.into_iter().map(|(_, _, written, package)| value_item(written, Some(package), typed, start, offset, CompletionItemKind::CLASS, rope)).collect()
}

/// The namespace of the module the manifest at `path` belongs to: its
/// build file's, or the manifest's `package`.
fn namespace(code: &CodeIndex, path: &str, text: &str) -> Option<String> {
    let root = code.root()?;
    let written = crate::usecase::merged_manifest::module_of(&root.join(path)).and_then(|(module, _)| {
        let build = ["build.gradle.kts", "build.gradle"].iter().find_map(|f| std::fs::read_to_string(module.join(f)).ok())?;
        crate::usecase::merged_manifest::build_values(&build).namespace
    });
    written.or_else(|| {
        let after = &text[text.find("package=\"")? + "package=\"".len()..];
        Some(after[..after.find('"')?].to_owned())
    })
}
