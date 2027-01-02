//! The project's code index as an entity: background (re)indexing with
//! progress, and the navigation queries the editor and tool windows run —
//! bridges first, then the language server, then the built-in index.

use std::future::Future;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Task};

use crate::domain::rename::Occurrence;
use crate::domain::version_catalog::{Catalog, Entry};
use super::lang::Lang;
use super::lsp::LspManager;
use super::nav::{self, Target, Usage};
use super::libraries::ExternalIndex;
use super::store::ProjectIndex;

pub enum IndexEvent {
    /// The index's content changed (files, symbols, libraries).
    Changed,
    /// Only the progress or the language servers' status did.
    Progress,
    /// The language servers published other problems (`server_problems`).
    ServerProblems,
    /// Another build variant was picked: other source sets count.
    Variants,
    /// An open file's unsaved text was indexed (its path): its
    /// declarations moved, though nothing on disk changed.
    Edited(String),
}

pub struct CodeIndex {
    root: Option<PathBuf>,
    pub index: Arc<RwLock<ProjectIndex>>,
    pub lsp: Arc<LspManager>,
    /// The Android resources of the project's `res` folders.
    pub resources: Arc<RwLock<crate::usecase::android_resources::ResourceTable>>,
    /// The Gradle version catalogs (`gradle/libs.versions.toml`).
    pub catalogs: Arc<RwLock<Vec<Catalog>>>,
    /// The Android framework's resources (`android.R`, `@android:`) of the
    /// compileSdk platform, and the folder they were read from.
    pub framework: Arc<RwLock<Option<(PathBuf, Arc<crate::usecase::android_resources::ResourceTable>)>>>,
    /// The res files' stamp the resource table was built from.
    resources_stamp: Arc<std::sync::atomic::AtomicU64>,
    /// (done, total) while files are being indexed.
    pub progress: Option<(usize, usize)>,
    updating: bool,
    /// Set while the libraries are being indexed.
    library_phase: Arc<std::sync::atomic::AtomicBool>,
    /// Another refresh was asked for while one ran.
    again: bool,
    /// The next refresh scans the libraries again (sources were downloaded).
    rescan_libraries: Arc<std::sync::atomic::AtomicBool>,
    /// The variant each Android module builds, by its folder.
    variants: Vec<(PathBuf, String)>,
    _task: Option<Task<()>>,
    _poll: Option<Task<()>>,
    /// What the language servers report for the project's files, open or
    /// not, for the Problems window's Project Errors; the revision of
    /// their diagnostics it was read at, and the read under way.
    pub server_problems: Vec<(PathBuf, Vec<crate::domain::diagnostics::Problem>)>,
    server_revision: u64,
    server_task: Option<Task<()>>,
    /// "N files, M symbols indexed…", counted once per change rather than
    /// on every frame of the status bar.
    counts: std::cell::RefCell<Option<String>>,
    /// The open files' unsaved texts, by path: what IntelliJ calls the
    /// documents, read before the files on disk.
    documents: Arc<RwLock<HashMap<String, String>>>,
}

impl EventEmitter<IndexEvent> for CodeIndex {}

/// The project's files as the editors have them: an open file's unsaved
/// text, else the file on disk. Cheap to clone and send to a background
/// task.
#[derive(Clone, Default)]
pub struct FileReader {
    root: Option<PathBuf>,
    documents: Arc<RwLock<HashMap<String, String>>>,
}

impl FileReader {
    /// `path`'s text, relative to the project or absolute.
    pub fn read(&self, path: &str) -> Option<String> {
        CodeIndex::read_file(self.root.as_deref(), &self.documents, path)
    }
}

/// The index's content changed: recount and tell the views.
macro_rules! this_changed {
    ($this:expr, $cx:expr) => {{
        $this.counts.replace(None);
        $cx.emit(IndexEvent::Changed);
    }};
}

impl CodeIndex {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // Language server progress shows in the status bar; poll it while
        // any server runs.
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    if !this.lsp.status().is_empty() {
                        cx.emit(IndexEvent::Progress);
                        this.read_server_problems(cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            root: None,
            variants: Vec::new(),
            index: Arc::default(),
            lsp: Arc::default(),
            resources: Arc::default(),
            catalogs: Arc::default(),
            framework: Arc::default(),
            resources_stamp: Arc::default(),
            progress: None,
            updating: false,
            library_phase: Arc::default(),
            again: false,
            rescan_libraries: Arc::default(),
            _task: None,
            _poll: Some(poll),
            server_problems: Vec::new(),
            server_revision: 0,
            server_task: None,
            counts: Default::default(),
            documents: Arc::default(),
        }
    }

    /// An open file's text after an edit (`None` once it is saved or
    /// closed): later reads of the file see it, and the index follows it,
    /// so the Structure view and the gutter show the declarations where
    /// they are now.
    pub fn edited(&mut self, path: String, text: Option<String>, cx: &mut Context<Self>) {
        if ProjectIndex::is_external(&path) {
            return;
        }
        let Ok(mut documents) = self.documents.write() else { return };
        let Some(text) = text else {
            documents.remove(&path);
            return;
        };
        if documents.get(&path) == Some(&text) {
            return;
        }
        documents.insert(path.clone(), text.clone());
        drop(documents);
        let index = self.index.clone();
        cx.spawn(async move |this, cx| {
            let changed = cx.background_spawn({
                let path = path.clone();
                async move { sync_editor_text(&index, &path, &text) }
            })
            .await;
            if changed {
                this.update(cx, |_, cx| cx.emit(IndexEvent::Edited(path))).ok();
            }
        })
        .detach();
    }

    /// Brings the index to an open file's text before a query that the edit
    /// itself starts, which would otherwise read declarations where they
    /// were before it.
    pub fn follow_text(&self, path: String, text: impl FnOnce() -> String + Send + 'static, cx: &mut Context<Self>) -> Task<()> {
        let index = self.index.clone();
        cx.spawn(async move |this, cx| {
            let changed = cx.background_spawn({
                let path = path.clone();
                async move { sync_editor_text(&index, &path, &text()) }
            })
            .await;
            if changed {
                this.update(cx, |_, cx| cx.emit(IndexEvent::Edited(path))).ok();
            }
        })
    }

    /// Reads what the servers published again when it changed: their
    /// errors and warnings in the project's files, columns counted on the
    /// text on disk.
    fn read_server_problems(&mut self, cx: &mut Context<Self>) {
        let revision = self.lsp.diagnostics_revision();
        let Some(root) = self.root.clone() else { return };
        if revision == self.server_revision || self.server_task.is_some() {
            return;
        }
        self.server_revision = revision;
        let lsp = self.lsp.clone();
        let read = cx.background_spawn(async move {
            let mut files: Vec<(PathBuf, Vec<crate::domain::diagnostics::Problem>)> = lsp
                .all_diagnostics()
                .into_iter()
                .filter(|(path, list)| !list.is_empty() && path.starts_with(&root))
                .filter_map(|(path, list)| {
                    let text = std::fs::read_to_string(&path).ok()?;
                    let problems: Vec<_> = list.iter().filter_map(|d| crate::domain::diagnostics::from_server(&text, d.start, d.end, d.severity, &d.message)).collect();
                    (!problems.is_empty()).then_some((path, problems))
                })
                .collect();
            files.sort_by(|a, b| a.0.cmp(&b.0));
            files
        });
        self.server_task = Some(cx.spawn(async move |this, cx| {
            let files = read.await;
            this.update(cx, |this, cx| {
                this.server_task = None;
                if this.server_problems != files {
                    this.server_problems = files;
                    cx.emit(IndexEvent::ServerProblems);
                }
            })
            .ok();
        }));
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Indexes another project (or none).
    pub fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.root == root {
            return;
        }
        self.lsp.shutdown();
        self.root = root.clone();
        self.index = Arc::default();
        self.apply_variants();
        self.resources = Arc::default();
        self.catalogs = Arc::default();
        self.framework = Arc::default();
        self.resources_stamp = Arc::default();
        self.lsp = Arc::new(LspManager::new(root.clone().unwrap_or_default()));
        self.server_problems.clear();
        self.server_revision = 0;
        self.server_task = None;
        cx.emit(IndexEvent::ServerProblems);
        self.progress = None;
        self.updating = false;
        self._task = None;
        this_changed!(self, cx);
        if root.is_some() {
            self.refresh(cx);
        }
    }

    /// The variants picked in Build Variants, by module folder: names
    /// resolve to their source sets (`src/free/`, `src/debug/`) and not the
    /// other variants'.
    pub fn set_variants(&mut self, variants: Vec<(PathBuf, String)>, cx: &mut Context<Self>) {
        self.variants = variants;
        if self.apply_variants() {
            cx.emit(IndexEvent::Variants);
        }
    }

    /// Whether the index's variants changed.
    fn apply_variants(&self) -> bool {
        let Some(root) = self.root.as_deref() else { return false };
        let picked: Vec<(String, String)> = self
            .variants
            .iter()
            .filter_map(|(dir, variant)| {
                let rel = dir.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
                Some((rel, variant.clone()))
            })
            .collect();
        let mut index = self.index.write().unwrap();
        if index.picked == picked {
            return false;
        }
        index.picked = picked;
        index.refresh_modules();
        true
    }

    /// Re-indexes what changed since the last pass.
    /// Gradle's "Download Sources" for every library shown decompiled: its
    /// sources jar into Gradle's cache, one after another, then the
    /// libraries scanned again. How many were downloaded, and why the
    /// others weren't.
    pub fn download_all_sources(&mut self, cx: &mut Context<Self>) -> Task<(usize, Vec<String>)> {
        let coordinates = super::libraries::decompiled_coordinates(&self.index.read().unwrap().external.libraries);
        let task = cx.background_spawn(async move {
            let mut failed = Vec::new();
            let mut done = 0;
            for coordinate in coordinates {
                let mut parts = coordinate.splitn(3, ':');
                let (Some(group), Some(artifact), Some(version)) = (parts.next(), parts.next(), parts.next()) else { continue };
                match crate::infra::sources_download::download(group, artifact, version) {
                    Ok(_) => done += 1,
                    Err(e) => failed.push(e),
                }
            }
            (done, failed)
        });
        cx.spawn(async move |this, cx| {
            let (done, failed) = task.await;
            if done > 0 {
                this.update(cx, |this, cx| this.rescan_libraries(cx)).ok();
            }
            (done, failed)
        })
    }

    /// Scans the libraries again: their sources changed (Download Sources).
    pub fn rescan_libraries(&mut self, cx: &mut Context<Self>) {
        self.rescan_libraries.store(true, std::sync::atomic::Ordering::Relaxed);
        self.refresh(cx);
    }

    /// Whether the project is indexed and no refresh is under way, so a
    /// name it lacks is really missing.
    pub fn settled(&self) -> bool {
        !self.updating && self.progress.is_none() && self.index.read().is_ok_and(|i| i.symbol_count() > 0)
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        if self.updating {
            self.again = true;
            return;
        }
        self.updating = true;
        let index = self.index.clone();
        let resources = self.resources.clone();
        let catalogs = self.catalogs.clone();
        let framework = self.framework.clone();
        let resources_stamp = self.resources_stamp.clone();
        let phase = self.library_phase.clone();
        let rescan = self.rescan_libraries.clone();
        // Set when the work replaced part of the index, so views reload
        // the file list only then, not on every progress tick.
        let changed_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let content = changed_flag.clone();
        let (tx, rx) = std::sync::mpsc::channel::<(usize, usize)>();
        self._task = Some(cx.spawn(async move |this, cx| {
            let work = cx.background_spawn(async move {
                // The first pass loads the cache; work on a copy so queries
                // keep answering from the old index meanwhile.
                let mut fresh = {
                    let current = index.read().ok();
                    match current {
                        Some(current) if !current.files.is_empty() || !current.all_files.is_empty() => None,
                        _ => Some(ProjectIndex::load(&root)),
                    }
                };
                // `changed`: the index views read was replaced or edited;
                // `dirty`: it differs from the cache on disk. Loading an
                // up-to-date cache is the first, not the second: rewriting
                // it took seconds at every start on big projects.
                // Building or loading the whole index frees a lot of
                // temporary memory; hand it back to the system after.
                let mut heavy = fresh.is_some();
                let (changed, dirty) = match fresh.as_mut() {
                    Some(fresh) => {
                        let dirty = fresh.update(&|done, total| {
                            tx.send((done, total)).ok();
                        });
                        (true, dirty)
                    }
                    None => {
                        // Incremental: stat everything and re-parse the changed
                        // files while queries keep using the index, then apply.
                        let changes = index.read().unwrap().scan(&|done, total| {
                            tx.send((done, total)).ok();
                        });
                        let changed = changes.is_some();
                        if let Some(changes) = changes {
                            index.write().unwrap().apply(changes);
                        }
                        (changed, changed)
                    }
                };
                if let Some(mut fresh) = fresh {
                    let mut index = index.write().unwrap();
                    if !index.picked.is_empty() {
                        fresh.picked = std::mem::take(&mut index.picked);
                        fresh.refresh_modules();
                    }
                    *index = fresh;
                }
                if changed {
                    content.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                if dirty {
                    if let Ok(index) = index.read() {
                        index.save();
                    }
                }
                rebuild_resources(&root, &resources, &resources_stamp);
                // Then the libraries, so project navigation is ready first.
                let (files, previous) = {
                    let index = index.read().unwrap();
                    (index.all_files.clone(), index.external.clone())
                };
                *catalogs.write().unwrap() = crate::infra::catalog_files::load(&root, &files);
                load_framework(&root, &files, &framework);
                let stamp = super::libraries::inputs_stamp(&root, &files);
                if rescan.swap(false, std::sync::atomic::Ordering::Relaxed) || !previous.scanned || previous.stamp != stamp {
                    phase.store(true, std::sync::atomic::Ordering::Relaxed);
                    tx.send((0, 0)).ok();
                    let libraries = super::libraries::discover(&root, &files);
                    let external = ExternalIndex::build(libraries, stamp, Some(&previous), &|done, total| {
                        tx.send((done, total)).ok();
                    });
                    index.write().unwrap().external = Arc::new(external);
                    content.store(true, std::sync::atomic::Ordering::Relaxed);
                    phase.store(false, std::sync::atomic::Ordering::Relaxed);
                    heavy = true;
                }
                if heavy {
                    release_freed_memory();
                }
            });
            // Forward progress until the work finishes.
            let mut work = std::pin::pin!(work);
            loop {
                let tick = cx.background_executor().timer(Duration::from_millis(150));
                let finished = futures_lite_poll(&mut work, tick).await;
                let latest = rx.try_iter().last();
                let done = this
                    .update(cx, |this, cx| {
                        if let Some(p) = latest {
                            this.progress = Some(p);
                        }
                        if finished {
                            this.progress = None;
                            this.updating = false;
                        }
                        let changed = changed_flag.swap(false, std::sync::atomic::Ordering::Relaxed);
                        if changed || finished {
                            this_changed!(this, cx);
                        } else {
                            cx.emit(IndexEvent::Progress);
                        }
                    })
                    .is_err();
                if finished || done {
                    break;
                }
            }
            this.update(cx, |this, cx| {
                if std::mem::take(&mut this.again) {
                    this.refresh(cx);
                }
            })
            .ok();
        }));
        this_changed!(self, cx);
    }

    /// Re-indexes one file right away (after saving it).
    pub fn refresh_file(&mut self, rel: &str, cx: &mut Context<Self>) {
        if self.root.is_none() {
            return;
        }
        let (index, rel) = (self.index.clone(), rel.to_owned());
        let (resources, root) = (self.resources.clone(), self.root.clone().unwrap_or_default());
        let catalogs = self.catalogs.clone();
        let resources_stamp = self.resources_stamp.clone();
        cx.spawn(async move |this, cx| {
            cx.background_spawn(async move {
                if let Ok(mut index) = index.write() {
                    index.refresh_file(&rel);
                }
                if rel.ends_with(".versions.toml") || rel.rsplit('/').next().is_some_and(|n| n.starts_with("settings.gradle")) {
                    let files = index.read().map(|i| i.all_files.clone()).unwrap_or_default();
                    *catalogs.write().unwrap() = crate::infra::catalog_files::load(&root, &files);
                }
                if rel.contains("/res/") || rel.starts_with("res/") {
                    rebuild_resources(&root, &resources, &resources_stamp);
                }
            })
            .await;
            this.update(cx, |this, cx| this_changed!(this, cx)).ok();
        })
        .detach();
    }

    pub fn lang_of(path: &str, text: &str) -> Option<Lang> {
        let lang = if ProjectIndex::is_external(path) { super::libraries::library_lang(path)? } else { Lang::from_path(path)? };
        Some(if path.ends_with(".h") { Lang::for_header(text) } else { lang })
    }

    /// Go to Declaration: bridge sites, then the language server, then the
    /// built-in index. Paths in the result are relative to the root when
    /// inside it, absolute otherwise.
    pub fn definitions(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Vec<Target>> {
        let task = self.go_to(path, text, offset, cx);
        cx.background_spawn(async move {
            match task.await {
                Nav::Targets(targets) => targets,
                Nav::Declaration => Vec::new(),
            }
        })
    }

    /// The framework resource referenced at `offset`, or declared there in
    /// the SDK's res folder, and its declarations.
    fn framework_resource_at(&self, path: &str, text: &str, offset: usize) -> Option<(crate::domain::android_resources::ResourceRef, Vec<crate::domain::android_resources::Declaration>)> {
        use crate::domain::android_resources as res;
        let res_dir = self.framework.read().ok()?.as_ref().map(|(d, _)| d.clone())?;
        let table = self.framework_table()?;
        let r = res::framework_reference_at(path, text, offset).or_else(|| Path::new(path).starts_with(&res_dir).then(|| res::declaration_at(path, text, offset)).flatten())?;
        let declarations = table.declarations(&r).to_vec();
        (!declarations.is_empty()).then_some((r, declarations))
    }

    /// The framework's resource table, once read.
    /// Go to Declaration on an XML attribute's name (`android:gravity`,
    /// `app:barWidth`) or on one of its enum or flag values: the `<attr>`
    /// defining it in the SDK's or the project's attrs.xml, or the value's
    /// `<enum>` / `<flag>` there, as Android Studio goes.
    fn xml_attribute_nav(&self, path: &str, text: &str, offset: usize) -> Option<Nav> {
        use crate::domain::xml_value_completion as xv;
        if !path.ends_with(".xml") {
            return None;
        }
        let (name, value) = match xv::attribute_name_at(text, offset) {
            Some((name, _)) => (name, None),
            None => xv::value_word_at(text, offset).map(|(a, w)| (a, Some(w)))?,
        };
        let (prefix, local) = name.split_once(':')?;
        let root = self.root.clone().unwrap_or_default();
        let targets = if prefix == "android" {
            attr_targets(&*self.framework_table()?, &root, local, value.as_deref())
        } else if Some(prefix) == xv::res_auto_prefix(text).as_deref() {
            attr_targets(&*self.resources.read().ok()?, &root, local, value.as_deref())
        } else {
            return None;
        };
        (!targets.is_empty()).then_some(Nav::Targets(targets))
    }

    pub fn framework_table(&self) -> Option<Arc<crate::usecase::android_resources::ResourceTable>> {
        self.framework.read().ok()?.as_ref().map(|(_, t)| t.clone())
    }

    /// Go to Declaration / Ctrl+click: where the identifier at `offset` is
    /// declared, or that it is a declaration itself (IntelliJ then shows
    /// its usages). Locals first, then bridges, the language server and the
    /// index. Off the main thread: it parses the file.
    pub fn go_to(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Nav> {
        // A version catalog entry: its line in the catalog.
        if let Some(nav) = catalog_nav(&self.catalogs.read().unwrap(), &path, &text, offset) {
            return Task::ready(nav);
        }
        // A framework resource's declaration in the SDK: its usages.
        if self.framework.read().unwrap().as_ref().is_some_and(|(dir, _)| Path::new(&path).starts_with(dir)) && crate::domain::android_resources::declaration_at(&path, &text, offset).is_some() {
            return Task::ready(Nav::Declaration);
        }
        // An Android resource: its declarations in the res folders.
        if let Some(nav) = resource_nav(&self.resources.read().unwrap(), &path, &text, offset) {
            return Task::ready(nav);
        }
        // The framework's (`android.R.string.ok`, `@android:color/white`): in the SDK.
        if let Some(nav) = self.framework_table().and_then(|t| framework_nav(&t, &path, &text, offset)) {
            return Task::ready(nav);
        }
        // An XML attribute's name or enum value: its `<attr>` in attrs.xml.
        if let Some(nav) = self.xml_attribute_nav(&path, &text, offset) {
            return Task::ready(nav);
        }
        // A class named in a manifest, layout or navigation graph.
        if crate::domain::xml_classes::at(&path, &text, offset).is_some() {
            let index = self.index.clone();
            return cx.background_spawn(async move { Nav::Targets(super::xml_refs::targets(&index.read().unwrap(), &path, &text, offset).unwrap_or_default()) });
        }
        // A Groovy build script's `buildSrc` names (`Deps.coreKtx`).
        if super::groovy_scripts::is_groovy_script(&path) {
            let index = self.index.clone();
            return cx.background_spawn(async move { Nav::Targets(super::groovy_scripts::targets(&index.read().unwrap(), &text, offset)) });
        }
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(Nav::Targets(Vec::new())) };
        let (index, lsp) = (self.index.clone(), self.lsp.clone());
        cx.background_spawn(async move {
            sync_editor_text(&index, &path, &text);
            // `name = …` in a call: the callee's parameter, even when a
            // local of the same name is in scope (`key = key`).
            if let Some(special @ super::special::Special::NamedArg { .. }) = super::special::classify(lang, &text, offset) {
                let targets = super::special::targets(&index.read().unwrap(), &root, &path, lang, &text, offset, special);
                if targets.iter().any(|t| t.label.starts_with("parameter")) {
                    return Nav::Targets(targets);
                }
            }
            // A parameter or local variable: its declaration in this file.
            if let Some(local) = super::locals::resolve(lang, &text, offset) {
                if local.on_decl {
                    return Nav::Declaration;
                }
                let (line, col) = nav::position(&text, local.decl);
                let name = nav::name_at(lang, &text, offset).map(|(w, _)| w).unwrap_or_default();
                return Nav::Targets(vec![Target { path, line, col, name, label: format!("{} · {}", if local.type_parameter { "type parameter" } else { "local" }, lang.name()), container: None }]);
            }
            // `this`, `super`, `it`, `field`, a named argument.
            if let Some(special) = super::special::classify(lang, &text, offset) {
                let targets = super::special::targets(&index.read().unwrap(), &root, &path, lang, &text, offset, special);
                if !targets.is_empty() {
                    return Nav::Targets(targets);
                }
            }
            let local = {
                let index = index.read().unwrap();
                let bridged = nav::bridge_definitions(&index, &path, &text, offset);
                if !bridged.is_empty() {
                    return Nav::Targets(bridged);
                }
                if symbol_declared_at(&index, &path, &text, offset, false) {
                    return Nav::Declaration;
                }
                nav::definitions(&index, &path, lang, &text, offset)
            };
            // The server is exact but may still be loading the project; when
            // the index already has an answer, don't wait long for it.
            let patience = if local.is_empty() { Duration::from_secs(10) } else { Duration::from_millis(600) };
            let file = root.join(&path);
            // A server still starting doesn't hold up an answer the index
            // has; without one, it gets the same patience to come up.
            let client = match ProjectIndex::is_external(&path) {
                true => None,
                false if local.is_empty() => lsp.client_within(lang, &file, patience),
                false => lsp.client(lang, &file),
            };
            // Nor does one still loading the project (rust-analyzer on a big
            // workspace answers only once it has).
            let loading = client.as_ref().is_some_and(|c| c.progress.lock().is_ok_and(|p| p.is_some()));
            if let Some(client) = client.filter(|_| local.is_empty() || !loading) {
                let (line, col) = nav::position(&text, offset);
                if let Ok(locations) = client.definition(&file, lang, &text, line, col, patience) {
                    if !locations.is_empty() {
                        return Nav::Targets(locations.into_iter().map(|l| server_target(&root, l, lang)).collect());
                    }
                }
            }
            // A C prototype nothing else defines: its usages, too.
            if local.is_empty() && symbol_declared_at(&index.read().unwrap(), &path, &text, offset, true) {
                return Nav::Declaration;
            }
            Nav::Targets(local)
        })
    }

    /// Starts the language server for a file as soon as it opens, so the
    /// first navigation doesn't wait for the server to load the project.
    pub fn warm_up(&self, path: &str, text: String, cx: &App) {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(path, &text)) else { return };
        let (lsp, file) = (self.lsp.clone(), root.join(path));
        cx.background_spawn(async move {
            if let Some(client) = lsp.client(lang, &file) {
                client.sync(&file, lang, &text).ok();
            }
        })
        .detach();
    }

    /// Quick Documentation: the server's hover, else the declaration and its
    /// doc comment.
    pub fn hover(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Option<String>> {
        self.hover_in(path, text, offset, true, cx)
    }

    /// Quick Documentation in `text` that is not the editor's (a completion
    /// item put in, IntelliJ's lookup documentation): the index answers
    /// from it without taking it in, and no language server is asked.
    pub fn preview_hover(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Option<String>> {
        self.hover_in(path, text, offset, false, cx)
    }

    fn hover_in(&self, path: String, text: String, offset: usize, editor_text: bool, cx: &App) -> Task<Option<String>> {
        if let Some((catalog, entry, _)) = catalog_entry_at(&self.catalogs.read().unwrap(), &path, &text, offset) {
            let value = catalog.describe(&entry);
            let value = if value.is_empty() { String::new() } else { format!("\n\n```\n{value}\n```") };
            return Task::ready(Some(format!("`{}`{value}\n\n{}", catalog.accessor_of(&entry), catalog.path)));
        }
        let project = resource_at(&path, &text, offset).map(|(r, _)| (false, r));
        if let Some((framework, r)) = project.or_else(|| Some((true, crate::domain::android_resources::framework_reference_at(&path, &text, offset)?))) {
            let table = if framework { self.framework_table() } else { None };
            let declared = match &table {
                Some(table) => !table.declarations(&r).is_empty(),
                None => !framework && !self.resources.read().unwrap().declarations(&r).is_empty(),
            };
            if declared {
                return self.resource_hover(framework, r, table, path, cx);
            }
        }
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(None) };
        let (index, lsp, documents) = (self.index.clone(), self.lsp.clone(), self.documents.clone());
        cx.background_spawn(async move {
            nav::name_at(lang, &text, offset)?;
            if editor_text {
                sync_editor_text(&index, &path, &text);
            }
            if let Some(client) = (editor_text && !ProjectIndex::is_external(&path)).then(|| lsp.client(lang, &root.join(&path))).flatten() {
                let (line, col) = nav::position(&text, offset);
                if let Ok(Some(markdown)) = client.hover(&root.join(&path), lang, &text, line, col, Duration::from_secs(2)) {
                    return Some(markdown);
                }
            }
            // A parameter or local variable, a named argument: the binding,
            // as Go to Declaration finds it.
            if let Some(special @ super::special::Special::NamedArg { .. }) = super::special::classify(lang, &text, offset) {
                let targets = super::special::targets(&index.read().unwrap(), &root, &path, lang, &text, offset, special);
                if let Some(t) = targets.first().filter(|t| t.label.starts_with("parameter")) {
                    let file = if ProjectIndex::is_external(&t.path) { PathBuf::from(&t.path) } else { root.join(&t.path) };
                    let source = if t.path == path { text.clone() } else { std::fs::read_to_string(file).ok()? };
                    let at = super::special::byte_offset(&source, t.line, t.col)?;
                    return binding_doc(&index, &root, lang, &source, at, &t.path);
                }
            }
            // Kotlin's implicit `it`: `it: Type`, as K2 shows it.
            if lang == Lang::Kotlin {
                let receiver = |at: usize, name: &str| super::type_info::receiver_type(&index.read().unwrap(), lang, &text, at, name);
                if let Some(shown) = super::type_info::kotlin_implicit_it(&text, offset, &receiver) {
                    let place = place(&index.read().unwrap(), &path);
                    return Some(format!("```{}\n{shown}\n```\nparameter · {} · {place}", lang.language_id(), lang.name()));
                }
            }
            // A class member (a property) is the index's: "property", not "local variable".
            if let Some(local) = super::locals::resolve(lang, &text, offset).filter(|l| !l.member) {
                return binding_doc(&index, &root, lang, &text, local.decl, &path);
            }
            let targets = {
                let index = index.read().unwrap();
                // On a declaration's name: that declaration, not others of its name.
                if symbol_declared_at(&index, &path, &text, offset, true) {
                    let (word, range) = nav::name_at(lang, &text, offset)?;
                    let (line, col) = nav::position(&text, range.start);
                    let s = index.file(&path)?.symbols.iter().find(|s| s.line == line && s.col == col && s.name == word)?;
                    vec![Target { path: path.clone(), line, col, name: word, label: format!("{} · {}", s.kind.label(), lang.name()), container: s.container.clone() }]
                } else {
                    nav::definitions(&index, &path, lang, &text, offset)
                }
            };
            let target = targets.first()?;
            // This file's unsaved text, where the index's lines are.
            let source = if target.path == path { text.clone() } else { Self::read_file(Some(&root), &documents, &target.path)? };
            let declaration = super::quick_doc::declaration(&source, target.line)?;
            let mut out = format!("```{}\n{declaration}\n```\n", lang.language_id());
            if let Some(doc) = super::quick_doc::doc_comment(&source, target.line) {
                out.push_str(&doc);
                out.push_str("\n\n");
            }
            let place = place(&index.read().unwrap(), &target.path);
            let location = match &target.container {
                Some(c) => format!("{} · {c} · {place}", target.label),
                None => format!("{} · {place}", target.label),
            };
            out.push_str(&location);
            if targets.len() > 1 {
                out.push_str(&format!(" (+{} more)", targets.len() - 1));
            }
            Some(out)
        })
    }

    /// Quick Documentation of a declared resource: its value in every
    /// configuration, drawn off the main thread.
    fn resource_hover(&self, framework: bool, r: crate::domain::android_resources::ResourceRef, framework_table: Option<Arc<crate::usecase::android_resources::ResourceTable>>, path: String, cx: &App) -> Task<Option<String>> {
        let (resources, documents, root) = (self.resources.clone(), self.documents.clone(), self.root.clone().unwrap_or_default());
        cx.background_spawn(async move {
            let table = resources.read().ok()?;
            let read = |file: &str| Self::read_file(Some(&root), &documents, file);
            let doc = crate::usecase::resource_doc::ResourceDoc { table: &table, framework: framework_table.as_deref(), root: &root, read: &read };
            if let Some(shown) = doc.render(&r, framework, &path) {
                return Some(shown);
            }
            // An id, a layout…: where it is declared.
            let table = framework_table.as_deref().unwrap_or(&table);
            let first = table.declarations(&r).first()?;
            let value = table.value(&r).map(|v| format!(" = {v}")).unwrap_or_default();
            let name = if framework { format!("@android:{}/{}", r.kind, r.name) } else { r.xml() };
            Some(format!("`{name}`{value}\n\n{} · {}", first.folder, first.path))
        })
    }

    /// Find Usages of the identifier at `offset`.
    pub fn usages(&self, path: String, text: String, offset: usize, cx: &App) -> Task<(String, Vec<Usage>)> {
        self.usages_reporting(path, text, offset, Default::default(), cx)
    }

    /// [`usages`](Self::usages), telling `progress` how far it is.
    pub fn usages_reporting(&self, path: String, text: String, offset: usize, progress: Arc<nav::SearchProgress>, cx: &App) -> Task<(String, Vec<Usage>)> {
        let Some(root) = self.root.clone() else { return Task::ready((String::new(), Vec::new())) };
        if let Some((catalog, entry, _)) = catalog_entry_at(&self.catalogs.read().unwrap(), &path, &text, offset) {
            let catalogs = self.catalogs.read().unwrap().clone();
            return cx.background_spawn(async move { catalog_usages(&root, &catalogs, &catalog, &entry) });
        }
        // A framework resource (`android.R.color.white`, `@android:color/white`,
        // or its declaration in the SDK): its uses in the project.
        if let Some((r, declarations)) = self.framework_resource_at(&path, &text, offset) {
            let pattern = crate::domain::android_resources::framework_usage_pattern(&r);
            return cx.background_spawn(async move { resource_usages(&root, &r, declarations, pattern) });
        }
        // A class's name in XML: the class's usages.
        if let Some((path, text, offset)) = self.xml_class(&path, &text, offset) {
            return self.usages_reporting(path, text, offset, progress, cx);
        }
        // `binding.titleText` is the view's id.
        if let Some(r) = self.view_at(&path, &text, offset).or_else(|| resource_at(&path, &text, offset).map(|(r, _)| r)) {
            let declarations = self.resources.read().unwrap().declarations(&r).to_vec();
            if !declarations.is_empty() {
                let pattern = crate::domain::android_resources::usage_pattern(&r);
                let index = self.index.clone();
                return cx.background_spawn(async move {
                    let files: Vec<String> = declarations.iter().map(|d| d.path.to_string()).collect();
                    let (word, mut found) = resource_usages(&root, &r, declarations, pattern);
                    if &*r.kind == "id" {
                        let index = index.read().unwrap();
                        let files: Vec<&str> = files.iter().map(String::as_str).collect();
                        for (path, line, col, text) in super::view_binding::usages(&index, &root, &r.name, &files) {
                            found.push(Usage { path, line, col, text, group: "Resource references in code".into() });
                        }
                    }
                    (word, found)
                });
            }
        }
        let lang = Self::lang_of(&path, &text);
        let (index, lsp, documents) = (self.index.clone(), self.lsp.clone(), self.documents.clone());
        cx.background_spawn(async move {
            let Some((mut word, _)) = nav::name_at(lang, &text, offset) else { return (String::new(), Vec::new()) };
            sync_editor_text(&index, &path, &text);
            // A named argument: its parameter's usages.
            if let Some(lang) = lang {
                if let Some(special @ super::special::Special::NamedArg { .. }) = super::special::classify(lang, &text, offset) {
                    let index = index.read().unwrap();
                    let targets = super::special::targets(&index, &root, &path, lang, &text, offset, special);
                    if let Some(t) = targets.iter().find(|t| t.label.starts_with("parameter")) {
                        let file = if ProjectIndex::is_external(&t.path) { PathBuf::from(&t.path) } else { root.join(&t.path) };
                        let source = if t.path == path { Some(text.clone()) } else { std::fs::read_to_string(file).ok() };
                        if let Some(source) = source {
                            let target_lang = index.file(&t.path).map_or(lang, |e| e.lang);
                            if let Some(decl) = super::special::byte_offset(&source, t.line, t.col) {
                                let mut found = parameter_usages(&index, &root, &t.path, &source, decl, target_lang);
                                let own = t.path.clone();
                                classify_usages(&index, &mut found, super::usage_types::Target::Variable, |p| if p == own { Some(source.clone()) } else { Self::read_file(Some(&root), &documents, p) });
                                return (word, found);
                            }
                        }
                    }
                }
            }
            // A parameter or local variable: its uses in its scope.
            if let Some((lang, local)) = lang.and_then(|lang| super::locals::resolve(lang, &text, offset).map(|l| (lang, l))).filter(|(_, l)| !l.member) {
                let index = index.read().unwrap();
                let mut found = parameter_usages(&index, &root, &path, &text, local.decl, lang);
                let target = if local.type_parameter { super::usage_types::Target::Class } else { super::usage_types::Target::Variable };
                classify_usages(&index, &mut found, target, |_| Some(text.clone()));
                return (word, found);
            }
            // The open files as the editors have them, unsaved changes and all.
            let mut open = documents.read().map(|d| d.clone()).unwrap_or_default();
            if !ProjectIndex::is_external(&path) {
                open.insert(path.clone(), text.clone());
            }
            // Kotlin's `label.text`: Java's `getText()`.
            let mut accessor = None;
            if lang == Some(Lang::Kotlin) {
                let index = index.read().unwrap();
                if let [only] = &nav::definitions(&index, &path, Lang::Kotlin, &text, offset)[..]
                    && only.name != word
                    && index.file(&only.path).is_some_and(|e| e.lang == Lang::Java)
                    && !symbol_declared_at(&index, &path, &text, offset, true)
                {
                    word = only.name.clone();
                    accessor = Some((only.path.clone(), only.line));
                }
            }
            let mut found = {
                let index = index.read().unwrap();
                let mut found = nav::usages_with(&index, &root, &word, lang, &open);
                // From a library's source: that library's usages too.
                if let Some(library) = ProjectIndex::is_external(&path).then(|| index.external.library_of(&path)).flatten() {
                    found.extend(nav::library_usages(&index, &library.files, &word));
                }
                found
            };
            // Only the symbol's: uses resolving to another of its name go
            // (another class's `add`, a parameter), as IntelliJ finds references.
            let mut target = super::usage_types::Target::Unknown;
            if let Some(lang) = lang {
                let index = index.read().unwrap();
                let declaration = if accessor.is_some() {
                    accessor.clone().filter(|(p, _)| !ProjectIndex::is_external(p))
                } else if symbol_declared_at(&index, &path, &text, offset, true) {
                    Some((path.clone(), nav::position(&text, nav::name_at(lang, &text, offset).map_or(offset, |(_, r)| r.start)).0))
                } else {
                    let targets = nav::definitions(&index, &path, lang, &text, offset);
                    match &targets[..] {
                        [only] if !ProjectIndex::is_external(&only.path) => Some((only.path.clone(), only.line)),
                        _ => None,
                    }
                };
                // A private Kotlin / Java member or top-level declaration:
                // used only in its class or file, as IntelliJ's use scope has it.
                if let Some((decl_path, decl_line)) = &declaration {
                    if let Some((from, to)) = private_scope(&index, &root, decl_path, *decl_line, &word, (&path, &text)) {
                        found.retain(|u| u.path == *decl_path && (from..=to).contains(&u.line));
                    } else if let Some(module) = internal_module(&index, &root, decl_path, *decl_line, &word, (&path, &text)) {
                        // An `internal` Kotlin declaration: its Gradle module only.
                        let mut cache = std::collections::HashMap::new();
                        found.retain(|u| nav::gradle_module(&root, &u.path, &mut cache) == module);
                    }
                }
                // What the symbol is, for the usage types below.
                target = declaration
                    .as_ref()
                    .and_then(|(p, l)| {
                        let symbol = index.file(p)?.symbols.iter().find(|s| s.line == *l && s.name == word)?;
                        let object = symbol.kind == super::symbols::SymbolKind::Class && symbol.detail.as_deref() == Some("object");
                        Some(if object { super::usage_types::Target::Object } else { super::usage_types::Target::of(symbol.kind) })
                    })
                    .unwrap_or(super::usage_types::Target::Unknown);
                let mut texts: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
                let read = |p: &str| if p == path { Some(text.clone()) } else { Self::read_file(Some(&root), &documents, p) };
                let resolved = declaration.as_ref().is_some_and(|(p, l)| nav::retain_same(&index, p, *l, &word, &read, &progress, &mut found));
                if !resolved {
                    // A library's symbol: a doc comment that names another isn't told by the word alone.
                    let ours = nav::definitions(&index, &path, lang, &text, offset);
                    found.retain(|u| {
                        let file = texts.entry(u.path.clone()).or_insert_with(|| if u.path == path { Some(text.clone()) } else { Self::read_file(Some(&root), &documents, &u.path) });
                        let (Some(t), Some(lang)) = (file.as_deref(), index.file(&u.path).map(|e| e.lang)) else { return true };
                        let Some((_, named)) = crate::domain::rename::offset_of(t, u.line, u.col).and_then(|at| super::doc_links::at(&index, &u.path, lang, t, at)) else { return true };
                        named.iter().any(|n| ours.iter().any(|o| (&o.path, o.line) == (&n.path, n.line)))
                    });
                }
                // Manifests, layouts and navigation graphs write a class's name.
                if target == super::usage_types::Target::Class
                    && let Some((p, l)) = &declaration
                {
                    found.extend(super::xml_refs::usages(&index, &root, p, *l, &word, &open));
                }
                if let Some((p, l)) = accessor.as_ref().or(declaration.as_ref()) {
                    // Kotlin reads or writes a property there.
                    let mut uses = super::java_properties::usages(&index, &root, p, *l, &word, &open);
                    classify_usages(&index, &mut uses, super::usage_types::Target::Variable, |p| Self::read_file(Some(&root), &documents, p));
                    found.extend(uses);
                }
            }
            // IntelliJ's Group by Usage Type: Kotlin / Java uses grouped by
            // what they are (Function call, Value read, …), not by language.
            if lang.is_some() {
                let index = index.read().unwrap();
                classify_usages(&index, &mut found, target, |p| if p == path { Some(text.clone()) } else { Self::read_file(Some(&root), &documents, p) });
            }
            // `buildSrc` names used in Groovy build scripts (not indexed).
            let declared: Vec<(String, u32)> = found.iter().filter(|u| u.group == "Declarations" && !super::groovy_scripts::is_groovy_script(&u.path)).map(|u| (u.path.clone(), u.line)).collect();
            if !declared.is_empty() {
                let index = index.read().unwrap();
                found.extend(super::groovy_scripts::usages(&index, &root, &word, &declared));
            }
            // The server's references are exact; mark them and add any the
            // text search missed.
            if let Some(lang) = lang {
                if let Some(client) = (!ProjectIndex::is_external(&path)).then(|| lsp.client(lang, &root.join(&path))).flatten() {
                    let (line, col) = nav::position(&text, offset);
                    if let Ok(refs) = client.references(&root.join(&path), lang, &text, line, col) {
                        for r in refs {
                            let rel = r.path.strip_prefix(&root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| r.path.to_string_lossy().into_owned());
                            if let Some(u) = found.iter_mut().find(|u| u.path == rel && u.line == r.line) {
                                if u.group == lang.name() {
                                    u.group = format!("{} (verified)", lang.name());
                                }
                                continue;
                            }
                            let text = std::fs::read_to_string(&r.path).ok().and_then(|t| t.lines().nth(r.line as usize).map(|l| l.trim().to_owned())).unwrap_or_default();
                            found.push(Usage { path: rel, line: r.line, col: r.col, text, group: format!("{} (verified)", lang.name()) });
                        }
                    }
                }
            }
            (word, found)
        })
    }

    /// Safe Delete's search in comments and strings: the whole-word
    /// occurrences of `word` there, across the project (files on disk).
    pub fn text_occurrences(&self, word: String, cx: &App) -> Task<Vec<Occurrence>> {
        let Some(root) = self.root.clone() else { return Task::ready(Vec::new()) };
        let index = self.index.clone();
        cx.background_spawn(async move {
            let index = index.read().unwrap();
            let mut hits = nav::rename_hits(&index, &root, &word);
            hits.retain(|o| !o.code);
            hits.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
            hits
        })
    }

    /// The declaration of the class named at `offset` of an XML file, as
    /// (path, text, offset), for what starts from the code.
    fn xml_class(&self, path: &str, text: &str, offset: usize) -> Option<(String, String, usize)> {
        let index = self.index.read().ok()?;
        let target = super::xml_refs::targets(&index, path, text, offset)?.into_iter().find(|t| !ProjectIndex::is_external(&t.path))?;
        let source = index.read_text(&target.path)?;
        let at = crate::domain::rename::offset_of(&source, target.line, target.col)?;
        Some((target.path, source, at))
    }

    /// What Rename (Shift+F6) at `offset` renames: a parameter or local's
    /// uses in its scope, or the symbol's whole-word occurrences across the
    /// project, as Android Studio's Rename dialog lists them. Files are
    /// read from disk: save them first.
    /// Safe Delete of files and folders: the uses, outside them, of their
    /// files' top-level declarations and of the resources no file left
    /// behind declares.
    pub fn delete_usages(&self, paths: Vec<String>, cx: &App) -> Task<Vec<Usage>> {
        use crate::domain::android_resources::{binding_class, file_resource, usage_pattern};
        let Some(root) = self.root.clone() else { return Task::ready(Vec::new()) };
        let files: Vec<String> = paths
            .iter()
            .flat_map(|p| {
                if !root.join(p).is_dir() {
                    return vec![p.clone()];
                }
                let inside = format!("{p}/");
                super::store::list_files(&root).into_iter().filter(|f| f.starts_with(&inside)).collect()
            })
            .collect();
        let gone: HashSet<String> = files.iter().cloned().collect();
        let (mut declared, mut resources, mut searched) = (Vec::new(), Vec::new(), HashSet::new());
        for path in &files {
            if let Some((r, _)) = file_resource(path) {
                // Another folder's file keeps the resource.
                let kept = self.resources.read().unwrap().declarations(&r).iter().any(|d| !gone.contains(&*d.path));
                if !kept && searched.insert(r.clone()) {
                    let mut pattern = usage_pattern(&r);
                    if &*r.kind == "layout" {
                        pattern = format!(r"{pattern}|\b{}\b", binding_class(&r.name));
                    }
                    let root = root.clone();
                    resources.push(cx.background_spawn(async move { resource_usages(&root, &r, Vec::new(), pattern).1 }));
                }
                continue;
            }
            let lang = match path.rsplit('.').next() {
                Some("kt") => Lang::Kotlin,
                Some("java") => Lang::Java,
                _ => continue,
            };
            let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
            for symbol in super::symbols::extract(lang, &text).into_iter().filter(|s| s.container.is_none()) {
                if let Some(offset) = crate::domain::rename::offset_of(&text, symbol.line, symbol.col) {
                    declared.push(self.usages(path.clone(), text.clone(), offset, cx));
                }
            }
        }
        cx.background_spawn(async move {
            let mut found = Vec::new();
            for task in declared {
                found.extend(task.await.1);
            }
            for task in resources {
                found.extend(task.await);
            }
            found.retain(|u| !gone.contains(&u.path));
            found.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
            found.dedup_by(|a, b| (&a.path, a.line) == (&b.path, b.line));
            found
        })
    }

    /// Refactor › Move of files and folders (`moves`: from → to): the files
    /// that move, and the edits keeping their code's references, as (path
    /// before the move, old text, new text).
    pub fn move_refactoring(&self, moves: Vec<(String, String)>, cx: &App) -> Task<(Vec<(String, String)>, Vec<(String, String, String)>)> {
        let Some(root) = self.root.clone() else { return Task::ready(Default::default()) };
        let plan = super::move_refactoring::plan(&root, super::store::list_files(&root), &moves);
        let searches: Vec<_> = plan.searches.iter().map(|s| self.usages(s.path.clone(), s.text.clone(), s.offset, cx)).collect();
        cx.background_spawn(async move {
            let mut found = Vec::new();
            for search in searches {
                found.push(search.await.1);
            }
            (plan.moves.clone(), super::move_refactoring::edits(&root, plan, found))
        })
    }

    /// F6 on a top-level declaration: its move into another file.
    pub fn move_declarations(&self, request: super::move_declarations::Request, cx: &App) -> Task<super::move_declarations::Moved> {
        let Some(root) = self.root.clone() else { return Task::ready(Default::default()) };
        let files = super::store::list_files(&root);
        let searches = super::move_declarations::searches(&root, &files, &request);
        let found: Vec<_> = searches.iter().map(|s| self.usages(s.path.clone(), s.text.clone(), s.offset, cx)).collect();
        cx.background_spawn(async move {
            let mut usages = Vec::new();
            for search in found {
                usages.push(search.await.1);
            }
            super::move_declarations::edits(&root, files, &request, &searches, usages)
        })
    }

    /// What [`Self::move_refactoring`]'s `moves` would collide with.
    pub fn move_clashes(&self, moves: &[(String, String)]) -> Vec<String> {
        let Some(root) = &self.root else { return Vec::new() };
        self.index.read().map(|index| super::move_clashes::clashes(&index, root, moves)).unwrap_or_default()
    }

    /// Refactor › Rename on a source package's folder.
    pub fn package_target(&self, dir: &str, cx: &App) -> Task<Result<RenameTarget, String>> {
        let Some(root) = self.root.clone() else { return Task::ready(Err("Cannot perform refactoring.".into())) };
        let dir = dir.to_owned();
        cx.background_spawn(async move { super::package_rename::target(&root, &super::store::list_files(&root), &dir) })
    }

    /// Refactor › Rename on a resource's file (`res/drawable/ic.png`).
    pub fn resource_file_target(&self, path: &str, cx: &App) -> Task<Result<RenameTarget, String>> {
        let (Some(root), Some((r, _))) = (self.root.clone(), crate::domain::android_resources::file_resource(path)) else { return Task::ready(Err("Cannot perform refactoring.".into())) };
        let declarations = self.resources.read().unwrap().declarations(&r).to_vec();
        let path = path.to_owned();
        cx.background_spawn(async move {
            let mut target = super::resource_rename::target(&root, &r, &declarations)?;
            target.declaration = path;
            Ok(target)
        })
    }

    /// The files that are the resource `kind` `name`, one per folder.
    pub fn resource_files(&self, kind: &str, name: &str) -> Vec<String> {
        let r = crate::domain::android_resources::ResourceRef::new(kind, name);
        let table = self.resources.read().unwrap();
        table.declarations(&r).iter().filter(|d| crate::domain::android_resources::file_resource(&d.path).is_some()).map(|d| d.path.to_string()).collect()
    }

    /// The id of the view a binding field at `offset` names.
    /// The "Problems Detected" of renaming a resource of the rename target's
    /// `kind` ("string resource") to a name the project has already.
    pub fn resource_conflicts(&self, kind: &str, old: &str, new: &str) -> Vec<String> {
        let Some(kind) = kind.strip_suffix(" resource") else { return Vec::new() };
        let Ok(resources) = self.resources.read() else { return Vec::new() };
        let declared = |name: &str| resources.declarations(&crate::domain::android_resources::ResourceRef::new(kind, name)).iter().filter(|d| !ProjectIndex::is_external(&d.path));
        super::resource_rename::conflicts(kind, new, declared(old), declared(new))
    }

    fn view_at(&self, path: &str, text: &str, offset: usize) -> Option<crate::domain::android_resources::ResourceRef> {
        if !matches!(Self::lang_of(path, text), Some(super::lang::Lang::Java | super::lang::Lang::Kotlin)) {
            return None;
        }
        let index = self.index.read().ok()?;
        let (id, _) = super::view_binding::at(&index, path, text, offset, false).into_iter().find(|(id, _)| !id.is_empty())?;
        Some(crate::domain::android_resources::ResourceRef::new("id", &id))
    }

    /// A renamed id's view binding fields: (their old name, the new one,
    /// where the code writes them).
    pub fn binding_field_rename(&self, old: &str, new: &str) -> (String, String, Vec<Occurrence>) {
        let fields = (super::view_binding::field_name(old), super::view_binding::field_name(new));
        let (Some(root), Ok(index)) = (self.root.as_deref(), self.index.read()) else { return (fields.0, fields.1, Vec::new()) };
        let declarations = self.resources.read().unwrap().declarations(&crate::domain::android_resources::ResourceRef::new("id", old)).to_vec();
        let layouts: Vec<&str> = declarations.iter().map(|d| &*d.path).collect();
        let occurrences = super::view_binding::usages(&index, root, old, &layouts).into_iter().map(|(path, line, col, text)| Occurrence { path, line, col, text, code: true, other: None }).collect();
        (fields.0, fields.1, occurrences)
    }

    pub fn rename_target(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Result<RenameTarget, String>> {
        const NOT_A_NAME: &str = "Cannot perform refactoring.\nCaret should be positioned at the name of element to be refactored.";
        // A class's name in XML renames the class.
        if let Some((path, text, offset)) = self.xml_class(&path, &text, offset) {
            return self.rename_target(path, text, offset, cx);
        }
        if ProjectIndex::is_external(&path) {
            return Task::ready(Err("Cannot perform refactoring.\nThe file is read-only.".into()));
        }
        // An Android resource: its declarations and references together;
        // `binding.titleText` is the view's id.
        if let (Some(root), Some(r)) = (self.root.clone(), self.view_at(&path, &text, offset).or_else(|| resource_at(&path, &text, offset).map(|(r, _)| r))) {
            let declarations = self.resources.read().unwrap().declarations(&r).to_vec();
            if !declarations.is_empty() {
                return cx.background_spawn(async move { super::resource_rename::target(&root, &r, &declarations) });
            }
        }
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(Err(NOT_A_NAME.into())) };
        let Some((word, _)) = nav::name_at(lang, &text, offset) else { return Task::ready(Err(NOT_A_NAME.into())) };
        // A named argument: its parameter, as Go to Declaration finds it.
        if let Some(special @ super::special::Special::NamedArg { .. }) = super::special::classify(lang, &text, offset) {
            let index = self.index.clone();
            return cx.background_spawn(async move {
                let index = index.read().unwrap();
                let targets = super::special::targets(&index, &root, &path, lang, &text, offset, special);
                let not_found = || format!("Cannot perform refactoring.\nCannot find declaration of '{word}'.");
                let t = targets.iter().find(|t| t.label.starts_with("parameter")).ok_or_else(not_found)?;
                if ProjectIndex::is_external(&t.path) {
                    return Err(format!("Cannot perform refactoring.\n'{word}' is declared in a library."));
                }
                let source = if t.path == path { text.clone() } else { std::fs::read_to_string(root.join(&t.path)).map_err(|_| not_found())? };
                let decl = super::special::byte_offset(&source, t.line, t.col).ok_or_else(not_found)?;
                let target_lang = index.file(&t.path).map_or(lang, |e| e.lang);
                let uses = super::locals::resolve(target_lang, &source, decl).map(|l| l.uses_and_docs(target_lang, &source)).unwrap_or_default();
                let mut occurrences = local_occurrences(&t.path, &source, decl, &uses);
                occurrences.extend(named_argument_occurrences(&index, &root, &t.path, &source, decl, target_lang));
                Ok(RenameTarget { name: word, kind: "parameter".into(), declaration: t.path.clone(), occurrences })
            });
        }
        if let Some(local) = super::locals::resolve(lang, &text, offset).filter(|l| !l.member) {
            let occurrences = local_occurrences(&path, &text, local.decl, &local.uses_and_docs(lang, &text));
            if local.type_parameter {
                return Task::ready(Ok(RenameTarget { name: word, kind: "type parameter".into(), declaration: path, occurrences }));
            }
            // A parameter: the calls naming it (`f(key = …)`) too, as IntelliJ renames them.
            if super::special::function_of_parameter(&text, local.decl).is_none() {
                return Task::ready(Ok(RenameTarget { name: word, kind: "variable".into(), declaration: path, occurrences }));
            }
            let index = self.index.clone();
            return cx.background_spawn(async move {
                let index = index.read().unwrap();
                let mut occurrences = occurrences;
                occurrences.extend(named_argument_occurrences(&index, &root, &path, &text, local.decl, lang));
                Ok(RenameTarget { name: word, kind: "parameter".into(), declaration: path, occurrences })
            });
        }
        let go_to = self.go_to(path.clone(), text.clone(), offset, cx);
        let index = self.index.clone();
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            // A language server's references are the symbol's, exactly.
            let server_hits = server_references(&lsp, &root, lang, &path, &text, offset);
            let (declaration, line) = match go_to.await {
                Nav::Declaration => (path.clone(), nav::position(&text, offset).0),
                Nav::Targets(targets) => {
                    let Some(target) = targets.first() else { return Err(format!("Cannot perform refactoring.\nCannot find declaration of '{word}'.")) };
                    if ProjectIndex::is_external(&target.path) {
                        return Err(format!("Cannot perform refactoring.\n'{word}' is declared in a library."));
                    }
                    (target.path.clone(), target.line)
                }
            };
            let index = index.read().unwrap();
            // A Kotlin property a Java getter and setter make: both renamed.
            let property = nav::name_at(lang, &text, offset).filter(|_| lang == Lang::Kotlin && declaration.ends_with(".java"));
            if let Some(occurrences) = property.and_then(|(_, range)| super::java_properties::property_occurrences(&index, &root, &declaration, line, &word, &text, range.end)) {
                return Ok(RenameTarget { name: word, kind: "property".into(), declaration, occurrences });
            }
            let kind = index
                .file(&declaration)
                .and_then(|e| e.symbols.iter().find(|s| s.name == word && s.line == line))
                .map_or("symbol", |s| s.kind.label())
                .to_owned();
            let mut occurrences = nav::rename_hits(&index, &root, &word);
            // A private declaration: renamed in its own class or file only.
            if let Some((from, to)) = private_scope(&index, &root, &declaration, line, &word, (&path, &text)) {
                occurrences.retain(|o| o.path == declaration && (from..=to).contains(&o.line));
            } else if let Some(module) = internal_module(&index, &root, &declaration, line, &word, (&path, &text)) {
                // An `internal` declaration: renamed in its Gradle module only.
                let mut cache = std::collections::HashMap::new();
                occurrences.retain(|o| nav::gradle_module(&root, &o.path, &mut cache) == module);
            }
            if let Some(hits) = server_hits.filter(|h| !h.is_empty()) {
                // The server's for code; the index's in comments and strings.
                occurrences.retain(|o| !o.code);
                nav::mark_other_symbols(&index, &root, &declaration, line, &word, &mut occurrences);
                occurrences.retain(|o| !hits.iter().any(|h| (&h.path, h.line, h.col) == (&o.path, o.line, o.col)));
                occurrences.extend(hits);
            } else {
                nav::mark_other_symbols(&index, &root, &declaration, line, &word, &mut occurrences);
            }
            // Kotlin naming a Java accessor's property.
            if declaration.ends_with(".java") && ["get", "set", "is"].iter().any(|p| word.starts_with(p)) {
                let uses = super::java_properties::renamed_usages(&index, &root, &declaration, line, &word, &Default::default());
                occurrences.extend(uses.into_iter().map(|u| crate::domain::rename::Occurrence { path: u.path, line: u.line, col: u.col, text: u.text, code: true, other: None }));
            }
            // Manifests, layouts and navigation graphs naming the class.
            let class = index.file(&declaration).and_then(|e| e.symbols.iter().find(|s| s.name == word && s.line == line));
            if class.is_some_and(|s| super::usage_types::Target::of(s.kind) == super::usage_types::Target::Class) {
                let written = super::xml_refs::usages(&index, &root, &declaration, line, &word, &Default::default());
                occurrences.extend(written.into_iter().map(|u| crate::domain::rename::Occurrence { path: u.path, line: u.line, col: u.col, text: u.text, code: true, other: None }));
            }
            // A `buildSrc` name's uses in Groovy build scripts (not indexed).
            let groovy = super::groovy_scripts::usages(&index, &root, &word, &[(declaration.clone(), line)]);
            occurrences.extend(groovy.into_iter().map(|u| crate::domain::rename::Occurrence { path: u.path, line: u.line, col: u.col, text: u.text, code: true, other: None }));
            occurrences.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
            if occurrences.is_empty() {
                return Err(NOT_A_NAME.into());
            }
            Ok(RenameTarget { name: word, kind, declaration, occurrences })
        })
    }

    /// Keeps a file's language server up to date for the editor's
    /// problems: sends `text` when given (the server starts on first use),
    /// then, when the server has published anything since revision
    /// `since`, reads what it last published for the file. `None` while no
    /// server runs for the file (the text wasn't sent); otherwise the
    /// server's revision and the file's diagnostics when they may have
    /// changed (`None`: unchanged, or nothing published for it yet).
    pub fn server_diagnostics(&self, path: String, text: Option<String>, since: u64, cx: &App) -> Task<Option<(u64, Option<Vec<super::lsp::ServerDiagnostic>>)>> {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, text.as_deref().unwrap_or(""))) else { return Task::ready(None) };
        if ProjectIndex::is_external(&path) {
            return Task::ready(None);
        }
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            let file = root.join(&path);
            let client = lsp.client(lang, &file)?;
            if let Some(text) = &text {
                client.sync(&file, lang, text).ok()?;
            }
            let revision = client.diagnostics_revision();
            Some((revision, (revision != since).then(|| client.published_diagnostics(&file)).flatten()))
        })
    }

    /// A language server's completions at `offset`; `None` without a
    /// running server for the file or when it doesn't answer in time, so
    /// the caller completes from the index instead.
    pub fn server_completions(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Option<Vec<lsp_types::CompletionItem>>> {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(None) };
        if ProjectIndex::is_external(&path) || super::lsp::command_for(lang).is_none() {
            return Task::ready(None);
        }
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            let file = root.join(&path);
            let client = lsp.client(lang, &file)?;
            let (line, col) = nav::position(&text, offset);
            let word = text[..offset].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '$');
            client.completion(&file, lang, &text, line, col, word.ends_with('.'), Duration::from_millis(1500)).ok()
        })
    }

    /// The edits a picked server completion brings once resolved.
    pub fn resolve_completion(&self, path: String, text: &str, item: lsp_types::CompletionItem, cx: &App) -> Task<Vec<super::lsp::TextEdit>> {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, text)) else { return Task::ready(Vec::new()) };
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            let Some(client) = lsp.client(lang, &root.join(&path)) else { return Vec::new() };
            client.resolve_completion(&item, Duration::from_secs(3)).unwrap_or_default()
        })
    }

    /// A language server's code actions (quick fixes, refactorings) for a
    /// range of the file; none without a running server.
    pub fn code_actions(&self, path: String, text: String, range: std::ops::Range<usize>, cx: &App) -> Task<Vec<super::lsp::CodeAction>> {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(Vec::new()) };
        if ProjectIndex::is_external(&path) {
            return Task::ready(Vec::new());
        }
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            let file = root.join(&path);
            let Some(client) = lsp.client_within(lang, &file, Duration::from_secs(2)) else { return Vec::new() };
            let start = nav::position(&text, range.start);
            let end = nav::position(&text, range.end);
            client.code_actions(&file, lang, &text, start, end, Duration::from_secs(3)).unwrap_or_default()
        })
    }

    /// The language server's Organize Imports for the file: its edits to
    /// the file, or why there are none.
    pub fn organize_imports(&self, path: String, text: String, cx: &App) -> Task<Result<Vec<super::lsp::TextEdit>, String>> {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(Err("No language server for this file".into())) };
        if ProjectIndex::is_external(&path) || super::lsp::command_for(lang).is_none() {
            return Task::ready(Err("No language server for this file".into()));
        }
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            let file = root.join(&path);
            let client = lsp.client_within(lang, &file, Duration::from_secs(10)).ok_or("The language server isn't running")?;
            if client.offers(super::lsp::ORGANIZE_IMPORTS) == Some(false) {
                return Err("The language server can't optimize imports".into());
            }
            // A server that can offers nothing when the imports are in order.
            let Some(action) = client.organize_imports(&file, lang, &text, Duration::from_secs(5)).map_err(|e| e.to_string())? else { return Ok(Vec::new()) };
            let edits = client.code_action_edits(&action).map_err(|e| e.to_string())?;
            Ok(edits.into_iter().filter(|f| f.path == file).flat_map(|f| f.edits).collect())
        })
    }

    /// A code action's edits: its own, resolved, or its command's.
    pub fn code_action_edits(&self, path: String, text: String, action: super::lsp::CodeAction, cx: &App) -> Task<Result<Vec<super::lsp::FileEdit>, String>> {
        let (Some(root), Some(lang)) = (self.root.clone(), Self::lang_of(&path, &text)) else { return Task::ready(Err("No language server".into())) };
        let lsp = self.lsp.clone();
        cx.background_spawn(async move {
            let file = root.join(&path);
            let client = lsp.client(lang, &file).ok_or("The language server has stopped")?;
            client.code_action_edits(&action).map_err(|e| e.to_string())
        })
    }

    /// The text of `path` (relative to the project): the editor's when it
    /// has unsaved changes, else the file's on disk.
    pub fn file_text(&self, path: &str) -> Option<String> {
        Self::read_file(self.root.as_deref(), &self.documents, path)
    }

    /// Reads files as [`Self::file_text`] does, off the main thread.
    pub fn reader(&self) -> FileReader {
        FileReader { root: self.root.clone(), documents: self.documents.clone() }
    }

    /// A file's text, its own path or one relative to the project; an open
    /// file's unsaved text first.
    fn read_file(root: Option<&Path>, documents: &RwLock<HashMap<String, String>>, path: &str) -> Option<String> {
        if let Some(text) = documents.read().ok().and_then(|d| d.get(path).cloned()) {
            return Some(text);
        }
        let file = Path::new(path);
        let file = if file.is_absolute() { file.to_path_buf() } else { root?.join(file) };
        std::fs::read_to_string(file).ok()
    }

    /// Call Hierarchy: the functions calling the one named at `offset` of
    /// `path`, by name. Off the main thread: it reads the files.
    pub fn callers_of(this: &Entity<Self>, path: String, offset: usize, ancestors: Vec<String>, cx: &mut App) -> Task<Vec<super::call_hierarchy::CallNode>> {
        let root = this.read(cx).root.clone();
        let documents = this.read(cx).documents.clone();
        let this = this.clone();
        cx.spawn(async move |cx| {
            let (read_root, read_documents) = (root.clone(), documents.clone());
            let file = path.clone();
            let Some(text) = cx.background_spawn(async move { Self::read_file(read_root.as_deref(), &read_documents, &file) }).await else { return Vec::new() };
            let usages = this.read_with(cx, |index, cx| index.usages(path, text, offset, cx));
            let (_, usages) = usages.await;
            cx.background_spawn(async move {
                let places = usages.into_iter().filter(|u| u.group != "Declarations").map(|u| (u.path, u.line, u.col, (u.line, u.col))).collect();
                let mut nodes = super::call_hierarchy::group_by_function(places, &ancestors, &|p| Self::read_file(root.as_deref(), &documents, p));
                nodes.sort_by(|a, b| a.name.cmp(&b.name));
                nodes
            })
            .await
        })
    }

    /// Callee Hierarchy: the functions the one named at `offset` of `path`
    /// calls, in order, each resolved to its declaration.
    pub fn callees_of(this: &Entity<Self>, path: String, offset: usize, ancestors: Vec<String>, cx: &mut App) -> Task<Vec<super::call_hierarchy::CallNode>> {
        let root = this.read(cx).root.clone();
        let documents = this.read(cx).documents.clone();
        let this = this.clone();
        cx.spawn(async move |cx| {
            let (read_root, read_documents, file) = (root.clone(), documents.clone(), path.clone());
            let Some(text) = cx.background_spawn(async move { Self::read_file(read_root.as_deref(), &read_documents, &file) }).await else { return Vec::new() };
            let lang = Lang::from_path(&path);
            let calls: Vec<usize> = lang.map(|lang| super::call_hierarchy::calls_in(lang, &text, offset)).unwrap_or_default();
            let tasks: Vec<_> = this.read_with(cx, |index, cx| calls.iter().map(|&o| index.definitions(path.clone(), text.clone(), o, cx)).collect());
            let (mut places, mut unresolved) = (Vec::new(), Vec::new());
            for (task, &call) in tasks.into_iter().zip(&calls) {
                match task.await.into_iter().next() {
                    Some(t) => places.push((t.path, t.line, t.col, super::call_hierarchy::position_of(&text, call))),
                    None => unresolved.push(call),
                }
            }
            cx.background_spawn(async move {
                let mut nodes = super::call_hierarchy::group_by_function(places, &ancestors, &|p| Self::read_file(root.as_deref(), &documents, p));
                nodes.extend(super::call_hierarchy::unresolved_callees(&path, &text, &unresolved));
                nodes
            })
            .await
        })
    }

    /// The type a Type Hierarchy (Ctrl+H) at `offset` is for.
    pub fn type_at(&self, path: &str, text: &str, offset: usize) -> Option<String> {
        let lang = Self::lang_of(path, text)?;
        let index = self.index.read().ok()?;
        super::call_hierarchy::type_at(lang, text, offset, |w| index.symbols_named(w).any(|(_, _, s)| s.kind.is_type()))
    }

    /// Which declaration of `name` a hierarchy at `offset` is for.
    pub fn declaration_at(&self, path: &str, text: &str, offset: usize, name: &str) -> Option<super::hierarchy::At> {
        let lang = Self::lang_of(path, text)?;
        sync_editor_text(&self.index, path, text);
        super::hierarchy::declaration_at(&*self.index.read().ok()?, path, lang, text, offset, name)
    }

    pub fn type_hierarchy(&self, name: String, at: Option<super::hierarchy::At>, view: super::hierarchy::TypeView, cx: &App) -> Task<super::hierarchy::TypeNode> {
        let index = self.index.clone();
        cx.background_spawn(async move { super::hierarchy::type_hierarchy(&index.read().unwrap(), &name, at, view) })
    }

    /// Analyze Dependencies… of project files (project-relative).
    pub fn dependencies(&self, files: Vec<String>, cx: &App) -> Task<Vec<super::dependencies::FileDeps>> {
        let (index, root) = (self.index.clone(), self.root.clone().unwrap_or_default());
        cx.background_spawn(async move {
            let read = |p: &str| std::fs::read_to_string(root.join(p)).ok();
            super::dependencies::dependencies(&index.read().unwrap(), &files, &read)
        })
    }

    pub fn method_hierarchy(&self, owner: String, at: Option<super::hierarchy::At>, method: String, cx: &App) -> Task<super::hierarchy::TypeNode> {
        let index = self.index.clone();
        cx.background_spawn(async move { super::hierarchy::method_hierarchy(&index.read().unwrap(), &owner, at, &method) })
    }

    /// Go to Implementation(s) (Ctrl+Alt+B) on the name at `offset`, a
    /// declaration or a use of one: the popup title and the declaration's
    /// implementations (subclasses, overrides), as its gutter marker lists
    /// them. A class or method that is itself concrete comes first, as in
    /// IntelliJ. None when nothing is declared there.
    pub fn implementations(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Option<(String, Vec<Target>)>> {
        let Some(lang) = Self::lang_of(&path, &text) else { return Task::ready(None) };
        let (index, root) = (self.index.clone(), self.root.clone());
        cx.background_spawn(async move {
            sync_editor_text(&index, &path, &text);
            let index = index.read().unwrap();
            let (word, range) = nav::name_at(lang, &text, offset)?;
            let (decl_path, line) = if symbol_declared_at(&index, &path, &text, offset, true) {
                (path.clone(), nav::position(&text, range.start).0)
            } else {
                match &nav::definitions(&index, &path, lang, &text, offset)[..] {
                    [only] => (only.path.clone(), only.line),
                    _ => return None,
                }
            };
            let decl_text = if decl_path == path {
                text.clone()
            } else if ProjectIndex::is_external(&decl_path) {
                std::fs::read_to_string(&decl_path).ok()?
            } else {
                std::fs::read_to_string(root.as_ref()?.join(&decl_path)).ok()?
            };
            let decl_lang = Self::lang_of(&decl_path, &decl_text)?;
            let declared = super::symbols::declared(decl_lang, &decl_text);
            let ours = declared.symbols.iter().find(|s| s.line == line && s.name == word)?;
            let marks = super::hierarchy::gutter_marks(&index, &decl_path, &decl_text, &declared);
            let kotlin = decl_path.ends_with(".kt");
            // Lambdas implement a functional interface too, asked for on
            // the interface or its method.
            let interface = match ours.kind {
                super::symbols::SymbolKind::Interface => Some(ours.name.as_str()),
                _ => ours.container.as_deref().filter(|_| ours.kind.is_callable()).and_then(|c| c.rsplit('.').next()),
            };
            let lambdas = interface.map_or_else(Vec::new, |name| {
                let read = |p: &str| {
                    if p == path {
                        Some(text.clone())
                    } else {
                        std::fs::read_to_string(root.as_ref()?.join(p)).ok()
                    }
                };
                super::sam::lambdas(&index, &decl_path, name, &read)
            });
            let found = marks.into_iter().find(|m| m.line == line && m.name == word && m.kind.goes_down());
            let mut mark = match found {
                Some(mark) => mark,
                None if lambdas.is_empty() => return Some((String::new(), Vec::new())),
                None => super::hierarchy::GutterMark { line, kind: super::hierarchy::MarkKind::Implemented, name: word.clone(), signature: String::new(), targets: Vec::new() },
            };
            mark.targets.extend(lambdas);
            if ours.kind.is_callable() {
                mark.signature = super::hierarchy::signature(&decl_text, line, &word);
            }
            if mark.kind == super::hierarchy::MarkKind::Overridden {
                let label = format!("{} · {}", ours.kind.label(), decl_lang.name());
                mark.targets.insert(0, Target { path: decl_path.clone(), line: ours.line, col: ours.col, name: ours.name.clone(), label, container: ours.container.clone() });
            }
            Some((mark.title(kotlin), mark.targets))
        })
    }

    /// Go to Type Declaration (Ctrl+Shift+B) at `offset`: the declaration
    /// there or the one it refers to, then the class its type names (a
    /// class itself; an enum constant's enum). Empty when none is written.
    pub fn type_declaration(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Vec<Target>> {
        let go = self.go_to(path.clone(), text.clone(), offset, cx);
        let (index, root) = (self.index.clone(), self.root.clone());
        let lang = Self::lang_of(&path, &text);
        cx.background_spawn(async move {
            let nav = go.await;
            let found = || -> Option<Vec<Target>> {
                let (_, range) = nav::name_at(lang, &text, offset)?;
                let (decl_path, decl_text, line, col) = match nav {
                    Nav::Declaration => {
                        let (line, col) = nav::position(&text, range.start);
                        (path.clone(), text.clone(), line, col)
                    }
                    Nav::Targets(targets) => {
                        let t = targets.into_iter().next()?;
                        let source = if t.path == path {
                            text.clone()
                        } else if ProjectIndex::is_external(&t.path) {
                            std::fs::read_to_string(&t.path).ok()?
                        } else {
                            std::fs::read_to_string(root.as_ref()?.join(&t.path)).ok()?
                        };
                        (t.path, source, t.line, t.col)
                    }
                };
                let index = index.read().ok()?;
                // A class is its own type; an enum constant's is its enum.
                let symbol = index.file(&decl_path).and_then(|e| e.symbols.iter().find(|s| s.line == line && s.col == col).cloned());
                let lang = Self::lang_of(&decl_path, &decl_text)?;
                if let Some(s) = &symbol {
                    let label = |s: &super::symbols::Symbol| format!("{} · {}", s.kind.label(), lang.name());
                    if s.kind.is_type() {
                        return Some(vec![Target { path: decl_path, line, col, name: s.name.clone(), label: label(s), container: s.container.clone() }]);
                    }
                    if s.kind == super::symbols::SymbolKind::EnumMember {
                        let owner = s.container.as_deref()?.rsplit('.').next()?;
                        let e = index.file(&decl_path)?.symbols.iter().find(|e| e.kind.is_type() && e.name == owner && e.line <= line && line <= e.end_line)?;
                        return Some(vec![Target { path: decl_path, line: e.line, col: e.col, name: e.name.clone(), label: label(e), container: e.container.clone() }]);
                    }
                }
                let at = super::special::byte_offset(&decl_text, line, col)?;
                let (_, name) = nav::name_at(lang, &decl_text, at)?;
                let ty = super::type_declaration::declared_type_at(lang, &decl_text, name)?;
                Some(nav::definitions(&index, &decl_path, lang, &decl_text, ty))
            };
            found().unwrap_or_default()
        })
    }

    /// Go to Test (Ctrl+Shift+T) from the class around `offset`: its tests,
    /// or a test's subjects.
    pub fn tests_for(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Option<super::goto_test::Found>> {
        let Some(lang) = Self::lang_of(&path, &text) else { return Task::ready(None) };
        let index = self.index.clone();
        cx.background_spawn(async move {
            let line = nav::position(&text, offset.min(text.len())).0;
            let name = super::goto_test::source_class(&path, &super::symbols::extract(lang, &text), line);
            let index = index.read().ok()?;
            Some(super::goto_test::find(&index, &path, &name))
        })
    }

    /// The project's classes inheriting from the class `name`, directly or
    /// not (`ClassInheritorsSearch`, deep): what Rename inheritors offers.
    pub fn inheritors_of(&self, name: String, path: String, cx: &App) -> Task<Vec<Target>> {
        let index = self.index.clone();
        cx.background_spawn(async move {
            let Ok(index) = index.read() else { return Vec::new() };
            super::hierarchy::inheritors(&index, &name, &path)
        })
    }

    /// The tests a rename of the class `name` declared at `path` offers to
    /// rename along (Rename tests).
    pub fn tests_named_after(&self, path: String, name: String, cx: &App) -> Task<Vec<Target>> {
        let index = self.index.clone();
        cx.background_spawn(async move { index.read().map(|index| super::goto_test::tests_named_after(&index, &path, &name)).unwrap_or_default() })
    }

    /// Go to Super Method (Ctrl+U) at `offset`: what the declaration around
    /// it overrides or implements, or a type's supertypes.
    pub fn super_targets(&self, path: String, text: String, offset: usize, cx: &App) -> Task<Option<(super::hierarchy::SuperOf, Vec<Target>)>> {
        let Some(lang) = Self::lang_of(&path, &text) else { return Task::ready(None) };
        let index = self.index.clone();
        cx.background_spawn(async move {
            let line = nav::position(&text, offset.min(text.len())).0;
            super::hierarchy::super_targets(&index.read().unwrap(), &path, &text, &super::symbols::declared(lang, &text), line)
        })
    }

    /// What Go to Super Method starts from on a line, by the file's indexed
    /// symbols, for the editor menu's wording.
    pub fn super_of(&self, path: &str, line: u32) -> Option<super::hierarchy::SuperOf> {
        let index = self.index.read().ok()?;
        super::hierarchy::enclosing(&index.file(path)?.symbols, line).map(|(_, of)| of)
    }

    /// The colors of the names in a Kotlin or Java file that take knowing what they
    /// refer to; None when `wanted` is dropped before they are found.
    pub fn reference_colors(&self, path: String, text: impl FnOnce() -> String + Send + 'static, wanted: std::sync::Weak<()>, cx: &App) -> Task<Option<Vec<super::kotlin_reference_colors::Colored>>> {
        let index = self.index.clone();
        cx.background_spawn(async move {
            // One lock for each name: the index can change in between.
            let index = || (wanted.strong_count() > 0).then(|| index.read().ok())?;
            let text = text();
            if path.ends_with(".java") {
                return super::java_reference_colors::colors(index, &path, &text);
            }
            super::kotlin_reference_colors::colors(index, &path, &text, path.ends_with(".kts"), &mut Default::default())
        })
    }

    /// Where a Kotlin or Java file uses what is deprecated; None when
    /// `wanted` is dropped before that is found.
    pub fn deprecated_uses(&self, path: String, text: impl FnOnce() -> String + Send + 'static, wanted: std::sync::Weak<()>, cx: &App) -> Task<Option<Vec<super::deprecated_uses::DeprecatedUse>>> {
        let index = self.index.clone();
        cx.background_spawn(async move { super::deprecated_uses::uses(|| (wanted.strong_count() > 0).then(|| index.read().ok())?, &path, &text()) })
    }

    /// The editor gutter's implementation markers for a file's current text.
    pub fn gutter_marks(&self, path: String, text: String, cx: &App) -> Task<Vec<super::hierarchy::GutterMark>> {
        let (index, root) = (self.index.clone(), self.root.clone());
        let related = |line, name, targets| super::hierarchy::GutterMark { line, kind: super::hierarchy::MarkKind::Related, name, signature: String::new(), targets };
        // A layout or menu: its classes, on the root tag's line.
        if super::related::resource_file(&path).is_some() {
            return cx.background_spawn(async move {
                let Some(root) = root else { return Vec::new() };
                let targets = super::related::of_resource(&index.read().unwrap(), &root, &path, &text);
                let line = text.lines().position(|l| l.trim_start().strip_prefix('<').is_some_and(|rest| !rest.starts_with(['?', '!'])));
                line.filter(|_| !targets.is_empty()).map(|line| related(line as u32, String::new(), targets)).into_iter().collect()
            });
        }
        let Some(lang) = Self::lang_of(&path, &text) else { return Task::ready(Vec::new()) };
        cx.background_spawn(async move {
            let declared = super::symbols::declared_shared(lang, &text);
            let mut marks = super::hierarchy::gutter_marks(&index.read().unwrap(), &path, &text, &declared);
            if let Some(root) = root.filter(|_| matches!(lang, super::lang::Lang::Kotlin | super::lang::Lang::Java)) {
                let found = super::related::marks(&index.read().unwrap(), &root, &path, &text, &declared.symbols);
                marks.extend(found.into_iter().map(|(line, name, targets)| related(line, name, targets)));
            }
            for mark in &mut marks {
                if declared.symbols.iter().any(|s| s.line == mark.line && s.name == mark.name && s.kind.is_callable()) {
                    mark.signature = super::hierarchy::signature(&text, mark.line, &mark.name);
                }
            }
            marks
        })
    }

    /// Related Symbol (Ctrl+Alt+Home) with the caret on `line`: an Android
    /// class's layouts, menus and manifest entry, or a layout's classes.
    pub fn related(&self, path: String, text: String, line: u32, cx: &App) -> Task<Vec<Target>> {
        let (index, Some(root)) = (self.index.clone(), self.root.clone()) else { return Task::ready(Vec::new()) };
        cx.background_spawn(async move {
            sync_editor_text(&index, &path, &text);
            let index = index.read().unwrap();
            if super::related::resource_file(&path).is_some() {
                return super::related::of_resource(&index, &root, &path, &text);
            }
            let Some(lang @ (super::lang::Lang::Kotlin | super::lang::Lang::Java)) = Self::lang_of(&path, &text) else { return Vec::new() };
            super::related::of_source(&index, &root, &path, &text, &super::symbols::extract_shared(lang, &text), line)
        })
    }

    pub fn search_symbols(&self, query: String, types_only: bool, libraries: bool, cx: &App) -> Task<Vec<nav::SymbolMatch>> {
        let index = self.index.clone();
        cx.background_spawn(async move { nav::search_symbols(&index.read().unwrap(), &query, types_only, libraries, 200) })
    }

    /// A file's declarations nested as the Structure view shows them (see
    /// [`super::structure_members`]).
    pub fn structure_members(&self, path: &str) -> Vec<super::structure_members::Member> {
        let text = self.file_text(path).unwrap_or_default();
        let Ok(index) = self.index.read() else { return Vec::new() };
        index.file(path).map(|entry| super::structure_members::members(path, entry.lang, &entry.symbols, &entry.anonymous, &text)).unwrap_or_default()
    }

    /// A file's members as the Structure view writes them, with their types
    /// (see [`super::presentation`]), by name line and name.
    pub fn member_texts(&self, path: &str) -> std::collections::HashMap<(u32, String), String> {
        let Some(lang) = self.index.read().ok().and_then(|index| index.file(path).map(|entry| entry.lang)) else { return Default::default() };
        let full = match &self.root {
            Some(root) => root.join(path),
            None => PathBuf::from(path),
        };
        let open = self.documents.read().ok().and_then(|d| d.get(path).cloned());
        open.or_else(|| std::fs::read_to_string(full).ok()).map(|text| super::presentation::member_texts(lang, &text)).unwrap_or_default()
    }

    /// File Structure's Inherited members of `path`'s types (see
    /// [`nav::inherited_members`]), as the Structure view writes them, with
    /// their visibility; private ones aren't inherited and are left out.
    pub fn inherited_members(&self, path: &str) -> Vec<InheritedMember> {
        let (found, interfaces) = self
            .index
            .read()
            .map(|index| {
                let found = nav::inherited_members(&index, path);
                // The supertypes that are interfaces, whose members are public.
                let interfaces: std::collections::HashSet<(String, String)> = found
                    .iter()
                    .filter_map(|(_, m, from)| {
                        let entry = index.file(&m.target.path)?;
                        entry.symbols.iter().any(|s| s.kind == super::symbols::SymbolKind::Interface && &s.name == from).then(|| (m.target.path.clone(), from.clone()))
                    })
                    .collect();
                (found, interfaces)
            })
            .unwrap_or_default();
        let mut files: std::collections::HashMap<String, Option<(String, std::collections::HashMap<(u32, String), String>)>> = Default::default();
        let mut out = Vec::new();
        for (class_line, m, from) in found {
            let file = files.entry(m.target.path.clone()).or_insert_with(|| {
                let full = match &self.root {
                    Some(root) => root.join(&m.target.path),
                    None => PathBuf::from(&m.target.path),
                };
                let lang = super::lang::Lang::from_path(&m.target.path)?;
                let text = std::fs::read_to_string(full).ok()?;
                let texts = super::presentation::member_texts(lang, &text);
                Some((text, texts))
            });
            let (line, text) = match file {
                Some((source, texts)) => (source.lines().nth(m.target.line as usize).unwrap_or_default(), texts.get(&(m.target.line, m.target.name.clone())).cloned()),
                None => ("", None),
            };
            let kotlin = m.target.path.ends_with(".kt");
            let implicit = m.kind == super::symbols::SymbolKind::EnumMember || interfaces.contains(&(m.target.path.clone(), from.clone()));
            let access = crate::domain::structure_order::member_access(kotlin, line, &m.target.name, implicit);
            if access == 4 {
                continue;
            }
            out.push(InheritedMember { class_line, text: text.unwrap_or_else(|| m.target.name.clone()), m, from, access });
        }
        out
    }

    pub fn search_files(&self, query: String, libraries: bool, cx: &App) -> Task<Vec<(String, i32)>> {
        let index = self.index.clone();
        cx.background_spawn(async move { nav::search_files(&index.read().unwrap(), &query, libraries, 200) })
    }

    /// Find in Files over `files` (all project files when `None`), in file order.
    pub fn find_text(
        &self,
        query: super::text_search::TextQuery,
        scope: super::text_search::FileScope,
        limit: usize,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        cx: &App,
    ) -> Task<Result<super::text_search::SearchResult, String>> {
        let root = self.root.clone();
        cx.background_spawn(async move {
            let root = root.ok_or_else(String::new)?;
            let re = super::text_search::compile(&query)?;
            let files = scope.select(|| super::store::list_files(&root));
            Ok(super::text_search::search(&root, &files, &query, &re, limit, &cancel))
        })
    }

    /// Files git ignores, for "Include non-project items".
    pub fn ignored_files(&self, cx: &App) -> Task<Vec<String>> {
        let root = self.root.clone();
        cx.background_spawn(async move {
            let Some(root) = root else { return Vec::new() };
            let Ok(output) = crate::git::git_process()
                .args(["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory", "--no-empty-directory"])
                .current_dir(&root)
                .output()
            else {
                return Vec::new();
            };
            let mut out = Vec::new();
            for p in output.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()) {
                let p = String::from_utf8_lossy(p).into_owned();
                if let Some(dir) = p.strip_suffix('/') {
                    // Expand ignored folders, but not huge build trees past a cap.
                    for entry in walk(&root.join(dir), 20_000) {
                        if let Ok(rel) = entry.strip_prefix(&root) {
                            out.push(rel.to_string_lossy().replace('\\', "/"));
                        }
                    }
                } else {
                    out.push(p);
                }
                if out.len() > 50_000 {
                    break;
                }
            }
            out
        })
    }

    /// For the status bar.
    pub fn summary(&self) -> String {
        let libraries = self.library_phase.load(std::sync::atomic::Ordering::Relaxed);
        match self.progress {
            Some((_, 0)) if libraries => return "Scanning external libraries…".into(),
            Some((done, total)) if libraries => return format!("Indexing external libraries… {done}/{total}"),
            Some((done, total)) => return format!("Indexing… {done}/{total}"),
            None => {}
        }
        if self.updating {
            return "Indexing…".into();
        }
        let mut out = self
            .counts
            .borrow_mut()
            .get_or_insert_with(|| {
                let Ok(index) = self.index.read() else { return String::new() };
                if index.files.is_empty() {
                    return String::new();
                }
                let mut out = format!("{} files, {} symbols indexed", index.files.len(), index.symbol_count());
                if !index.external.is_empty() {
                    out.push_str(&format!(" · {} libraries", index.external.listed().count()));
                }
                out
            })
            .clone();
        if out.is_empty() {
            return out;
        }
        let servers = self.lsp.status();
        if !servers.is_empty() {
            let list: Vec<String> = servers.iter().map(|(name, state)| format!("{name}: {state}")).collect();
            out.push_str(&format!(" · {}", list.join(", ")));
        }
        out
    }
}

/// Where Go to Declaration leads.
/// What a Rename renames.
#[derive(Clone, Debug)]
pub struct RenameTarget {
    pub name: String,
    /// "class", "method", "variable"…
    pub kind: String,
    /// The declaring file.
    pub declaration: String,
    pub occurrences: Vec<Occurrence>,
}

pub enum Nav {
    Targets(Vec<Target>),
    /// On a declaration: IntelliJ shows its usages.
    Declaration,
}

/// The references a language server knows for the symbol at `offset`,
/// as Rename's occurrences (project files only); none without a server.
fn server_references(lsp: &LspManager, root: &Path, lang: Lang, path: &str, text: &str, offset: usize) -> Option<Vec<Occurrence>> {
    let file = root.join(path);
    let client = lsp.client_within(lang, &file, Duration::from_secs(10))?;
    // A server still indexing answers with what it has so far.
    let waited = std::time::Instant::now();
    while client.progress.lock().is_ok_and(|p| p.is_some()) && waited.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(200));
    }
    let (line, col) = nav::position(text, offset);
    let locations = client.references(&file, lang, text, line, col).ok()?;
    let mut sources: HashMap<PathBuf, String> = HashMap::new();
    let out = locations
        .into_iter()
        .filter_map(|l| {
            let rel = l.path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            let source = if rel == path { text.to_owned() } else { sources.entry(l.path.clone()).or_insert_with(|| std::fs::read_to_string(&l.path).unwrap_or_default()).clone() };
            let line_text = source.split('\n').nth(l.line as usize)?.trim().to_owned();
            Some(Occurrence { path: rel, line: l.line, col: l.col, text: line_text, code: true, other: None })
        })
        .collect();
    Some(out)
}

/// The identifier at `offset` is the name of a symbol the index has for
/// this file. A C / C++ / Objective-C prototype counts only when
/// `prototypes` (otherwise it goes on to its definition).
/// Rename's occurrences of a parameter or local declared at byte `decl` of
/// `source` (the file `path`), used at the byte offsets `uses`.
fn local_occurrences(path: &str, source: &str, decl: usize, uses: &[usize]) -> Vec<Occurrence> {
    std::iter::once(decl)
        .chain(uses.iter().copied())
        .map(|at| {
            let (line, col) = nav::position(source, at);
            let text = source.split('\n').nth(line as usize).unwrap_or_default().trim().to_owned();
            Occurrence { path: path.to_owned(), line, col, text, code: true, other: None }
        })
        .collect()
}

/// Rename's occurrences in the calls naming the parameter declared at byte
/// `decl` of `source`: `f(key = …)` across the project.
fn named_argument_occurrences(index: &ProjectIndex, root: &Path, path: &str, source: &str, decl: usize, lang: Lang) -> Vec<Occurrence> {
    super::special::named_argument_uses(index, root, path, source, decl, lang)
        .into_iter()
        .map(|u| Occurrence { path: u.path, line: u.line, col: u.col, text: u.text, code: true, other: None })
        .collect()
}

/// Find Usages of the parameter or local variable declared at byte `decl`
/// of `source` (the file `path`): the declaration, its uses in its scope,
/// and a parameter's named arguments in calls across the project.
fn parameter_usages(index: &ProjectIndex, root: &Path, path: &str, source: &str, decl: usize, lang: Lang) -> Vec<Usage> {
    let line_text = |at: usize| {
        let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = source[at..].find('\n').map_or(source.len(), |i| at + i);
        source[start..end].trim().to_owned()
    };
    let uses = super::locals::resolve(lang, source, decl).map(|l| l.uses_and_docs(lang, source)).unwrap_or_default();
    let mut found = Vec::new();
    for (at, group) in std::iter::once((decl, "Declarations")).chain(uses.iter().map(|u| (*u, lang.name()))) {
        let (line, col) = nav::position(source, at);
        found.push(Usage { path: path.to_owned(), line, col, text: line_text(at), group: group.to_owned() });
    }
    found.extend(super::special::named_argument_uses(index, root, path, source, decl, lang));
    found
}

/// Where Quick Documentation says a symbol is: a library's file by the
/// library's name, as External Libraries lists it, the project's by its path.
fn place(index: &ProjectIndex, path: &str) -> String {
    match index.external.library_of(path).filter(|l| l.group != super::generated_sources::GROUP) {
        Some(library) => library.name.clone(),
        None => path.to_owned(),
    }
}

/// Quick Documentation for a parameter or local variable named at byte `at`
/// of `source`: its declaration, and a parameter's `@param` text.
fn binding_doc(index: &RwLock<ProjectIndex>, root: &Path, lang: Lang, source: &str, at: usize, path: &str) -> Option<String> {
    if let Some((shown, line)) = super::type_parameters::shown(lang, source, at) {
        let name = nav::name_at(lang, source, at)?.0;
        let doc = super::quick_doc::parameter_doc(source, line, &if lang == Lang::Java { format!("<{name}>") } else { name });
        let doc = doc.map(|d| d + "\n\n").unwrap_or_default();
        let place = place(&index.read().unwrap(), path);
        return Some(format!("```{}\n{shown}\n```\n{doc}type parameter · {} · {place}", lang.language_id(), lang.name()));
    }
    let pattern = (lang == Lang::Java).then(|| super::pattern_variables::shown(source, at)).flatten().map(|shown| (shown, None));
    let (mut shown, list) = pattern.or_else(|| super::quick_doc::binding(source, at))?;
    // Kotlin's (K2's) rendering: `local val name: Type`, `name: Type`,
    // with the type inferred when not written.
    if lang == Lang::Kotlin {
        let index = index.read().unwrap();
        let jvm = |p: &str| p.ends_with(".java") || p.ends_with(".kt");
        let classes = |name: &str| -> Vec<String> {
            let mut paths: Vec<&str> = index.symbols_named(name).filter(|(p, _, s)| s.kind.is_type() && jvm(p)).map(|(p, _, _)| p).collect();
            paths.dedup();
            paths.into_iter().filter_map(|p| std::fs::read_to_string(if ProjectIndex::is_external(p) { PathBuf::from(p) } else { root.join(p) }).ok()).collect()
        };
        let receiver = |at: usize, name: &str| super::type_info::receiver_type(&index, lang, source, at, name);
        let function = |name: &str| super::type_info::function(&index, name);
        if let Some(definition) = super::type_info::kotlin_local_definition(source, at, &classes, &receiver, &function) {
            shown = definition;
        }
    }
    let mut out = format!("```{}\n{shown}\n```\n", lang.language_id());
    let name = nav::name_at(lang, source, at).map(|(w, _)| w).unwrap_or_default();
    if let Some(doc) = list.and_then(|line| super::quick_doc::parameter_doc(source, line, &name)) {
        out.push_str(&doc);
        out.push_str("\n\n");
    }
    // A destructuring's names are listed in parentheses too.
    let kind = if list.is_some() && !shown.starts_with("local ") { "parameter" } else { "local variable" };
    let place = place(&index.read().unwrap(), path);
    out.push_str(&format!("{kind} · {} · {place}", lang.name()));
    Some(out)
}

fn symbol_declared_at(index: &ProjectIndex, path: &str, text: &str, offset: usize, prototypes: bool) -> bool {
    let Some((word, range)) = nav::name_at(index.file(path).map(|e| e.lang), text, offset) else { return false };
    let (line, col) = nav::position(text, range.start);
    index.file(path).is_some_and(|e| {
        let c_like = matches!(e.lang, Lang::C | Lang::Cpp | Lang::ObjC);
        e.symbols.iter().any(|s| s.line == line && s.col == col && s.name == word && (prototypes || !(c_like && s.decl)))
    })
}

/// When the Kotlin / Java declaration of `word` on `line` of `decl_path`
/// is `private`, the lines of that file that can use it (IntelliJ's use
/// scope; see [`nav::private_lines`]). `open` is the editor's file and text.
fn private_scope(index: &ProjectIndex, root: &Path, decl_path: &str, line: u32, word: &str, open: (&str, &str)) -> Option<(u32, u32)> {
    let entry = index.file(decl_path).filter(|e| matches!(e.lang, Lang::Kotlin | Lang::Java))?;
    let source = if decl_path == open.0 { Some(open.1.to_owned()) } else { std::fs::read_to_string(root.join(decl_path)).ok() }?;
    let lines: Vec<&str> = source.lines().collect();
    if !lines.get(line as usize).is_some_and(|l| nav::declared_private(l, word)) {
        return None;
    }
    nav::private_lines(entry.lang, &entry.symbols, &lines, line, word)
}

/// A Kotlin declaration that is `internal` (written so, or in an internal
/// class or object): its Gradle module's folder, the only place it can be
/// used (IntelliJ's module use scope; the module's test sources too).
fn internal_module(index: &ProjectIndex, root: &Path, decl_path: &str, line: u32, word: &str, open: (&str, &str)) -> Option<String> {
    let entry = index.file(decl_path).filter(|e| e.lang == Lang::Kotlin)?;
    let source = if decl_path == open.0 { Some(open.1.to_owned()) } else { std::fs::read_to_string(root.join(decl_path)).ok() }?;
    let lines: Vec<&str> = source.lines().collect();
    nav::effectively_internal(&entry.symbols, &lines, line, word).then(|| nav::gradle_module(root, decl_path, &mut std::collections::HashMap::new()))
}

/// Brings the index up to an open file's unsaved text before a query
/// reads it (`ProjectIndex::sync_text`); the read lock covers the usual
/// case where it already is.
fn sync_editor_text(index: &RwLock<ProjectIndex>, path: &str, text: &str) -> bool {
    if ProjectIndex::is_external(path) || index.read().map_or(true, |i| i.indexes_text(path, text)) {
        return false;
    }
    match index.write() {
        Ok(mut index) => index.sync_text(path, text),
        Err(_) => false,
    }
}

fn server_target(root: &Path, l: super::lsp::Location, lang: Lang) -> Target {
    let path = l.path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| l.path.to_string_lossy().into_owned());
    Target { path, line: l.line, col: l.col, name: String::new(), label: format!("{} server", lang.name()), container: None }
}

/// Polls `work` until it finishes or `tick` fires; true when finished.
async fn futures_lite_poll<F: Future<Output = ()>>(work: &mut std::pin::Pin<&mut F>, tick: impl std::future::Future) -> bool {
    use std::task::Poll;
    let mut tick = std::pin::pin!(tick);
    std::future::poll_fn(|cx| {
        if work.as_mut().poll(cx).is_ready() {
            return Poll::Ready(true);
        }
        if tick.as_mut().poll(cx).is_ready() {
            return Poll::Ready(false);
        }
        Poll::Pending
    })
    .await
}

impl Drop for CodeIndex {
    fn drop(&mut self) {
        self.lsp.shutdown();
    }
}

fn walk(dir: &Path, cap: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_file() => out.push(path),
                _ => {}
            }
            if out.len() >= cap {
                return out;
            }
        }
    }
    out
}

/// The Android resource at `offset`: a reference in Kotlin / Java
/// (`R.string.x`) or XML (`@string/x`), or a declaration's name in a values
/// file. The bool tells a declaration (`<string name=…>`, `@+id/`).
fn resource_at(path: &str, text: &str, offset: usize) -> Option<(crate::domain::android_resources::ResourceRef, bool)> {
    use crate::domain::android_resources as res;
    if path.ends_with(".kt") || path.ends_with(".java") || path.ends_with(".kts") {
        return res::code_reference_at(text, offset).map(|r| (r, false));
    }
    if path.ends_with(".xml") {
        if let Some(r) = res::declaration_at(path, text, offset) {
            return Some((r, true));
        }
        return res::xml_reference_at(text, offset);
    }
    None
}

/// Go to Declaration on a resource: its declarations (a values entry, a
/// file per folder); on a declaration, its usages.
fn resource_nav(table: &crate::usecase::android_resources::ResourceTable, path: &str, text: &str, offset: usize) -> Option<Nav> {
    let (r, declaration) = resource_at(path, text, offset)?;
    let decls = table.declarations(&r);
    if decls.is_empty() {
        return None;
    }
    if declaration {
        return Some(Nav::Declaration);
    }
    Some(Nav::Targets(decls.iter().map(|d| Target { path: d.path.to_string(), line: d.line, col: d.col, name: r.name.to_string(), label: d.folder.to_string(), container: None }).collect()))
}

/// The `<attr>` named `local` in `table`'s attrs files where it is defined
/// (else wherever it is named), or the `<enum>` / `<flag>` `value` of it.
fn attr_targets(table: &crate::usecase::android_resources::ResourceTable, root: &Path, local: &str, value: Option<&str>) -> Vec<Target> {
    use crate::domain::android_resources::ResourceRef;
    use crate::domain::xml_value_completion as xv;
    let read = |p: &str| std::fs::read_to_string(if Path::new(p).is_absolute() { PathBuf::from(p) } else { root.join(p) }).ok();
    let decls = table.declarations(&ResourceRef::new("attr", local));
    let mut texts: HashMap<String, Option<String>> = HashMap::new();
    let mut defining = Vec::new();
    for d in decls {
        let source = texts.entry(d.path.to_string()).or_insert_with(|| read(&d.path));
        let Some(source) = source.as_deref() else { continue };
        if source.lines().nth(d.line as usize).is_some_and(xv::is_attr_definition) {
            defining.push((d, source.to_owned()));
        }
    }
    let target = |path: &str, line: u32, col: u32, name: &str, folder: &str| Target { path: path.to_owned(), line, col, name: name.to_owned(), label: folder.to_owned(), container: None };
    match value {
        Some(value) => defining.iter().filter_map(|(d, source)| xv::enum_value_position(source, d.line as usize, value).map(|(line, col)| target(&d.path, line, col, value, &d.folder))).collect(),
        None if defining.is_empty() => decls.iter().map(|d| target(&d.path, d.line, d.col, local, &d.folder)).collect(),
        None => defining.iter().map(|(d, _)| target(&d.path, d.line, d.col, local, &d.folder)).collect(),
    }
}

/// Go to Declaration on a framework resource: its declarations in the SDK.
fn framework_nav(table: &crate::usecase::android_resources::ResourceTable, path: &str, text: &str, offset: usize) -> Option<Nav> {
    let r = crate::domain::android_resources::framework_reference_at(path, text, offset)?;
    let decls = table.declarations(&r);
    (!decls.is_empty()).then(|| Nav::Targets(decls.iter().map(|d| Target { path: d.path.to_string(), line: d.line, col: d.col, name: r.name.to_string(), label: d.folder.to_string(), container: None }).collect()))
}

/// Reads the framework's resources when the project's platform changed
/// (a few thousand values and drawables; read once).
fn load_framework(root: &Path, files: &[String], framework: &RwLock<Option<(PathBuf, Arc<crate::usecase::android_resources::ResourceTable>)>>) {
    let dir = super::libraries::android_platform_res(root, files);
    let current = framework.read().unwrap().as_ref().map(|(d, _)| d.clone());
    if current == dir {
        return;
    }
    let table = dir.map(|res| {
        let table = crate::usecase::android_resources::ResourceTable::build(&crate::infra::resource_scanner::FrameworkRes { res: res.clone() });
        (res, Arc::new(table))
    });
    *framework.write().unwrap() = table;
}

/// Find Usages of a resource: `R.type.name` in code and `@type/name` in
/// XML across the project, after its declarations.
fn resource_usages(root: &Path, r: &crate::domain::android_resources::ResourceRef, declarations: Vec<crate::domain::android_resources::Declaration>, pattern: String) -> (String, Vec<Usage>) {
    use super::text_search::{SearchContext, TextQuery};
    let line_of = |path: &str, line: u32| std::fs::read_to_string(root.join(path)).ok().and_then(|t| t.lines().nth(line as usize).map(|l| l.trim().to_owned())).unwrap_or_default();
    let mut found: Vec<Usage> = declarations.iter().map(|d| Usage { path: d.path.to_string(), line: d.line, col: d.col, text: line_of(&d.path, d.line), group: "Declarations".into() }).collect();
    let query = TextQuery { text: pattern, case_sensitive: true, whole_words: false, regex: true, mask: None, context: SearchContext::Anywhere };
    if let Ok(re) = super::text_search::compile(&query) {
        let files = super::store::list_files(root);
        let result = super::text_search::search(root, &files, &query, &re, 5000, &std::sync::atomic::AtomicBool::new(false));
        for m in result.matches {
            if found.iter().any(|u| u.path == m.path && u.line == m.line) {
                continue;
            }
            let group = if m.path.ends_with(".xml") { "Resource references in XML" } else { "Resource references in code" };
            found.push(Usage { path: m.path, line: m.line, col: m.col, text: m.text, group: group.into() });
        }
    }
    (r.name.to_string(), found)
}

/// Safe Delete of string resources (the Translations Editor's Remove
/// Keys): each use of the keys, `R.string.x` in code or `@string/x` in XML,
/// across the project as "path:line".
pub fn string_uses(root: &Path, keys: &[String]) -> Vec<String> {
    use super::text_search::{SearchContext, TextQuery};
    use crate::domain::android_resources::{ResourceRef, usage_pattern};
    if keys.is_empty() {
        return Vec::new();
    }
    let pattern = keys.iter().map(|k| usage_pattern(&ResourceRef { kind: "string".into(), name: k.as_str().into() })).collect::<Vec<_>>().join("|");
    let query = TextQuery { text: pattern, case_sensitive: true, whole_words: false, regex: true, mask: None, context: SearchContext::Anywhere };
    let Ok(re) = super::text_search::compile(&query) else { return Vec::new() };
    let files = super::store::list_files(root);
    let result = super::text_search::search(root, &files, &query, &re, 1000, &std::sync::atomic::AtomicBool::new(false));
    result.matches.into_iter().map(|m| format!("{}:{}", m.path, m.line + 1)).collect()
}

/// The version catalog entry at `offset`: an accessor in a build script
/// (`libs.androidx.core.ktx`), or in a catalog an entry's key (a
/// declaration, `true`) or a reference to one (`version.ref`, a bundle
/// member). A catalog being edited is read from its text.
fn catalog_entry_at(catalogs: &[Catalog], path: &str, text: &str, offset: usize) -> Option<(Catalog, Entry, bool)> {
    use crate::domain::version_catalog as vc;
    if vc::is_build_script(path) {
        let (name, accessor, _) = vc::accessor_at(text, offset, catalogs.iter().map(|c| c.name.as_str()))?;
        let catalog = catalogs.iter().find(|c| c.name == name)?;
        let entry = catalog.resolve(&accessor)?.clone();
        return Some((catalog.clone(), entry, false));
    }
    let name = vc::name_of(path.rsplit('/').next()?)?;
    let name = catalogs.iter().find(|c| c.path == path).map_or(name, |c| c.name.as_str());
    let catalog = Catalog::parse(name, path, text);
    let (entry, declaration) = catalog.reference_at(offset)?;
    let entry = entry.clone();
    Some((catalog, entry, declaration))
}

/// Go to Declaration on a catalog accessor or reference: the entry's key;
/// on the key itself, its usages.
fn catalog_nav(catalogs: &[Catalog], path: &str, text: &str, offset: usize) -> Option<Nav> {
    let (catalog, entry, declaration) = catalog_entry_at(catalogs, path, text, offset)?;
    if declaration {
        return Some(Nav::Declaration);
    }
    let label = catalog.path.rsplit('/').next().unwrap_or(&catalog.path).to_owned();
    Some(Nav::Targets(vec![Target { path: catalog.path.clone(), line: entry.line, col: entry.col, name: entry.key.clone(), label, container: None }]))
}

/// Find Usages of a catalog entry: its key, the references inside the
/// catalog, and the build scripts' accessors.
fn catalog_usages(root: &Path, catalogs: &[Catalog], catalog: &Catalog, entry: &Entry) -> (String, Vec<Usage>) {
    use super::text_search::{SearchContext, TextQuery};
    use crate::domain::version_catalog as vc;
    let catalog_text = std::fs::read_to_string(root.join(&catalog.path)).unwrap_or_default();
    let line_of = |text: &str, line: u32| text.lines().nth(line as usize).map(|l| l.trim().to_owned()).unwrap_or_default();
    let mut found = vec![Usage { path: catalog.path.clone(), line: entry.line, col: entry.col, text: line_of(&catalog_text, entry.line), group: "Declarations".into() }];
    // The saved catalog's references (the edited text may differ).
    let saved = Catalog::parse(&catalog.name, &catalog.path, &catalog_text);
    if let Some(target) = saved.by_key(entry.section, &entry.key) {
        for range in saved.references_to(target) {
            let p = crate::domain::diagnostics::Pos::of(&catalog_text, range.start);
            found.push(Usage { path: catalog.path.clone(), line: p.line, col: p.col, text: line_of(&catalog_text, p.line), group: "Version catalog references".into() });
        }
    }
    let accessor = catalog.accessor_of(entry);
    let query = TextQuery { text: format!(r"\b{}\b", regex::escape(&accessor)), case_sensitive: true, whole_words: false, regex: true, mask: None, context: SearchContext::Anywhere };
    if let Ok(re) = super::text_search::compile(&query) {
        let files: Vec<String> = super::store::list_files(root).into_iter().filter(|f| vc::is_build_script(f)).collect();
        let result = super::text_search::search(root, &files, &query, &re, 5000, &std::sync::atomic::AtomicBool::new(false));
        for m in result.matches {
            // `libs.androidx.core` also starts `libs.androidx.core.ktx`: keep the ones naming this entry.
            let names = vc::accessor_at(&m.text, m.text.find(&accessor).unwrap_or(0), catalogs.iter().map(|c| c.name.as_str()));
            let same = names.and_then(|(name, path, _)| catalogs.iter().find(|c| c.name == name)?.resolve(&path).map(|e| e.section == entry.section && e.key == entry.key));
            if same != Some(true) {
                continue;
            }
            found.push(Usage { path: m.path, line: m.line, col: m.col, text: m.text, group: "Build script references".into() });
        }
    }
    (entry.key.clone(), found)
}

/// Rebuilds the resource table when a res file changed since it was built
/// (checking costs a directory walk; a big app's build, half a second).
fn rebuild_resources(root: &Path, resources: &RwLock<crate::usecase::android_resources::ResourceTable>, built: &std::sync::atomic::AtomicU64) {
    let folders = crate::infra::resource_scanner::ResFolders { root: root.to_path_buf() };
    let stamp = folders.stamp();
    if built.swap(stamp, std::sync::atomic::Ordering::Relaxed) == stamp && stamp != 0 {
        return;
    }
    let table = crate::usecase::android_resources::ResourceTable::build(&folders);
    *resources.write().unwrap() = table;
}

/// Returns the heap's free pages to the system. glibc keeps what a big
/// job freed (parse trees, file texts) as part of the process: after the
/// first indexing of a large project that was a third of its memory.
fn release_freed_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: malloc_trim only releases free heap memory.
        unsafe { malloc_trim(0) };
    }
}

/// A member a type in File Structure's file inherits.
pub struct InheritedMember {
    /// The line of the inheriting type in the file.
    pub class_line: u32,
    pub m: nav::SymbolMatch,
    /// As the Structure view writes it: `onCleared(): Unit`.
    pub text: String,
    /// The supertype that declares it.
    pub from: String,
    /// Its visibility rank (see [`crate::domain::structure_order::access_level`]).
    pub access: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reader_prefers_an_open_files_unsaved_text() {
        let dir = std::env::temp_dir().join(format!("junction-file-reader-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("A.kt"), "saved").unwrap();
        std::fs::write(dir.join("B.kt"), "on disk").unwrap();
        let reader = FileReader { root: Some(dir.clone()), documents: Arc::default() };
        reader.documents.write().unwrap().insert("A.kt".into(), "edited".into());
        assert_eq!(reader.read("A.kt").as_deref(), Some("edited"));
        assert_eq!(reader.read("B.kt").as_deref(), Some("on disk"));
        assert_eq!(reader.read(dir.join("B.kt").to_str().unwrap()).as_deref(), Some("on disk"));
        assert_eq!(reader.read("C.kt"), None);
        // Saved: back to the file.
        reader.documents.write().unwrap().remove("A.kt");
        assert_eq!(reader.read("A.kt").as_deref(), Some("saved"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Gives the Kotlin / Java uses in `found` (grouped by language so far)
/// IntelliJ's usage types as their groups, reading each file once
/// (`read`), and sorts them as the Find window groups them: declarations
/// first, then the groups by name, as `UsageTypeGroup` compares.
fn classify_usages(index: &ProjectIndex, found: &mut [Usage], target: super::usage_types::Target, read: impl Fn(&str) -> Option<String> + Sync) {
    use super::lang::Lang;
    let lang_of = |path: &str| index.file(path).map(|e| e.lang).or_else(|| Lang::from_path(path));
    let mut by_file: std::collections::HashMap<&str, Vec<usize>> = std::collections::HashMap::new();
    for (i, u) in found.iter().enumerate() {
        if let Some(lang @ (Lang::Kotlin | Lang::Java)) = lang_of(&u.path)
            && u.group == lang.name()
        {
            by_file.entry(u.path.as_str()).or_default().push(i);
        }
    }
    if by_file.is_empty() {
        return;
    }
    let mut declared: std::collections::HashMap<&str, Vec<(u32, u32)>> = std::collections::HashMap::new();
    for u in found.iter().filter(|u| u.group == "Declarations") {
        declared.entry(u.path.as_str()).or_default().push((u.line, u.col));
    }
    // Each file is parsed: on every core, for a symbol used all over.
    let files: Vec<(&str, Vec<usize>)> = by_file.into_iter().collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8).min(files.len());
    let groups: Vec<(usize, &'static str)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut groups = Vec::new();
                    while let Some((path, uses)) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let lang = lang_of(path).unwrap_or(Lang::Kotlin);
                        let Some(text) = read(path) else { continue };
                        let Some(tree) = super::symbols::parse(lang, &text) else { continue };
                        let offset = |line, col| crate::domain::rename::offset_of(&text, line, col);
                        let declarations: Vec<usize> = declared.get(path).into_iter().flatten().filter_map(|&(line, col)| offset(line, col)).collect();
                        for &i in uses {
                            if let Some(at) = offset(found[i].line, found[i].col) {
                                groups.push((i, super::usage_types::usage_type(lang, &tree, &text, at, target, &declarations)));
                            }
                        }
                    }
                    groups
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    for (i, group) in groups {
        found[i].group = group.to_owned();
    }
    found.sort_by(|a, b| (a.group != "Declarations", &a.group, &a.path, a.line, a.col).cmp(&(b.group != "Declarations", &b.group, &b.path, b.line, b.col)));
}
