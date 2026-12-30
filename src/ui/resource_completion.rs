//! The popup's items after `R.`, `R.string.` and `android.R.` in Kotlin and
//! Java: see [`crate::domain::resource_completion`].

use std::path::Path;

use gpui_kit::component::input::{Rope, RopeExt as _};
use lsp_types::{CompletionItem, CompletionItemKind, CompletionItemLabelDetails, CompletionTextEdit, TextEdit};

use crate::domain::android_resources::ResourceRef;
use crate::domain::resource_completion::{self as rc, Site};
use crate::index::lang::Lang;
use crate::index::service::CodeIndex;

/// What the listing reads.
struct Request<'a> {
    site: Site,
    lang: Lang,
    path: &'a str,
    text: &'a str,
    offset: usize,
    root: &'a Path,
    code: &'a CodeIndex,
}

/// The items at `offset`, when it follows an `R` whose resources are
/// known, none when nothing of them matches; None for an `R` that isn't
/// known (a library's, a class of the project's own), which leaves the
/// usual completion to answer.
pub(crate) fn completions(code: &CodeIndex, lang: Lang, path: &str, text: &str, offset: usize, rope: &Rope) -> Option<Vec<CompletionItem>> {
    if !matches!(lang, Lang::Kotlin | Lang::Java) {
        return None;
    }
    let site = rc::site(text, offset)?;
    if crate::index::nav::comments_and_strings(text, lang).iter().any(|r| r.start < offset && offset < r.end) {
        return None;
    }
    let r = Request { site, lang, path, text, offset, root: code.root()?, code };
    let typed = &r.text[r.site.start..r.offset];
    let kind = r.site.kind.as_deref();
    let (names, import) = if r.site.framework { (framework(&r, kind, typed)?, None) } else { project(&r, kind, typed)? };
    let range = lsp_types::Range { start: rope.offset_to_position(r.site.start), end: rope.offset_to_position(r.offset) };
    let import = import.filter(|_| !r.site.imported).map(|qualified| {
        let style = if r.lang == Lang::Java { crate::domain::imports::ImportStyle::Java } else { crate::domain::imports::ImportStyle::Kotlin };
        let (at, text) = crate::domain::imports::import_edit(style, r.text, &qualified);
        let at = rope.offset_to_position(at);
        TextEdit { range: lsp_types::Range { start: at, end: at }, new_text: text }
    });
    let items = names
        .into_iter()
        .map(|name| CompletionItem {
            label: name.clone(),
            filter_text: Some(typed.to_owned()),
            kind: Some(if kind.is_some() { CompletionItemKind::FIELD } else { CompletionItemKind::CLASS }),
            label_details: kind.map(|_| CompletionItemLabelDetails { detail: None, description: Some(if kind == Some("styleable") { "IntArray" } else { "Int" }.to_owned()) }),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: name })),
            additional_text_edits: import.clone().map(|e| vec![e]),
            ..Default::default()
        })
        .collect();
    Some(items)
}

/// The project module's resources, and the import its `R` needs here.
fn project(r: &Request<'_>, kind: Option<&str>, typed: &str) -> Option<(Vec<String>, Option<String>)> {
    let index = r.code.index.read().ok()?;
    let namespaces = crate::index::module_namespaces(r.root, &index.all_files);
    let own_module = || {
        let mut cache = Default::default();
        crate::index::nav::gradle_module(r.root, r.path, &mut cache)
    };
    let (folder, namespace) = match &r.site.package {
        Some(package) => match namespaces.iter().find(|(_, n)| n == package) {
            Some((folder, namespace)) => (folder.clone(), Some(namespace.clone())),
            // A library's `R`, which isn't known.
            None if !namespaces.is_empty() => return None,
            None => (own_module(), None),
        },
        None => {
            let folder = own_module();
            let namespace = namespaces.iter().find(|(f, _)| *f == folder).map(|(_, n)| n.clone());
            (folder, namespace)
        }
    };
    let transitive = std::fs::read_to_string(r.root.join("gradle.properties")).is_ok_and(|p| rc::transitive_r(&p));
    let table = r.code.resources.read().ok()?;
    let in_module = |resource: &&ResourceRef| transitive || table.declarations(resource).iter().any(|d| rc::in_module(&d.path, &folder));
    let all: Vec<&ResourceRef> = table.resources().filter(in_module).collect();
    if all.is_empty() {
        return None;
    }
    let names = rc::listed(kind, typed, all.into_iter().map(|x| (&*x.kind, &*x.name)));
    let package = crate::domain::imports::header(r.text).package;
    let import = namespace.filter(|n| *n != package).map(|n| format!("{n}.R"));
    Some((names, import))
}

/// The SDK's public resources.
fn framework(r: &Request<'_>, kind: Option<&str>, typed: &str) -> Option<Vec<String>> {
    let (dir, table) = r.code.framework.read().ok()?.clone()?;
    let public: std::collections::HashSet<(String, String)> = std::fs::read_dir(dir.join("values"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("public"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .flat_map(|xml| rc::public_names(&xml))
        .collect();
    // An SDK without the lists shows everything it has.
    let shown = |x: &&ResourceRef| public.is_empty() || public.contains(&(x.kind.to_string(), x.name.to_string()));
    Some(rc::listed(kind, typed, table.resources().filter(shown).map(|x| (&*x.kind, &*x.name))))
}
