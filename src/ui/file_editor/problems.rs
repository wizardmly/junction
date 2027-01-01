//! The editor's problem highlighting: syntax errors re-checked a moment
//! after typing, the file's language server's errors and warnings, plus
//! the compiler's problems from the last build, as IntelliJ's wavy
//! underlines with the message on hover.

use gpui_kit::component::input::{Diagnostic, DiagnosticSeverity, RopeExt as _};
use gpui_kit::{App, AppContext as _, Context};

use super::FileEditor;
use crate::domain::diagnostics::{Origin, Problem, Severity};
use crate::index::service::CodeIndex;
use crate::ui::compile_service::{CompileEvent, CompileService};
use crate::infra::tree_sitter_syntax::TreeSitterSyntax;
use crate::infra::maven_versions::MavenVersions;
use crate::usecase::{check_syntax, dependency_updates};

impl FileEditor {
    /// Re-checks the syntax (after a pause when `debounce`), then shows it
    /// with the compiler's problems.
    pub(super) fn update_problems(&mut self, debounce: bool, cx: &mut Context<Self>) {
        if self.read_only() || self.image.is_some() {
            return;
        }
        // The rope: the text is copied out of it off the main thread, and
        // not at all when the next keystroke drops the task first. Only a
        // header's language depends on its text.
        let text = self.state.read(cx).text().clone();
        let header = if self.path.ends_with(".h") { text.to_string() } else { String::new() };
        let Some(lang) = CodeIndex::lang_of(&self.path, &header) else { return };
        let checker = TreeSitterSyntax::new(lang, &self.path);
        self.problems_task = Some(cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
            }
            let problems = cx.background_spawn(async move { check_syntax::check(&checker, &text.to_string()) }).await;
            this.update(cx, |this, cx| {
                this.syntax_problems = problems;
                this.show_problems(cx);
            })
            .ok();
        }));
    }

    /// A layout file: `res/layout*/x.xml`.
    fn in_layout(&self) -> bool {
        self.path.ends_with(".xml") && self.path.split('/').rev().nth(1).is_some_and(|folder| folder == "layout" || folder.starts_with("layout-"))
    }

    /// A values file: `res/values*/x.xml`.
    fn in_values(&self) -> bool {
        self.path.ends_with(".xml") && self.path.split('/').rev().nth(1).is_some_and(|folder| folder == "values" || folder.starts_with("values-"))
    }

    pub(super) fn in_manifest(&self) -> bool {
        self.path.rsplit('/').next() == Some("AndroidManifest.xml")
    }

    /// What the manifest checks read, to run off the main thread: its
    /// findings in `text`.
    fn manifest_check(&self, cx: &App) -> impl Fn(&str) -> Vec<crate::domain::layout_inspections::Finding> + Send + 'static {
        let sdk = self.layout_sdk(cx);
        let index = self.code_index.as_ref().filter(|i| i.read(cx).settled()).map(|i| i.read(cx).index.clone());
        let path = self.path.clone();
        move |text: &str| {
            let attrs = sdk.as_deref().map(crate::ui::completion::manifest_attrs);
            let none = std::collections::HashMap::new();
            let index = index.as_ref().and_then(|i| i.read().ok());
            let missing = |class: &str| index.as_ref().is_some_and(|i| !crate::index::xml_refs::resolves(i, &path, class));
            let main = path.contains("src/main/");
            crate::domain::manifest_inspections::check(text, attrs.as_ref().map_or(&none, |a| &a.0), &missing, main)
        }
    }

    /// The SDK platform's `res` folder, once the index knows it.
    fn layout_sdk(&self, cx: &App) -> Option<std::path::PathBuf> {
        self.code_index.as_ref().and_then(|index| index.read(cx).framework.read().ok().and_then(|f| f.as_ref().map(|(dir, _)| dir.clone())))
    }

    /// Alt+Enter's fixes of a layout's or values file's findings at
    /// `offset` (none elsewhere). The SDK's attributes are read by then: the check that
    /// underlined them read them.
    pub(super) fn layout_fixes(&self, text: &str, offset: usize, cx: &App) -> Vec<crate::domain::layout_inspections::QuickFix> {
        use crate::domain::layout_inspections as li;
        if self.in_values() {
            return li::fixes_at(text, li::check_values(text), offset);
        }
        if self.in_manifest() {
            return li::fixes_at(text, self.manifest_check(cx)(text), offset);
        }
        if !self.in_layout() {
            return Vec::new();
        }
        let attrs = self.layout_sdk(cx).map(|dir| crate::ui::completion::framework_attrs(&dir));
        let none = std::collections::HashMap::new();
        li::fixes_at(text, li::check(text, attrs.as_ref().map_or(&none, |a| &a.0)), offset)
    }

    /// Re-runs the inspections (after a pause when `debounce`): in a Gradle
    /// file, the newer-version check, whose lookups are cached for a day.
    pub(super) fn update_inspections(&mut self, debounce: bool, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let text = self.state.read(cx).text().clone();
        // A layout: its attributes, against the SDK's when it is known; a
        // values file: Lint's unit checks.
        let values = self.in_values();
        if self.in_layout() || values {
            let sdk = self.layout_sdk(cx);
            self.inspections_task = Some(cx.spawn(async move |this, cx| {
                if debounce {
                    cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                }
                let problems = cx
                    .background_spawn(async move {
                        use crate::domain::layout_inspections as li;
                        let text = text.to_string();
                        if values {
                            return li::problems(&text, li::check_values(&text));
                        }
                        let attrs = sdk.map(|dir| crate::ui::completion::framework_attrs(&dir));
                        let none = std::collections::HashMap::new();
                        li::problems(&text, li::check(&text, attrs.as_ref().map_or(&none, |a| &a.0)))
                    })
                    .await;
                // Shown again even when unchanged: an edit clears the
                // editor's underlines, and no syntax check redraws them in
                // XML.
                this.update(cx, |this, cx| {
                    this.inspection_problems = problems;
                    this.show_problems(cx);
                })
                .ok();
            }));
            return;
        }
        if self.in_manifest() {
            let check = self.manifest_check(cx);
            self.inspections_task = Some(cx.spawn(async move |this, cx| {
                if debounce {
                    cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                }
                let problems = cx
                    .background_spawn(async move {
                        let text = text.to_string();
                        crate::domain::layout_inspections::problems(&text, check(&text))
                    })
                    .await;
                this.update(cx, |this, cx| {
                    this.inspection_problems = problems;
                    this.show_problems(cx);
                })
                .ok();
            }));
            return;
        }
        let (text, sites) = if dependency_updates::has_sites(&self.path) {
            let text = text.to_string();
            let others = buildsrc_sources(&self.path, &self.absolute_path());
            let sites = dependency_updates::sites_with(&self.path, &text, &others);
            (text, sites)
        } else {
            (String::new(), Vec::new())
        };
        if sites.is_empty() {
            if !self.inspection_problems.is_empty() {
                self.inspection_problems.clear();
                self.show_problems(cx);
            }
            return;
        }
        self.inspections_task = Some(cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
            }
            // Its own thread: a lookup may wait on the network, which would
            // hold up a background executor thread the index needs.
            let (tx, rx) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(dependency_updates::check(&MavenVersions::new(), &text, &sites));
            });
            let Ok(problems) = rx.await else { return };
            this.update(cx, |this, cx| {
                if this.inspection_problems != problems {
                    this.inspection_problems = problems;
                    this.show_problems(cx);
                }
            })
            .ok();
        }));
    }

    /// Follows the file's language server, when one is set up for its
    /// language: sends the text after each edit (the server starts on
    /// first use) and shows what the server publishes for the file, which
    /// may come any time (after its indexing, after a save's build check).
    pub(super) fn watch_server(&mut self, cx: &mut Context<Self>) {
        if self.read_only() || self.image.is_some() {
            return;
        }
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let Some(lang) = CodeIndex::lang_of(&self.path, &text) else { return };
        if crate::index::lsp::command_for(lang).is_none() {
            return;
        }
        self.server_dirty = true;
        let path = self.path.clone();
        self.server_task = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(request) = this.update(cx, |this, cx| {
                    let text = this.server_dirty.then(|| this.text(cx));
                    let sent = text.is_some().then_some(this.server_edits);
                    (index.read(cx).server_diagnostics(path.clone(), text, this.server_revision, cx), sent)
                }) else {
                    return;
                };
                let (task, sent) = request;
                let answer = task.await;
                let Ok(()) = this.update(cx, |this, cx| {
                    let Some((revision, published)) = answer else { return };
                    // A restarted server: it hasn't seen the text.
                    if revision < this.server_revision {
                        this.server_dirty = true;
                    } else if sent == Some(this.server_edits) {
                        this.server_dirty = false;
                    }
                    this.server_revision = revision;
                    if let Some(published) = published {
                        let text = this.text(cx);
                        let problems: Vec<Problem> = published.iter().filter_map(|d| crate::domain::diagnostics::from_server(&text, d.start, d.end, d.severity, &d.message)).collect();
                        if this.server_problems.as_ref() != Some(&problems) {
                            this.server_problems = Some(problems);
                            this.show_problems(cx);
                        }
                    }
                }) else {
                    return;
                };
                cx.background_executor().timer(std::time::Duration::from_millis(700)).await;
            }
        }));
    }

    /// Follows compile on save: this file's problems from its module's
    /// last compile.
    pub(super) fn attach_compiler(&mut self, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let service = CompileService::global(cx);
        let file = self.repository.root().join(&self.own);
        let problems = service.read(cx).problems(&file);
        self.set_compiler_problems(problems, cx);
        self._subscriptions.push(cx.subscribe(&service, move |this, service, event: &CompileEvent, cx| {
            if matches!(event, CompileEvent::ProblemsChanged) {
                let problems = service.read(cx).problems(&file);
                this.set_compiler_problems(problems, cx);
            }
        }));
    }

    /// The compiler's problems for this file, from the last build.
    pub fn set_compiler_problems(&mut self, problems: Vec<Problem>, cx: &mut Context<Self>) {
        if self.compiler_problems != problems {
            self.compiler_problems = problems;
            self.show_problems(cx);
        }
    }

    /// What the editor marks, in order: syntax errors (the language
    /// server's problems instead once it has published for the file, as
    /// they include them), the compiler's problems, the inspections', what
    /// is deprecated (once when the compiler says so too) and what is
    /// unused.
    pub fn problems(&self) -> Vec<Problem> {
        let own = self.server_problems.as_ref().unwrap_or(&self.syntax_problems);
        let deprecated = &self.deprecated.problems;
        let twice = |p: &&Problem| p.message.contains("deprecat") && deprecated.iter().any(|d| d.start == p.start);
        let mut all: Vec<Problem> = own.iter().chain(&self.compiler_problems).filter(|p| !twice(p)).chain(&self.inspection_problems).chain(deprecated).chain(&self.unused.problems).cloned().collect();
        all.sort_by_key(|p| (p.start, p.end));
        // The file's highlighting level (the inspection widget's popup).
        super::inspection_popup::shown_at(self.highlight_level(), all, &self.syntax_problems)
    }

    /// The file on disk.
    pub fn absolute_path(&self) -> std::path::PathBuf {
        self.repository.root().join(&self.own)
    }

    pub(super) fn show_problems(&mut self, cx: &mut Context<Self>) {
        self.follow_deprecated(cx);
        self.follow_unused(cx);
        let all = self.problems();
        self.state.update(cx, |state, cx| {
            let text = state.text().clone();
            let Some(set) = state.diagnostics_mut() else { return };
            set.reset(&text);
            let lines = text.lines_len() as u32;
            for p in all.iter().filter(|p| p.start.line < lines) {
                let start = lsp_types::Position::new(p.start.line, p.start.col);
                let end = lsp_types::Position::new(p.end.line.min(lines - 1), p.end.col);
                let (s, e) = (text.position_to_offset(&start), text.position_to_offset(&end));
                // The compiler gives a start only: underline the token there
                // (an identifier or a string literal), as IntelliJ does.
                let e = if p.origin == Origin::Compiler { token_end(&text, s).max(e) } else { e };
                // A problem at a line's end still underlines one character.
                let end = text.offset_to_position(if e <= s { (s + 1).min(text.len()) } else { e });
                let mut shown = Diagnostic::new(start..end, p.message.clone()).with_severity(severity(p.severity));
                // Neither has a wavy line: their decorations show them.
                shown.tags = match p.origin {
                    Origin::Deprecated => Some(vec![lsp_types::DiagnosticTag::DEPRECATED]),
                    Origin::UnusedImport | Origin::UnusedDeclaration => Some(vec![lsp_types::DiagnosticTag::UNNECESSARY]),
                    _ => None,
                };
                set.push(shown);
            }
            cx.notify();
        });
        cx.notify();
    }
}

fn severity(s: Severity) -> DiagnosticSeverity {
    match s {
        Severity::Error => DiagnosticSeverity::Error,
        Severity::Warning => DiagnosticSeverity::Warning,
    }
}

/// The end of the token starting at `at`: an identifier, or a string
/// literal up to its closing quote on the same line.
fn token_end(text: &gpui_kit::component::input::Rope, at: usize) -> usize {
    let line_end = text.line_end_offset(text.offset_to_point(at).row);
    let rest = text.slice(at..line_end).to_string();
    let mut chars = rest.char_indices();
    let len = match chars.next() {
        Some((_, q @ ('"' | '\''))) => chars.find(|(_, c)| *c == q).map_or(rest.len(), |(i, c)| i + c.len_utf8()),
        Some((_, c)) if c.is_alphanumeric() || c == '_' => rest.char_indices().find(|(_, c)| !(c.is_alphanumeric() || *c == '_')).map_or(rest.len(), |(i, _)| i),
        _ => 0,
    };
    at + len
}

/// The other Kotlin / Java files of the `buildSrc` a file is in (their
/// version constants and dependency strings), none for other files.
fn buildsrc_sources(path: &str, absolute: &std::path::Path) -> Vec<String> {
    let Some(at) = path.find("buildSrc/").filter(|at| *at == 0 || path[..*at].ends_with('/')) else { return Vec::new() };
    let depth = path[at..].matches('/').count();
    let Some(dir) = absolute.ancestors().nth(depth) else { return Vec::new() };
    let mut out = Vec::new();
    let mut stack = vec![dir.join("src")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p != absolute && p.extension().is_some_and(|e| e == "kt" || e == "java") && out.len() < 200 {
                out.extend(std::fs::read_to_string(&p).ok());
            }
        }
    }
    out
}
