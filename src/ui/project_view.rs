//! The Project tool window, after IntelliJ's: a view selector (Project,
//! Project Files, Production, Tests, Open Files, Changed Files), the header's
//! New / Select Opened File / Expand All / Collapse All buttons, the ⋮ menu
//! (Behavior, Appearance, Sort By), speed search and keyboard navigation.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::component::{
    Disableable as _, Sizable as _,
    Icon,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, Point, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, UniformListScrollHandle, Window, anchored, deferred, div, point, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::domain::android_view::{ViewKind, ViewNode, android_tree};
use crate::git::status::StatusKind;
use crate::index::libraries::ExternalIndex;
use crate::index::nav::Target;
use crate::index::store::FileEntry;
use crate::index::symbols::{Symbol, SymbolKind};
use crate::index::service::{CodeIndex, IndexEvent};
use crate::model::{RepoEvent, RepoModel};
use crate::settings::{ProjectSettings, ProjectSort, Settings};
use crate::theme::ActivePalette as _;
use crate::ui::as_icons::{self as icons, AsIcon};
use crate::ui::common::{self, row_height, tool_button};
use crate::ui::file_menus::{FileActions, FileClipboard, ProjectTarget};
use crate::ui::navigate::OpenTarget;

/// The view selector's choices ("Project ▾").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectMode {
    /// Android Studio's Android view: modules, their manifests, sources
    /// and resources, and Gradle Scripts.
    Android,
    Project,
    ProjectFiles,
    Production,
    Tests,
    OpenFiles,
    Changed,
}

impl ProjectMode {
    const ALL: [ProjectMode; 7] = [Self::Android, Self::Project, Self::ProjectFiles, Self::Production, Self::Tests, Self::OpenFiles, Self::Changed];

    pub fn label(self) -> &'static str {
        match self {
            Self::Android => "Android",
            Self::Project => "Project",
            Self::ProjectFiles => "Project Files",
            Self::Production => "Production",
            Self::Tests => "Tests",
            Self::OpenFiles => "Open Files",
            Self::Changed => "Changed Files",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RowKind {
    Root,
    Dir,
    File,
    /// "External Libraries" and one library under it.
    Libraries,
    Library,
    /// A library's archive ("core-1.13.1.jar  library root").
    LibraryRoot,
    /// A class of a library's JVM sources, shown as IntelliJ shows a jar.
    Class,
}

/// The icon of a library class, after IntelliJ's.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum ClassIcon {
    Class,
    Abstract,
    Interface,
    Enum,
    Annotation,
    Object,
    /// A Kotlin file's top-level functions ("UtilsKt").
    Facade,
}

#[derive(Clone, Debug)]
struct Row {
    depth: usize,
    name: String,
    /// Repository-relative; empty for the root row.
    path: String,
    kind: RowKind,
    /// Ignored by Git: IntelliJ's "excluded", drawn in olive.
    excluded: bool,
    /// Has no children (a file, a class without nested classes).
    leaf: bool,
    /// A folder holding a build file: a module, with the module badge.
    module: bool,
    /// A Gradle module: Android Studio draws it with the green badge.
    android: bool,
    /// Greyed after the name: a library's location, "library root".
    note: Option<String>,
    /// Inside a library: drawn on IntelliJ's "non-project files" yellow.
    library: bool,
    /// A library's group ("Gradle", "Android SDK"…) for its icon.
    group: &'static str,
    /// A class row's icon and whether it comes from Kotlin.
    class: Option<(ClassIcon, bool)>,
    /// A class row's source: (absolute file, line, column).
    source: Option<(String, u32, u32)>,
    /// A node of the Android view: its icon.
    view: Option<ViewKind>,
}

impl Row {
    fn new(depth: usize, name: String, path: String, kind: RowKind, excluded: bool) -> Self {
        let leaf = kind == RowKind::File;
        Row { depth, name, path, kind, excluded, leaf, module: false, android: false, note: None, library: false, group: "", class: None, source: None, view: None }
    }
}

#[derive(Default)]
struct Dir {
    dirs: BTreeMap<String, Dir>,
    /// (name, excluded)
    files: Vec<(String, bool)>,
    excluded: bool,
    /// An excluded folder's children come from disk on first expand.
    loaded: bool,
}

impl Dir {
    fn insert(&mut self, path: &str, excluded: bool) {
        let mut dir = self;
        let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let Some(last) = parts.pop() else { return };
        for part in parts {
            dir = dir.dirs.entry(part.to_owned()).or_insert_with(|| Dir { loaded: true, ..Default::default() });
        }
        if path.ends_with('/') {
            let d = dir.dirs.entry(last.to_owned()).or_default();
            d.excluded = excluded;
            d.loaded = !excluded;
        } else {
            dir.files.push((last.to_owned(), excluded));
        }
    }

    fn get_mut(&mut self, path: &str) -> Option<&mut Dir> {
        let mut dir = self;
        for part in path.split('/').filter(|p| !p.is_empty()) {
            dir = dir.dirs.get_mut(part)?;
        }
        Some(dir)
    }
}

/// The Project tool window.
pub struct ProjectView {
    index: Entity<CodeIndex>,
    model: Option<Entity<RepoModel>>,
    actions: Option<FileActions>,
    clipboard: FileClipboard,
    mode: ProjectMode,
    settings: ProjectSettings,
    tree: Dir,
    /// The Android view's tree.
    android: Rc<Vec<ViewNode>>,
    /// Its source files shown as their class ("MainActivity"), as Android
    /// Studio: the file's one top-level type, named as the file.
    android_classes: Rc<HashMap<String, (ClassIcon, bool)>>,
    expanded: HashSet<String>,
    /// The lead row: the one the keyboard moves from, the context menu's.
    selected: Option<String>,
    /// Every selected row (Ctrl/Shift+click, Shift+arrows), the lead included.
    selection: HashSet<String>,
    /// Where a Shift+click or Shift+arrow range starts.
    anchor: Option<String>,
    rows: Rc<Vec<Row>>,
    files: Rc<Vec<String>>,
    /// `git ls-files --ignored --directory`: folders end with '/'.
    ignored: Rc<Vec<String>>,
    open_files: Vec<String>,
    current_file: Option<String>,
    status: Rc<HashMap<String, StatusKind>>,
    /// Folders holding changed files (VCS-colored like their files).
    changed_dirs: Rc<HashSet<String>>,
    /// Speed search: the typed text while the popup is shown.
    search: Option<String>,
    /// The New menu opened by its shortcut, and where.
    new_popup: Option<(Entity<PopupMenu>, Point<Pixels>, Subscription)>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    root_dir: Option<PathBuf>,
    /// External Libraries, with their files' symbols for the class view.
    external: Arc<ExternalIndex>,
    _subscriptions: Vec<Subscription>,
}

/// Row keys under External Libraries (not repository paths).
const LIBRARIES_KEY: &str = "\u{1}libraries";

fn library_key(ix: usize) -> String {
    format!("\u{1}library/{ix}")
}

/// The path segment of a library's archive row, under its library key.
const LIBRARY_ROOT: &str = "\u{2}root";

/// Sources IntelliJ shows as compiled classes.
fn is_jvm_source(path: &str) -> bool {
    path.ends_with(".java") || path.ends_with(".kt")
}

/// Sorts each level of a flattened tree, children kept under their parent:
/// packages first, then classes and files by name.
fn sort_siblings(rows: &mut Vec<Row>) {
    fn sort(rows: Vec<Row>) -> Vec<Row> {
        let Some(depth) = rows.first().map(|r| r.depth) else { return rows };
        let mut blocks: Vec<Vec<Row>> = Vec::new();
        for row in rows {
            match blocks.last_mut() {
                Some(block) if row.depth > depth => block.push(row),
                _ => blocks.push(vec![row]),
            }
        }
        blocks.sort_by_cached_key(|b| (b[0].kind != RowKind::Dir, b[0].name.to_lowercase()));
        let mut out = Vec::new();
        for mut block in blocks {
            let children = block.split_off(1);
            out.extend(block);
            out.extend(sort(children));
        }
        out
    }
    *rows = sort(std::mem::take(rows));
}

impl EventEmitter<OpenTarget> for ProjectView {}

/// Rows dragged in the Project view (repository-relative paths).
#[derive(Clone)]
struct ProjectDrag {
    paths: Vec<String>,
    label: String,
}

impl Render for ProjectDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        div().px_2().py_1().rounded(px(4.)).bg(palette.selection).border_1().border_color(palette.accent).text_sm().text_color(palette.text).child(self.label.clone())
    }
}

/// Show a file in the editor's preview tab (a single click, Enable Preview Tab).
pub struct PreviewFile(pub String);

impl EventEmitter<PreviewFile> for ProjectView {}

impl Focusable for ProjectView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ProjectView {
    pub fn new(index: Entity<CodeIndex>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            cx.subscribe(&index, |this, _, event: &IndexEvent, cx| {
                match event {
                    IndexEvent::Changed => this.reload(cx),
                    // The Android view shows the variant's source sets.
                    IndexEvent::Variants if this.mode == ProjectMode::Android => {
                        this.rebuild_tree(cx);
                        this.flatten();
                        cx.notify();
                    }
                    _ => {}
                }
            }),
            cx.observe_global::<Settings>(|this, cx| {
                let settings = Settings::get(cx).project.clone();
                if settings != this.settings {
                    let excluded_changed = settings.show_excluded != this.settings.show_excluded;
                    this.settings = settings;
                    if excluded_changed {
                        this.rebuild_tree(cx);
                    }
                    this.flatten();
                    cx.notify();
                }
            }),
        ];
        let mut expanded = HashSet::new();
        expanded.insert(String::new());
        let mut this = Self {
            index,
            model: None,
            actions: None,
            clipboard: Rc::default(),
            mode: ProjectMode::Project,
            settings: Settings::get(cx).project.clone(),
            tree: Dir::default(),
            android: Rc::default(),
            android_classes: Rc::default(),
            expanded,
            selected: None,
            selection: HashSet::new(),
            anchor: None,
            rows: Rc::default(),
            files: Rc::default(),
            ignored: Rc::default(),
            open_files: Vec::new(),
            current_file: None,
            status: Rc::default(),
            changed_dirs: Rc::default(),
            search: None,
            new_popup: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            root_dir: None,
            external: Arc::default(),
            _subscriptions: subscriptions,
        };
        this.reload(cx);
        this
    }

    pub fn set_menu(&mut self, model: Entity<RepoModel>, actions: FileActions, cx: &mut Context<Self>) {
        self._subscriptions.push(cx.subscribe(&model, |this, _, event: &RepoEvent, cx| {
            if matches!(event, RepoEvent::Reloaded) {
                this.reload_status(cx);
            }
        }));
        self.model = Some(model);
        self.actions = Some(actions);
        self.reload_status(cx);
    }

    /// The editor switched files: remembered for Select Opened File, and
    /// selected right away under Always Select Opened File.
    pub fn file_opened(&mut self, path: &str, open_files: Vec<String>, cx: &mut Context<Self>) {
        self.current_file = Some(path.to_owned());
        self.open_files = open_files;
        if self.mode == ProjectMode::OpenFiles {
            self.rebuild_tree(cx);
            self.expand_all(cx);
        }
        if self.settings.autoscroll_from_source {
            self.reveal(path, cx);
        }
        cx.notify();
    }

    /// Tabs closed: the Open Files view follows.
    /// The folders open in the tree, project-relative ("" the root).
    pub fn open_folders(&self) -> impl Iterator<Item = &String> {
        self.expanded.iter()
    }

    pub fn set_open_files(&mut self, open_files: Vec<String>, cx: &mut Context<Self>) {
        self.open_files = open_files;
        if self.mode == ProjectMode::OpenFiles {
            self.rebuild_tree(cx);
            self.expand_all(cx);
        }
        cx.notify();
    }

    /// An empty folder shown from disk was deleted or renamed.
    fn tree_has_missing_empty_dirs(&self) -> bool {
        fn walk(dir: &Dir, path: &str, root: &Path) -> bool {
            dir.dirs.iter().any(|(name, d)| {
                let p = if path.is_empty() { name.clone() } else { format!("{path}/{name}") };
                (!d.excluded && d.dirs.is_empty() && d.files.is_empty() && !root.join(&p).is_dir()) || walk(d, &p, root)
            })
        }
        self.root_dir.as_deref().is_some_and(|root| walk(&self.tree, "", root))
    }

    fn root(&self, cx: &App) -> Option<PathBuf> {
        self.index.read(cx).root().map(Path::to_path_buf)
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (files, external) = self
            .index
            .read(cx)
            .index
            .read()
            .map(|i| (i.all_files.clone(), i.external.clone()))
            .unwrap_or_default();
        // The library index is replaced, never changed in place.
        if !Arc::ptr_eq(&external, &self.external) {
            self.external = external;
            self.flatten();
            cx.notify();
        }
        if *self.files == files && !self.files.is_empty() {
            // Same files; a folder may still have been created or removed.
            let open: Vec<String> = self.expanded.iter().cloned().collect();
            let gone = self.tree_has_missing_empty_dirs();
            if gone {
                self.rebuild_tree(cx);
            }
            if self.add_empty_dirs(&open) || gone {
                self.flatten();
                cx.notify();
            }
            return;
        }
        // A project opening: Android projects show the Android view, as
        // Android Studio, unless Project was picked last.
        let opening = self.files.is_empty() || self.root(cx) != self.root_dir;
        if opening && matches!(self.mode, ProjectMode::Project | ProjectMode::Android) {
            let android = files.iter().any(|f| f.ends_with("src/main/AndroidManifest.xml"));
            self.mode = match Settings::get(cx).project_view.as_str() {
                "Project" => ProjectMode::Project,
                _ if android => ProjectMode::Android,
                _ => ProjectMode::Project,
            };
        }
        self.files = Rc::new(files);
        self.root_dir = self.root(cx);
        self.rebuild_tree(cx);
        self.flatten();
        cx.notify();
        self.load_ignored(cx);
    }

    fn load_ignored(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root(cx) else { return };
        // Each repository's ignored files (a multi-root project's top folder
        // may be no repository at all), as project paths.
        let mut roots: Vec<(PathBuf, String)> = self
            .model
            .as_ref()
            .map(|m| m.read(cx).root_states().iter().map(|s| (s.path.clone(), s.prefix.clone())).collect())
            .unwrap_or_default();
        if roots.is_empty() {
            roots.push((root.clone(), String::new()));
        }
        // A nested root's folder, ignored by the repository around it,
        // shows that root's own files instead.
        let nested: Vec<String> = roots.iter().filter(|(_, p)| !p.is_empty()).map(|(_, p)| format!("{p}/")).collect();
        // Mark Directory As › Excluded: shown as excluded folders.
        let marked: Vec<String> = crate::infra::excluded_store::load(&root).folders().iter().map(|f| format!("{f}/")).collect();
        // Without version control nothing is ignored, but the build folders
        // the file list skips still show, as excluded.
        let skipped = self.model.as_ref().is_some_and(|m| m.read(cx).unversioned()).then(|| self.files.to_vec());
        let task = cx.background_spawn(async move {
            let mut ignored = skipped.map(|files| skipped_folders(&roots[0].0, &files)).unwrap_or_default();
            for (root, prefix) in roots {
                let Ok(output) = crate::git::git_process()
                    .args(["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"])
                    .current_dir(&root)
                    .output()
                else {
                    continue;
                };
                ignored.extend(
                    output
                        .stdout
                        .split(|b| *b == 0)
                        .filter(|p| !p.is_empty())
                        .map(|p| {
                            let p = String::from_utf8_lossy(p);
                            if prefix.is_empty() { p.into_owned() } else { format!("{prefix}/{p}") }
                        })
                        .filter(|p| {
                            let own = format!("{prefix}/");
                            !nested.iter().filter(|n| **n != own).any(|n| p.starts_with(n.as_str()) || n.starts_with(p.as_str()) && p.ends_with('/'))
                        }),
                );
            }
            ignored.extend(marked);
            ignored
        });
        cx.spawn(async move |this, cx| {
            let ignored = task.await;
            let _ = this.update(cx, |this, cx| {
                if *this.ignored != ignored {
                    this.ignored = Rc::new(ignored);
                    this.rebuild_tree(cx);
                    this.flatten();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reload_status(&mut self, cx: &mut Context<Self>) {
        let Some(model) = &self.model else { return };
        let mut status = HashMap::new();
        let mut dirs = HashSet::new();
        for entry in &model.read(cx).project_status().entries {
            status.insert(entry.path.clone(), entry.kind);
            if entry.kind != StatusKind::Unversioned {
                let mut p = entry.path.as_str();
                while let Some(ix) = p.rfind('/') {
                    p = &p[..ix];
                    if !dirs.insert(p.to_owned()) {
                        break;
                    }
                }
            }
        }
        if *self.status == status {
            return;
        }
        self.status = Rc::new(status);
        self.changed_dirs = Rc::new(dirs);
        if self.mode == ProjectMode::Changed {
            self.rebuild_tree(cx);
            self.flatten();
        }
        cx.notify();
    }

    /// The files the current view shows, before folders are built.
    fn rebuild_tree(&mut self, cx: &mut Context<Self>) {
        let mut tree = Dir { loaded: true, ..Default::default() };
        if self.mode == ProjectMode::Android {
            let name = self.root_dir.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // The picked build variant's source sets only, as Android Studio.
            let modules = self.index.read(cx).index.read().map(|i| i.modules.clone()).unwrap_or_default();
            let files: Vec<String> = self.files.iter().filter(|f| modules.in_active_variant(f)).cloned().collect();
            self.android = Rc::new(android_tree(&name, &files));
            let mut classes = HashMap::new();
            if let Ok(index) = self.index.read(cx).index.read() {
                for f in files.iter().filter(|f| is_jvm_source(f)) {
                    let Some(entry) = index.files.get(f) else { continue };
                    let kotlin = !f.ends_with(".java");
                    let stem = Path::new(f).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let top: Vec<&Symbol> = entry.symbols.iter().filter(|s| s.container.is_none() && s.kind != SymbolKind::EnumMember).collect();
                    // Kotlin: the class alone, no top-level functions or properties beside it.
                    if let [only] = top.as_slice() {
                        if only.kind.is_type() && only.kind != SymbolKind::TypeAlias && only.name == stem {
                            classes.insert(f.clone(), (class_kind(only), kotlin));
                        }
                    } else if !kotlin {
                        if let Some(public) = top.iter().find(|s| s.kind.is_type() && s.name == stem) {
                            classes.insert(f.clone(), (class_kind(public), kotlin));
                        }
                    }
                }
            }
            self.android_classes = Rc::new(classes);
        }
        let files: Vec<String> = match self.mode {
            ProjectMode::Project | ProjectMode::ProjectFiles | ProjectMode::Android => self.files.to_vec(),
            ProjectMode::Production => self.files.iter().filter(|f| !crate::index::text_search::is_test_path(f)).cloned().collect(),
            ProjectMode::Tests => self.files.iter().filter(|f| crate::index::text_search::is_test_path(f)).cloned().collect(),
            ProjectMode::OpenFiles => self.open_files.clone(),
            ProjectMode::Changed => {
                let mut v: Vec<String> = self.status.keys().cloned().collect();
                v.sort();
                v
            }
        };
        for f in &files {
            tree.insert(f, false);
        }
        if self.settings.show_excluded && matches!(self.mode, ProjectMode::Project | ProjectMode::ProjectFiles) {
            for p in self.ignored.iter() {
                tree.insert(p, true);
            }
        }
        self.tree = tree;
        let open: Vec<String> = self.expanded.iter().cloned().collect();
        self.add_empty_dirs(&open);
    }

    /// Empty folders have no files in the index: the open folders' empty
    /// subfolders come from disk (New › Directory shows at once). Returns
    /// whether any was added.
    fn add_empty_dirs(&mut self, open: &[String]) -> bool {
        let Some(root) = self.root_dir.clone() else { return false };
        if !matches!(self.mode, ProjectMode::Project | ProjectMode::ProjectFiles) {
            return false;
        }
        let mut added = false;
        for open in open {
            let Some(dir) = self.tree.get_mut(open) else { continue };
            if dir.excluded {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(root.join(open)) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let empty = entry.file_type().is_ok_and(|t| t.is_dir()) && std::fs::read_dir(entry.path()).is_ok_and(|mut d| d.next().is_none());
                if empty && !dir.dirs.contains_key(&name) {
                    dir.dirs.insert(name, Dir { loaded: true, ..Default::default() });
                    added = true;
                }
            }
        }
        added
    }

    /// Reads an excluded folder's children from disk the first time it opens.
    fn load_dir(&mut self, path: &str, root: &Path) {
        let Some(dir) = self.tree.get_mut(path) else { return };
        if dir.loaded {
            return;
        }
        dir.loaded = true;
        let Ok(entries) = std::fs::read_dir(root.join(path)) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                dir.dirs.insert(name, Dir { excluded: true, ..Default::default() });
            } else {
                dir.files.push((name, true));
            }
        }
    }

    fn flatten(&mut self) {
        let mut rows = Vec::new();
        if self.mode == ProjectMode::Android {
            fn add(nodes: &[ViewNode], depth: usize, expanded: &HashSet<String>, classes: &HashMap<String, (ClassIcon, bool)>, rows: &mut Vec<Row>) {
                for n in nodes {
                    let kind = if n.kind == ViewKind::File { RowKind::File } else { RowKind::Dir };
                    let module = n.kind == ViewKind::Module;
                    let path = n.path.clone().filter(|_| matches!(n.kind, ViewKind::File | ViewKind::Module)).unwrap_or_else(|| n.key.clone());
                    let class = classes.get(&path).copied().filter(|_| kind == RowKind::File);
                    let label = match class {
                        Some(_) => Path::new(&n.label).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                        None => n.label.clone(),
                    };
                    rows.push(Row { note: n.note.clone(), module, android: module, view: Some(n.kind), class, ..Row::new(depth, label, path.clone(), kind, false) });
                    if kind == RowKind::Dir && expanded.contains(&path) {
                        add(&n.children, depth + 1, expanded, classes, rows);
                    }
                }
            }
            add(&self.android, 0, &self.expanded, &self.android_classes, &mut rows);
            if self.external.listed().next().is_some() {
                self.library_rows(&mut rows);
            }
            self.rows = Rc::new(rows);
            return;
        }
        let root_dir = self.root_dir.clone();
        let base = if self.mode == ProjectMode::Project {
            let name = root_dir.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            rows.push(Row::new(0, name, String::new(), RowKind::Root, false));
            if !self.expanded.contains("") {
                self.rows = Rc::new(rows);
                return;
            }
            1
        } else {
            0
        };
        let ctx = WalkCtx { expanded: &self.expanded, settings: &self.settings, root: root_dir.as_deref(), package_dots: false };
        walk(&self.tree, "", base, &ctx, &mut rows);
        if self.mode == ProjectMode::Project && self.external.listed().next().is_some() {
            self.library_rows(&mut rows);
        }
        self.rows = Rc::new(rows);
    }

    /// External Libraries, after the project as in IntelliJ: each library,
    /// its archive ("library root"), then packages and classes for JVM
    /// sources, folders and files for the rest. File rows carry absolute paths.
    fn library_rows(&self, rows: &mut Vec<Row>) {
        rows.push(Row::new(0, "External Libraries".into(), LIBRARIES_KEY.into(), RowKind::Libraries, false));
        if !self.expanded.contains(LIBRARIES_KEY) {
            return;
        }
        let ctx = WalkCtx { expanded: &self.expanded, settings: &self.settings, root: None, package_dots: true };
        for (ix, library) in self.external.listed() {
            let key = library_key(ix);
            let open = self.expanded.contains(&key);
            rows.push(Row { note: library.location.clone(), group: library.group, ..Row::new(1, library.name.clone(), key.clone(), RowKind::Library, false) });
            if !open {
                continue;
            }
            let mut depth = 2;
            if let Some(label) = &library.root_label {
                let root_key = format!("{key}/{LIBRARY_ROOT}");
                rows.push(Row { note: Some("library root".into()), library: true, ..Row::new(2, label.clone(), root_key.clone(), RowKind::LibraryRoot, false) });
                if !self.expanded.contains(&root_key) {
                    continue;
                }
                depth = 3;
            }
            let mut tree = Dir { loaded: true, ..Default::default() };
            for file in &library.files {
                if let Ok(rel) = Path::new(file).strip_prefix(&library.root) {
                    tree.insert(&rel.to_string_lossy().replace('\\', "/"), false);
                }
            }
            let prefix = format!("{key}/");
            let start = rows.len();
            walk(&tree, &prefix, depth, &ctx, rows);
            let mut out = Vec::with_capacity(rows.len() - start);
            for mut row in rows.drain(start..) {
                row.library = true;
                if row.kind != RowKind::File {
                    out.push(row);
                    continue;
                }
                let path = library.root.join(&row.path[prefix.len()..]).to_string_lossy().into_owned();
                match self.external.files.get(&path).filter(|_| is_jvm_source(&path)) {
                    // A source file shows as the classes compiled from it.
                    Some(entry) => self.class_rows(&path, entry, row.depth, &mut out),
                    None => {
                        row.path = path;
                        out.push(row);
                    }
                }
            }
            // Packages first, then classes and files by name, as in a jar.
            sort_siblings(&mut out);
            rows.extend(out);
        }
    }

    /// A JVM source file's top-level classes, each with its nested classes
    /// when expanded; a Kotlin file's top-level functions as "NameKt".
    fn class_rows(&self, path: &str, entry: &FileEntry, depth: usize, out: &mut Vec<Row>) {
        let kotlin = !path.ends_with(".java");
        let types: Vec<&Symbol> = entry.symbols.iter().filter(|s| s.kind.is_type() && s.kind != SymbolKind::TypeAlias).collect();
        let start = out.len();
        fn add(this: &ProjectView, path: &str, types: &[&Symbol], container: Option<&str>, depth: usize, kotlin: bool, out: &mut Vec<Row>) {
            for symbol in types.iter().filter(|s| s.container.as_deref() == container) {
                let qualified = match container {
                    Some(c) => format!("{c}.{}", symbol.name),
                    None => symbol.name.clone(),
                };
                let key = format!("{path}#{qualified}");
                let nested = types.iter().any(|s| s.container.as_deref() == Some(qualified.as_str()));
                let icon = class_kind(symbol);
                out.push(Row {
                    leaf: !nested,
                    library: true,
                    class: Some((icon, kotlin)),
                    source: Some((path.to_owned(), symbol.line, symbol.col)),
                    ..Row::new(depth, symbol.name.clone(), key.clone(), RowKind::Class, false)
                });
                if nested && this.expanded.contains(&key) {
                    add(this, path, types, Some(&qualified), depth + 1, kotlin, out);
                }
            }
        }
        add(self, path, &types, None, depth, kotlin, out);
        let top_level = |s: &&Symbol| s.container.is_none() && !s.kind.is_type() && s.kind != SymbolKind::EnumMember;
        if kotlin && entry.symbols.iter().any(|s| top_level(&s)) {
            let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let first = entry.symbols.iter().find(top_level).map_or((0, 0), |s| (s.line, s.col));
            out.push(Row {
                leaf: true,
                library: true,
                class: Some((ClassIcon::Facade, true)),
                source: Some((path.to_owned(), first.0, first.1)),
                ..Row::new(depth, format!("{stem}Kt"), format!("{path}#{stem}Kt"), RowKind::Class, false)
            });
        }
        if out.len() == start {
            // Nothing declared (package-info, a script): the file itself.
            let name = Path::new(path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(Row { library: true, ..Row::new(depth, name, path.to_owned(), RowKind::File, false) });
        }
    }

    fn select_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(path) = self.rows.get(ix).map(|r| r.path.clone()) {
            self.select_only(path);
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// One row selected, the range anchor on it.
    fn select_only(&mut self, path: String) {
        self.selection.clear();
        self.selection.insert(path.clone());
        self.anchor = Some(path.clone());
        self.selected = Some(path);
    }

    /// Shift+click / Shift+arrows: the rows from the anchor to `ix`
    /// (added to the selection with Ctrl held), `ix` becoming the lead.
    fn select_range(&mut self, ix: usize, add: bool) {
        let Some(path) = self.rows.get(ix).map(|r| r.path.clone()) else { return };
        let from = self.anchor.as_ref().and_then(|a| self.rows.iter().position(|r| &r.path == a)).unwrap_or(ix);
        if !add {
            self.selection.clear();
        }
        let (a, b) = (from.min(ix), from.max(ix));
        self.selection.extend(self.rows[a..=b].iter().map(|r| r.path.clone()));
        if self.anchor.is_none() {
            self.anchor = Some(path.clone());
        }
        self.selected = Some(path);
    }

    /// Ctrl+click: adds the row to the selection, or takes it out.
    fn toggle_selected(&mut self, path: String) {
        if self.selection.remove(&path) {
            if self.selected.as_ref() == Some(&path) {
                self.selected = self.rows.iter().find(|r| self.selection.contains(&r.path)).map(|r| r.path.clone());
            }
        } else {
            self.selection.insert(path.clone());
            self.selected = Some(path.clone());
        }
        self.anchor = Some(path);
    }

    /// Shift+arrow keys: moves the lead, extending the selection from the anchor.
    fn extend_to(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.select_range(ix, false);
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// The selected rows that are shown, top to bottom.
    fn selected_rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = self.rows.iter().filter(|r| self.selection.contains(&r.path)).cloned().collect();
        if rows.is_empty() {
            rows.extend(self.selected_ix().and_then(|ix| self.rows.get(ix).cloned()));
        }
        rows
    }

    /// After folding: rows that went out of sight leave the selection;
    /// if the lead did, the folded row takes its place, as in IntelliJ.
    fn prune_selection(&mut self, folded: &str) {
        let shown: HashSet<&str> = self.rows.iter().map(|r| r.path.as_str()).collect();
        let lead_hidden = self.selected.as_deref().is_some_and(|s| !shown.contains(s));
        self.selection.retain(|p| shown.contains(p.as_str()));
        if lead_hidden {
            self.selection.insert(folded.to_owned());
            self.selected = Some(folded.to_owned());
            self.anchor = Some(folded.to_owned());
        }
    }

    fn selected_ix(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|r| &r.path == selected)
    }

    fn toggle(&mut self, path: &str, cx: &mut Context<Self>) {
        let folding = self.expanded.remove(path);
        if !folding {
            self.expanded.insert(path.to_owned());
            if let Some(root) = self.root(cx) {
                self.load_dir(path, &root);
            }
            self.add_empty_dirs(&[path.to_owned()]);
        }
        self.flatten();
        if folding {
            self.prune_selection(path);
        }
        cx.notify();
    }

    /// A single click with Enable Preview Tab: the workspace shows the file in its preview tab.
    fn preview(&mut self, path: String, cx: &mut Context<Self>) {
        cx.emit(PreviewFile(path));
    }

    fn open(&mut self, path: String, cx: &mut Context<Self>) {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_owned();
        cx.emit(OpenTarget(Target { path, line: 0, col: 0, name, label: String::new(), container: None }));
    }

    /// A file, or a class at its declaration.
    fn open_row(&mut self, row: &Row, cx: &mut Context<Self>) {
        match &row.source {
            Some((path, line, col)) => {
                cx.emit(OpenTarget(Target { path: path.clone(), line: *line, col: *col, name: row.name.clone(), label: String::new(), container: None }))
            }
            None => self.open(row.path.clone(), cx),
        }
    }

    /// IntelliJ's tree: a click selects (Ctrl adds or removes the row, Shift
    /// selects the range from the last click), a double click opens a file
    /// or folds a folder; the arrow folds on a single click.
    fn click(&mut self, ix: usize, count: usize, modifiers: gpui_kit::Modifiers, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix).cloned() else { return };
        window.focus(&self.focus, cx);
        self.search = None;
        if modifiers.shift {
            self.select_range(ix, modifiers.secondary());
            cx.notify();
            return;
        }
        if modifiers.secondary() {
            self.toggle_selected(row.path.clone());
            cx.notify();
            return;
        }
        self.select_only(row.path.clone());
        match row.kind {
            RowKind::File if count >= 2 => self.open(row.path, cx),
            RowKind::File if count == 1 && self.settings.preview_tab => self.preview(row.path, cx),
            RowKind::File if count == 1 && self.settings.single_click => self.open(row.path, cx),
            // A class opens on a double click; its arrow folds nested classes.
            RowKind::Class if count >= 2 => self.open_row(&row, cx),
            RowKind::Class if count == 1 && self.settings.single_click => self.open_row(&row, cx),
            // Folders fold on a double click (the third click of a triple click doesn't undo it).
            _ if !row.leaf && row.kind != RowKind::Class && count == 2 => self.toggle(&row.path, cx),
            _ => {}
        }
        cx.notify();
    }

    /// The arrow in front of a folder: folds it without touching the selection.
    fn chevron_click(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.search = None;
        self.toggle(path, cx);
    }

    /// Rows dropped on a folder: IntelliJ's Move (Copy with Ctrl held).
    fn drop_on(&mut self, row: &Row, drag: &ProjectDrag, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.target(row, cx) else { return };
        let target = ProjectTarget { items: vec![(row.path.clone(), true)], ..target };
        let sources: Vec<PathBuf> = drag.paths.iter().filter(|p| !p.is_empty()).map(|p| target.root.join(p)).collect();
        let copy = window.modifiers().secondary();
        window.defer(cx, move |window, cx| crate::ui::file_menus::drop_items(&target, sources, copy, window, cx));
    }

    /// Right click: a row outside the selection becomes the selection;
    /// one inside keeps it, so the menu acts on every selected row.
    fn right_click(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if !self.selection.contains(path) {
            self.select_only(path.to_owned());
        } else {
            self.selected = Some(path.to_owned());
        }
        cx.notify();
    }

    /// Select In › Project View, and the Select Opened File button.
    pub fn reveal(&mut self, path: &str, cx: &mut Context<Self>) {
        // A generated source has an absolute path, but its place is in the tree.
        let own = self.root_dir.as_deref().and_then(|root| Path::new(path).strip_prefix(root).ok()).map(|p| p.to_string_lossy().replace('\\', "/"));
        let path = own.as_deref().unwrap_or(path);
        if crate::index::store::ProjectIndex::is_external(path) {
            self.reveal_library_file(path, cx);
            return;
        }
        if self.mode == ProjectMode::Android {
            match ViewNode::ancestors_of(&self.android, path) {
                Some(keys) => {
                    self.expanded.extend(keys);
                    self.select_only(path.to_owned());
                    self.flatten();
                    if let Some(ix) = self.selected_ix() {
                        self.scroll.scroll_to_item(ix, ScrollStrategy::Center);
                    }
                    return cx.notify();
                }
                // Not in the Android view (a README): the Project view shows it.
                None => {
                    self.mode = ProjectMode::Project;
                    self.rebuild_tree(cx);
                }
            }
        }
        if !self.tree_has(path) && self.mode != ProjectMode::Project {
            self.mode = ProjectMode::Project;
            self.rebuild_tree(cx);
        }
        self.expanded.insert(String::new());
        let parts: Vec<&str> = path.split('/').collect();
        let mut prefix = String::new();
        for part in &parts[..parts.len().saturating_sub(1)] {
            prefix = if prefix.is_empty() { (*part).to_owned() } else { format!("{prefix}/{part}") };
            self.expanded.insert(prefix.clone());
            // (A folder under an ignored one is read when it opens.)
            if let Some(root) = self.root(cx) {
                self.load_dir(&prefix, &root);
            }
        }
        self.select_only(path.to_owned());
        self.flatten();
        if let Some(ix) = self.selected_ix() {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }
        cx.notify();
    }

    fn reveal_library_file(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some((ix, _)) = self.external.listed().find(|(_, l)| l.files.binary_search_by(|f| f.as_str().cmp(path)).is_ok()) else { return };
        if self.mode != ProjectMode::Project {
            self.mode = ProjectMode::Project;
            self.rebuild_tree(cx);
        }
        let key = library_key(ix);
        self.expanded.insert(LIBRARIES_KEY.into());
        self.expanded.insert(key.clone());
        if self.external.libraries[ix].root_label.is_some() {
            self.expanded.insert(format!("{key}/{LIBRARY_ROOT}"));
        }
        if let Ok(rel) = Path::new(path).strip_prefix(&self.external.libraries[ix].root) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            let mut prefix = key;
            for part in rel.split('/').collect::<Vec<_>>().iter().rev().skip(1).rev() {
                prefix = format!("{prefix}/{part}");
                self.expanded.insert(prefix.clone());
            }
        }
        self.select_only(path.to_owned());
        self.flatten();
        if self.selected_ix().is_none() {
            // Shown as its classes: the first one stands for the file.
            if let Some(first) = self.rows.iter().find(|r| r.source.as_ref().is_some_and(|(f, _, _)| f == path)).map(|r| r.path.clone()) {
                self.select_only(first);
            }
        }
        if let Some(ix) = self.selected_ix() {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Center);
        }
        cx.notify();
    }

    fn tree_has(&mut self, path: &str) -> bool {
        let (dir, name) = path.rsplit_once(['/', '\\']).unwrap_or(("", path));
        self.tree.get_mut(dir).is_some_and(|d| d.files.iter().any(|(f, _)| f == name))
    }

    fn select_opened_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.current_file.clone() {
            self.reveal(&path, cx);
            window.focus(&self.focus, cx);
        }
    }

    fn expand_all(&mut self, cx: &mut Context<Self>) {
        fn collect(dir: &Dir, prefix: &str, out: &mut HashSet<String>) {
            for (name, sub) in &dir.dirs {
                // Excluded folders stay as they are, as in IntelliJ.
                if sub.excluded {
                    continue;
                }
                let path = format!("{prefix}{name}");
                collect(sub, &format!("{path}/"), out);
                out.insert(path);
            }
        }
        let mut all = HashSet::new();
        collect(&self.tree, "", &mut all);
        if self.mode == ProjectMode::Android {
            fn keys(nodes: &[ViewNode], out: &mut HashSet<String>) {
                for n in nodes.iter().filter(|n| n.kind != ViewKind::File) {
                    out.insert(if n.kind == ViewKind::Module { n.path.clone().unwrap_or_default() } else { n.key.clone() });
                    keys(&n.children, out);
                }
            }
            keys(&self.android, &mut all);
        }
        // Compacted chains are keyed by their full path, which is in `all` too.
        self.expanded.extend(all);
        self.expanded.insert(String::new());
        self.flatten();
        cx.notify();
    }

    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.expanded.clear();
        if self.mode == ProjectMode::Project {
            // IntelliJ keeps the project root open.
            self.expanded.insert(String::new());
        }
        self.flatten();
        if let Some(sel) = &self.selected {
            if !self.rows.iter().any(|r| &r.path == sel) {
                let top = sel.split('/').next().unwrap_or_default().to_owned();
                match self.rows.iter().find(|r| r.path == top || r.path.starts_with(&format!("{top}/"))).map(|r| r.path.clone()) {
                    Some(row) => self.select_only(row),
                    None => self.selected = None,
                }
            }
        }
        let shown: HashSet<&str> = self.rows.iter().map(|r| r.path.as_str()).collect();
        self.selection.retain(|p| shown.contains(p.as_str()));
        cx.notify();
    }

    fn set_mode(&mut self, mode: ProjectMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.search = None;
        self.rebuild_tree(cx);
        if matches!(mode, ProjectMode::OpenFiles | ProjectMode::Changed) {
            // Short lists: shown fully expanded.
            self.expand_all(cx);
        }
        self.flatten();
        cx.notify();
    }

    /// Library sources have no file actions (they're read-only).
    fn has_actions(row: &Row) -> bool {
        !(row.library || row.path.starts_with('\u{1}') || crate::index::store::ProjectIndex::is_external(&row.path))
    }

    /// The files and folders a row stands for: its own path, or for the
    /// Android view's groups a package's folders (the main one first) or a
    /// resource's copies.
    fn real_items(&self, row: &Row) -> Vec<(String, bool)> {
        if !row.path.starts_with('\u{1}') {
            return if Self::has_actions(row) { vec![(row.path.clone(), row.kind != RowKind::File)] } else { Vec::new() };
        }
        fn find<'a>(nodes: &'a [ViewNode], key: &str) -> Option<&'a ViewNode> {
            nodes.iter().find_map(|n| if n.key == key { Some(n) } else { find(&n.children, key) })
        }
        let Some(node) = find(&self.android, &row.path) else { return Vec::new() };
        let files: Vec<&String> = node.children.iter().filter_map(|c| c.path.as_ref().filter(|_| c.kind == ViewKind::File)).collect();
        match node.kind {
            ViewKind::Package => node.dirs.iter().map(|d| (d.clone(), true)).collect(),
            // A resource with several copies: "ic_launcher.webp (5)".
            ViewKind::Folder if node.note.is_some() && files.len() == node.children.len() => files.into_iter().map(|f| (f.clone(), false)).collect(),
            // A resource type's folder (or `res`): its folders, the main
            // source set's first.
            _ if node.kind == ViewKind::Res || node.kind == ViewKind::Folder && node.note.is_none() && node.key.contains("/res/") => {
                fn files_of<'a>(node: &'a ViewNode, out: &mut Vec<&'a String>) {
                    if node.kind == ViewKind::File {
                        out.extend(&node.path);
                    }
                    node.children.iter().for_each(|c| files_of(c, out));
                }
                let mut all = Vec::new();
                files_of(node, &mut all);
                let up = if node.kind == ViewKind::Res { 2 } else { 1 };
                let mut dirs: Vec<String> = all.iter().filter_map(|f| f.rsplitn(up + 1, '/').last().map(str::to_owned)).collect();
                dirs.sort_by_key(|d| (!d.contains("/src/main/"), d.clone()));
                dirs.dedup();
                dirs.into_iter().map(|d| (d, true)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The menu's target: `row`, with the rest of the selection when `row` is in it.
    fn target(&self, row: &Row, cx: &App) -> Option<ProjectTarget> {
        let own = self.real_items(row);
        let (path, is_dir) = own.first()?.clone();
        let (model, actions, root) = (self.model.clone()?, self.actions.clone()?, self.root(cx)?);
        let mut items: Vec<(String, bool)> = if self.selection.contains(&row.path) {
            self.selected_rows().iter().flat_map(|r| self.real_items(r)).collect()
        } else {
            Vec::new()
        };
        if !items.iter().any(|(p, _)| *p == path) {
            items = own;
        }
        // An item inside a selected folder goes with the folder.
        let dirs: Vec<String> = items.iter().filter(|(_, dir)| *dir).map(|(p, _)| p.clone()).collect();
        let inside = |path: &str| dirs.iter().any(|d| d != path && (d.is_empty() || path.starts_with(&format!("{d}/"))));
        items.retain(|(p, _)| *p == path || !inside(p));
        let mut files: Vec<String> = Vec::new();
        for (item, dir) in &items {
            let prefix = format!("{item}/");
            if item.is_empty() {
                files.extend(self.files.iter().cloned());
            } else if *dir {
                files.extend(self.files.iter().filter(|f| f.starts_with(&prefix)).cloned());
            } else if items.len() > 1 {
                files.push(item.clone());
            }
        }
        if items.len() > 1 {
            files.sort();
            files.dedup();
        }
        Some(ProjectTarget { model, root, path, is_dir, files, items, actions, clipboard: self.clipboard.clone() })
    }

    /// Where the toolbar's New creates: the selected row's folder (the root
    /// when nothing is selected).
    fn new_target(&self, cx: &App) -> Option<ProjectTarget> {
        let row = self.selected_ix().and_then(|ix| self.rows.get(ix).cloned()).unwrap_or(Row::new(0, String::new(), String::new(), RowKind::Root, false));
        self.target(&row, cx)
    }

    /// IntelliJ's NewElement (Alt+Insert, macOS ⌘N): the New menu under the
    /// selected row.
    fn open_new_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.new_target(cx) else { return };
        let menu = PopupMenu::build(window, cx, |menu, window, cx| {
            // The first item, past the title.
            crate::ui::diff_view::preselect(1, window, cx);
            crate::ui::file_menus::new_menu(menu.label("New"), &target)
        });
        let ix = self.selected_ix().unwrap_or(0);
        let at = {
            let state = self.scroll.0.borrow();
            let (bounds, offset) = (state.base_handle.bounds(), state.base_handle.offset());
            let depth = self.rows.get(ix).map_or(0, |r| r.depth);
            point(bounds.origin.x + px(24. + depth as f32 * 16.), bounds.origin.y + offset.y + px((ix + 1) as f32 * row_height()))
        };
        let dismissed = cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
            // Esc goes back to the tree; an item's dialog keeps its focus.
            if menu.focus_handle(cx).contains_focused(window, cx) {
                window.focus(&this.focus, cx);
            }
            this.new_popup = None;
            cx.notify();
        });
        window.focus(&menu.focus_handle(cx), cx);
        self.new_popup = Some((menu, at, dismissed));
        cx.notify();
    }

    // ---- Speed search ----------------------------------------------------

    fn matches(&self, row: &Row) -> bool {
        let Some(q) = self.search.as_deref().filter(|q| !q.is_empty()) else { return false };
        crate::index::nav::fuzzy_score(q, &row.name).is_some()
    }

    /// Moves to the next (or previous) row matching the speed search, starting at `from`.
    fn jump_match(&mut self, from: usize, forward: bool, cx: &mut Context<Self>) -> bool {
        let n = self.rows.len();
        for step in 0..n {
            let ix = if forward { (from + step) % n } else { (from + n - step % n) % n };
            if self.matches(&self.rows[ix]) {
                self.select_row(ix, cx);
                return true;
            }
        }
        false
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let m = k.modifiers;
        let ix = self.selected_ix();
        let row = ix.and_then(|ix| self.rows.get(ix).cloned());
        // The popup's keys are its own.
        if self.new_popup.is_some() {
            return;
        }
        let new_element = if cfg!(target_os = "macos") { m.platform && !m.alt && !m.control && k.key == "n" } else { m.alt && !m.control && k.key == "insert" };
        if new_element && !m.shift {
            self.search = None;
            self.open_new_popup(window, cx);
            cx.stop_propagation();
            return;
        }
        if (m.control || m.platform) && !m.alt && !m.shift && k.key == "f" {
            self.search.get_or_insert_with(String::new);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.search.is_some() {
            match k.key.as_str() {
                "escape" => self.search = None,
                "backspace" => {
                    if let Some(s) = &mut self.search {
                        s.pop();
                    }
                    let from = ix.unwrap_or(0);
                    self.jump_match(from, true, cx);
                }
                "down" => {
                    let from = ix.map_or(0, |i| i + 1);
                    self.jump_match(from, true, cx);
                }
                "up" => {
                    let from = ix.map_or(0, |i| i + self.rows.len().max(1) - 1);
                    self.jump_match(from, false, cx);
                }
                _ => {
                    if let Some(ch) = k.key_char.as_ref().filter(|_| !m.control && !m.alt && !m.platform) {
                        self.search.get_or_insert_with(String::new).push_str(ch);
                        let from = ix.unwrap_or(0);
                        self.jump_match(from, true, cx);
                    } else if k.key == "enter" {
                        self.search = None;
                        self.activate(row, cx);
                    } else {
                        // Any other key closes the popup and does its usual thing.
                        self.search = None;
                        cx.notify();
                        return self.on_key(event, window, cx);
                    }
                }
            }
            cx.notify();
            cx.stop_propagation();
            return;
        }
        // The context menu's shortcuts (Cut, Copy, Paste, Rename, Delete…).
        if let Some(run) = row.as_ref().and_then(|row| self.target(row, cx)).and_then(|t| crate::ui::file_menus::project_shortcut(&t, k)) {
            window.defer(cx, run);
            cx.stop_propagation();
            return;
        }
        let last = self.rows.len().saturating_sub(1);
        let to = match k.key.as_str() {
            "down" => Some(ix.map_or(0, |i| (i + 1).min(last))),
            "up" => Some(ix.map_or(0, |i| i.saturating_sub(1))),
            "home" => Some(0),
            "end" => Some(last),
            "pagedown" => Some(ix.map_or(0, |i| (i + 20).min(last))),
            "pageup" => Some(ix.map_or(0, |i| i.saturating_sub(20))),
            _ => None,
        };
        if let Some(to) = to.filter(|_| !self.rows.is_empty() && !m.alt && !m.control && !m.platform) {
            // Shift extends the selection from the anchor, as in IntelliJ.
            if m.shift { self.extend_to(to, cx) } else { self.select_row(to, cx) }
            cx.stop_propagation();
            return;
        }
        if m.secondary() && !m.alt && !m.shift && k.key == "a" {
            // Select All: every row shown.
            self.selection = self.rows.iter().map(|r| r.path.clone()).collect();
            cx.notify();
            cx.stop_propagation();
            return;
        }
        match k.key.as_str() {
            "right" => {
                let (Some(ix), Some(row)) = (ix, row) else { return };
                self.select_only(row.path.clone());
                if !row.leaf {
                    if self.expanded.contains(&row.path) {
                        if self.rows.get(ix + 1).is_some_and(|r| r.depth > row.depth) {
                            self.select_row(ix + 1, cx);
                        }
                    } else {
                        self.toggle(&row.path, cx);
                    }
                }
            }
            "left" => {
                let (Some(ix), Some(row)) = (ix, row) else { return };
                self.select_only(row.path.clone());
                if !row.leaf && self.expanded.contains(&row.path) {
                    self.toggle(&row.path, cx);
                } else if let Some(parent) = (0..ix).rev().find(|&i| self.rows[i].depth < row.depth) {
                    self.select_row(parent, cx);
                }
            }
            "enter" | "f4" => self.activate(row, cx),
            _ => {
                let Some(ch) = k.key_char.as_ref().filter(|c| !m.control && !m.alt && !m.platform && !c.trim().is_empty()) else { return };
                self.search = Some(ch.clone());
                self.jump_match(ix.unwrap_or(0), true, cx);
                cx.notify();
            }
        }
        cx.stop_propagation();
    }

    fn activate(&mut self, row: Option<Row>, cx: &mut Context<Self>) {
        match row {
            Some(row) if matches!(row.kind, RowKind::File | RowKind::Class) => self.open_row(&row, cx),
            Some(row) => self.toggle(&row.path, cx),
            None => {}
        }
    }

    // ---- Menus ---------------------------------------------------------

    fn options_menu(
        menu: gpui_kit::component::menu::PopupMenu,
        entity: Entity<Self>,
        window: &mut Window,
        cx: &mut Context<gpui_kit::component::menu::PopupMenu>,
    ) -> gpui_kit::component::menu::PopupMenu {
        let s = Settings::get(cx).project.clone();
        let toggle = |label: &'static str, on: bool, set: fn(&mut ProjectSettings, bool)| {
            PopupMenuItem::new(label).checked(on).on_click(move |_, _, cx| Settings::update(cx, |st| set(&mut st.project, !on)))
        };
        let sort = |label: &'static str, sort: ProjectSort, current: ProjectSort| {
            PopupMenuItem::new(label).checked(sort == current).on_click(move |_, _, cx| Settings::update(cx, |st| st.project.sort = sort))
        };
        let (s1, s2, s3) = (s.clone(), s.clone(), s.clone());
        let search_entity = entity.clone();
        menu.submenu("Behavior", window, cx, move |menu, _, _| {
            menu.item(toggle("Always Select Opened File", s1.autoscroll_from_source, |p, v| p.autoscroll_from_source = v))
                .item(toggle("Open Files with Single Click", s1.single_click, |p, v| p.single_click = v))
                .item(toggle("Enable Preview Tab", s1.preview_tab, |p, v| p.preview_tab = v))
        })
        .submenu("Appearance", window, cx, move |menu, _, _| {
            menu.item(toggle("Show Excluded Files", s2.show_excluded, |p, v| p.show_excluded = v))
                .item(toggle("Compact Middle Packages", s2.compact_middle, |p, v| p.compact_middle = v))
        })
        .submenu("Sort By", window, cx, move |menu, _, _| {
            menu.item(sort("Name", ProjectSort::Name, s3.sort))
                .item(sort("Type", ProjectSort::Type, s3.sort))
                .item(sort("Modification Time", ProjectSort::Modified, s3.sort))
                .separator()
                .item(toggle("Folders Always on Top", s3.folders_on_top, |p, v| p.folders_on_top = v))
        })
        .separator()
        .item(PopupMenuItem::new("Speed Search  (Ctrl+F or any symbol)").on_click(move |_, window, cx| {
            search_entity.update(cx, |this, cx| {
                this.search = Some(String::new());
                window.focus(&this.focus, cx);
                cx.notify();
            })
        }))
    }
}

struct WalkCtx<'a> {
    expanded: &'a HashSet<String>,
    settings: &'a ProjectSettings,
    root: Option<&'a Path>,
    /// Inside a library: compacted folders are packages ("androidx.collection").
    package_dots: bool,
}

/// The folders `list_files` leaves out of a folder without version control
/// (`git::roots::SKIP`), beside the files it does list, as `name/` paths.
fn skipped_folders(root: &Path, files: &[String]) -> Vec<String> {
    let mut dirs = std::collections::BTreeSet::from([""]);
    for file in files {
        dirs.extend(file.match_indices('/').map(|(i, _)| &file[..=i]));
    }
    let mut found = Vec::new();
    for dir in dirs {
        for name in crate::git::roots::SKIP.iter().filter(|n| **n != ".git") {
            if root.join(dir).join(name).is_dir() {
                found.push(format!("{dir}{name}/"));
            }
        }
    }
    found
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn mtime(root: Option<&Path>, path: &str) -> SystemTime {
    root.and_then(|r| std::fs::metadata(r.join(path)).ok()).and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH)
}

fn walk(dir: &Dir, prefix: &str, depth: usize, ctx: &WalkCtx, rows: &mut Vec<Row>) {
    // (row, child folder to descend into)
    let mut entries: Vec<(Row, Option<&Dir>)> = Vec::new();
    for (name, sub) in &dir.dirs {
        let (mut label, mut path, mut node) = (name.clone(), format!("{prefix}{name}"), sub);
        // Compact Middle Packages: single-child folder chains become one row ("src/main/java").
        if ctx.settings.compact_middle {
            while node.loaded && !node.excluded && node.files.is_empty() && node.dirs.len() == 1 {
                let (n, s) = node.dirs.iter().next().unwrap();
                label = format!("{label}{}{n}", if ctx.package_dots { "." } else { "/" });
                path = format!("{path}/{n}");
                node = s;
            }
        }
        let module = !ctx.package_dots && node.files.iter().any(|(f, _)| common::BUILD_FILES.contains(&f.as_str()));
        let android = module && node.files.iter().any(|(f, _)| f == "build.gradle" || f == "build.gradle.kts");
        entries.push((Row { module, android, ..Row::new(depth, label, path, RowKind::Dir, node.excluded) }, Some(node)));
    }
    for (f, excluded) in &dir.files {
        entries.push((Row::new(depth, f.clone(), format!("{prefix}{f}"), RowKind::File, *excluded), None));
    }
    let on_top = ctx.settings.folders_on_top;
    match ctx.settings.sort {
        ProjectSort::Name => entries.sort_by_cached_key(|(r, _)| (on_top && r.kind == RowKind::File, r.name.to_lowercase())),
        ProjectSort::Type => entries.sort_by_cached_key(|(r, _)| {
            let ext = if r.kind == RowKind::File { extension(&r.name) } else { String::new() };
            (on_top && r.kind == RowKind::File, ext, r.name.to_lowercase())
        }),
        ProjectSort::Modified => entries.sort_by_cached_key(|(r, _)| {
            (on_top && r.kind == RowKind::File, std::cmp::Reverse(mtime(ctx.root, &r.path)), r.name.to_lowercase())
        }),
    }
    for (row, node) in entries {
        let open = node.is_some() && ctx.expanded.contains(&row.path);
        let child_prefix = format!("{}/", row.path);
        rows.push(row);
        if let (true, Some(node)) = (open, node) {
            walk(node, &child_prefix, depth + 1, ctx, rows);
        }
    }
}

/// IntelliJ's "Non-Project Files" color, behind everything inside a library.
fn library_background(dark: bool) -> Hsla {
    if dark { gpui_kit::rgb(0x36352c).into() } else { gpui_kit::rgb(0xfff9eb).into() }
}

/// One of our own icons ("junction/<name>.svg"), drawn in one color.
fn own_svg(name: &'static str, color: Hsla) -> gpui_kit::Svg {
    gpui_kit::svg().absolute().top_0().left_0().size(px(14.)).path(name).text_color(color)
}

/// Icons stacked in one 14px box, each layer in its own color.
fn layered(layers: Vec<(&'static str, Hsla)>) -> gpui_kit::AnyElement {
    div().relative().size(px(14.)).flex_shrink_0().children(layers.into_iter().map(|(name, color)| own_svg(name, color))).into_any_element()
}

/// Colors for the few icons Android Studio's set doesn't carry.
struct IconColors {
    gray: Hsla,
    blue: Hsla,
    android: Hsla,
}

fn icon_colors(palette: &crate::theme::Palette) -> IconColors {
    let c = |light: u32, dark: u32| -> Hsla { gpui_kit::rgb(if palette.dark { dark } else { light }).into() };
    IconColors { gray: c(0x6c707e, 0xced0d6), blue: c(0x3574f0, 0x548af7), android: c(0x3ddc84, 0x3ddc84) }
}

/// One of Android Studio's icons, at its 16px.
fn as_icon(icon: AsIcon) -> gpui_kit::AnyElement {
    Icon::from(icon).size(px(16.)).into_any_element()
}

/// A row's icon: Android Studio's own, for module folders, excluded folders,
/// file types, and the libraries, archives and classes of External Libraries.
fn row_icon(row: &Row, palette: &crate::theme::Palette) -> gpui_kit::AnyElement {
    let k = icon_colors(palette);
    match row.view {
        Some(ViewKind::Sources) => return as_icon(icons::SOURCE_ROOT),
        Some(ViewKind::Res) => return as_icon(icons::RESOURCES_ROOT),
        Some(ViewKind::Package) => return as_icon(icons::PACKAGE),
        Some(ViewKind::Scripts) => return as_icon(icons::GRADLE),
        _ => {}
    }
    match row.kind {
        RowKind::Root => as_icon(icons::MODULE),
        RowKind::Dir if row.excluded => as_icon(icons::EXCLUDE_ROOT),
        RowKind::Dir if row.module && row.android => as_icon(icons::MODULE_ANDROID),
        RowKind::Dir if row.module => as_icon(icons::MODULE),
        RowKind::Dir => as_icon(icons::FOLDER),
        // The Android view's source files shown as their class.
        RowKind::File if row.class.is_some() => {
            let (kind, kotlin) = row.class.unwrap();
            as_icon(class_icon(kind, kotlin))
        }
        RowKind::File => file_type_icon(&row.name, palette),
        RowKind::Libraries => as_icon(icons::LIBRARY),
        RowKind::Library if row.group == "Android SDK" => layered(vec![("junction/android.svg", k.android)]),
        RowKind::Library if row.group == "JDK" => as_icon(icons::JDK),
        RowKind::Library => as_icon(icons::LIBRARY_FOLDER),
        RowKind::LibraryRoot => as_icon(icons::FILE_ARCHIVE),
        RowKind::Class => {
            let (kind, kotlin) = row.class.unwrap_or((ClassIcon::Class, false));
            as_icon(class_icon(kind, kotlin))
        }
    }
}

/// A file's icon by its type, as Android Studio draws it.
fn file_type_icon(name: &str, palette: &crate::theme::Palette) -> gpui_kit::AnyElement {
    let k = icon_colors(palette);
    let lower = name.to_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    let icon = match ext {
        _ if lower.ends_with(".gradle.kts") => icons::GRADLE_KOTLIN,
        "gradle" => icons::GRADLE,
        "kt" => icons::KOTLIN,
        "kts" => icons::KOTLIN_SCRIPT,
        "java" => icons::CLASS,
        "md" | "markdown" => return layered(vec![("junction/markdown.svg", k.blue)]),
        "properties" => icons::FILE_PROPERTIES,
        "conf" | "cfg" | "ini" | "toml" => icons::FILE_CONFIG,
        "editorconfig" => icons::FILE_EDITOR_CONFIG,
        _ if lower.starts_with(".gitignore") || lower == ".gitattributes" || lower.ends_with("ignore") => icons::FILE_IGNORED,
        "sh" | "bash" | "zsh" | "command" => icons::FILE_SHELL,
        _ if lower == "gradlew" => icons::FILE_SHELL,
        "xml" | "svg" => icons::FILE_XML,
        "html" | "htm" => icons::FILE_HTML,
        "css" | "scss" => icons::FILE_CSS,
        "js" | "mjs" | "ts" | "tsx" | "jsx" => icons::FILE_JAVASCRIPT,
        "json" => icons::FILE_JSON,
        "yaml" | "yml" => icons::FILE_YAML,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" => icons::FILE_IMAGE,
        "zip" | "jar" | "aar" | "tar" | "gz" | "7z" => icons::FILE_ARCHIVE,
        "patch" | "diff" => icons::FILE_PATCH,
        "mf" => icons::FILE_MANIFEST,
        "so" | "dll" | "exe" | "bin" | "class" | "dex" => icons::FILE_BINARY,
        "txt" | "pro" | "bat" | "cmd" | "log" | "" => icons::FILE_TEXT,
        // Languages Android Studio draws with plugin icons we don't have.
        _ => return div().size(px(16.)).flex_shrink_0().flex().items_center().justify_center()
            .child(Icon::new(common::file_icon(name)).size(px(14.)).text_color(k.gray)).into_any_element(),
    };
    as_icon(icon)
}

pub(crate) fn class_kind(symbol: &Symbol) -> ClassIcon {
    class_kind_of(symbol.kind, symbol.detail.as_deref())
}

/// A type's flavor from its kind and the index's tag for it.
pub(crate) fn class_kind_of(kind: SymbolKind, detail: Option<&str>) -> ClassIcon {
    match (kind, detail) {
        (_, Some("annotation")) => ClassIcon::Annotation,
        (_, Some("object")) => ClassIcon::Object,
        (_, Some("abstract")) => ClassIcon::Abstract,
        (SymbolKind::Interface | SymbolKind::Protocol | SymbolKind::Trait, _) => ClassIcon::Interface,
        (SymbolKind::Enum, _) => ClassIcon::Enum,
        _ => ClassIcon::Class,
    }
}

/// A type's icon as the Project view draws it.
pub fn type_icon(symbol: &Symbol, kotlin: bool) -> AsIcon {
    if symbol.detail.as_deref() == Some(crate::index::anonymous::DETAIL) {
        return match kotlin {
            false => icons::CLASS_ANONYMOUS,
            true if crate::index::anonymous::names_one(&symbol.name) => icons::OBJECT_KOTLIN,
            true => icons::ENUM_KOTLIN,
        };
    }
    class_icon(class_kind(symbol), kotlin)
}

/// Android Studio's class icons; Kotlin's carry its mark.
pub(crate) fn class_icon(kind: ClassIcon, kotlin: bool) -> AsIcon {
    match (kind, kotlin) {
        (ClassIcon::Class, false) => icons::CLASS,
        (ClassIcon::Class, true) => icons::CLASS_KOTLIN,
        (ClassIcon::Abstract, false) => icons::CLASS_ABSTRACT,
        (ClassIcon::Abstract, true) => icons::CLASS_ABSTRACT_KOTLIN,
        (ClassIcon::Interface, false) => icons::INTERFACE,
        (ClassIcon::Interface, true) => icons::INTERFACE_KOTLIN,
        (ClassIcon::Enum, false) => icons::ENUM,
        (ClassIcon::Enum, true) => icons::ENUM_KOTLIN,
        (ClassIcon::Annotation, false) => icons::ANNOTATION,
        (ClassIcon::Annotation, true) => icons::ANNOTATION_KOTLIN,
        (ClassIcon::Object, _) => icons::OBJECT_KOTLIN,
        (ClassIcon::Facade, _) => icons::KOTLIN,
    }
}

/// Android Studio's brown for files Git ignores.
fn excluded_color(dark: bool) -> Hsla {
    if dark { gpui_kit::rgb(0xc59a5c).into() } else { gpui_kit::rgb(0x9a5b00).into() }
}

impl Render for ProjectView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let rows = self.rows.clone();
        let selection = self.selection.clone();
        // What dragging a selected row carries: the selection (minus the root and classes).
        let drag_paths: Rc<Vec<String>> = Rc::new(
            self.selected_rows().into_iter().filter(|r| Self::has_actions(r) && !matches!(r.kind, RowKind::Root | RowKind::Class)).map(|r| r.path).collect(),
        );
        let expanded = self.expanded.clone();
        let status = self.status.clone();
        let changed_dirs = self.changed_dirs.clone();
        let search = self.search.clone().filter(|s| !s.is_empty());
        let root_path: SharedString = self.root(cx).map(|r| r.display().to_string()).unwrap_or_default().into();
        let entity = cx.entity();
        let list = uniform_list(
            "project-files",
            rows.len(),
            cx.processor(move |_, range: Range<usize>, _, cx| {
                let palette = cx.palette().clone();
                range
                    .map(|ix| {
                        let row = &rows[ix];
                        let is_dir = !row.leaf;
                        // Libraries and excluded folders sit on IntelliJ's yellow.
                        let yellow = row.library || (row.excluded && row.kind == RowKind::Dir);
                        let is_selected = selection.contains(&row.path);
                        let open = expanded.contains(&row.path);
                        let color = if row.excluded {
                            Some(excluded_color(palette.dark))
                        } else if row.kind == RowKind::File {
                            status.get(&row.path).map(|k| common::status_color(*k, &palette))
                        } else if row.kind == RowKind::Dir && changed_dirs.contains(&row.path) {
                            Some(palette.status_modified)
                        } else {
                            None
                        };
                        let hit = search.as_deref().filter(|q| crate::index::nav::fuzzy_score(q, &row.name).is_some());
                        let name_el = match hit {
                            Some(q) => {
                                let lower = row.name.to_lowercase();
                                let ranges: Vec<Range<usize>> = lower.find(&q.to_lowercase()).map(|s| vec![s..s + q.len()]).unwrap_or_else(|| vec![0..row.name.len()]);
                                div().child(crate::ui::find_popup::highlighted(&row.name, &ranges, &palette)).into_any_element()
                            }
                            None => div().child(row.name.clone()).into_any_element(),
                        };
                        h_flex()
                            .id(ix)
                            .w_full()
                            .h(px(row_height()))
                            .pl(px(8. + row.depth as f32 * 16.))
                            .gap_1()
                            .text_sm()
                            .cursor_pointer()
                            .whitespace_nowrap()
                            .when(yellow, |el| el.bg(library_background(palette.dark)))
                            .when(is_selected, |el| el.bg(palette.selection))
                            .hover(|el| el.bg(palette.hover))
                            .child(
                                div()
                                    .id(("chevron", ix))
                                    .w(px(14.))
                                    .flex_shrink_0()
                                    .when(is_dir, |el| el.child(Icon::from(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }).size(px(16.))))
                                    // The arrow folds on a single click; the row itself needs a double click.
                                    .when(is_dir, |el| {
                                        let path = row.path.clone();
                                        el.on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(
                                            move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.chevron_click(&path, window, cx);
                                            },
                                        ))
                                    }),
                            )
                            .child(row_icon(row, &palette))
                            .child(div().when_some(color, |el, c| el.text_color(c)).when(row.kind == RowKind::Root, |el| el.font_weight(gpui_kit::FontWeight::SEMIBOLD)).child(name_el))
                            .when_some(row.note.clone(), |el, note| el.child(div().ml_1().overflow_hidden().text_ellipsis().text_color(palette.text_secondary).child(note)))
                            .when(row.kind == RowKind::Root, |el| {
                                el.child(div().ml_1().overflow_hidden().text_ellipsis().text_xs().text_color(palette.text_secondary).child(root_path.clone()))
                            })
                            .on_click(cx.listener(move |this, e: &gpui_kit::ClickEvent, window, cx| this.click(ix, e.click_count(), e.modifiers(), window, cx)))
                            .on_mouse_down(gpui_kit::MouseButton::Right, {
                                let path = row.path.clone();
                                cx.listener(move |this, _, window, cx| this.right_click(&path, window, cx))
                            })
                            // Drag the selection (or this row) onto a folder: Move, or Copy with Ctrl.
                            .when(ProjectView::has_actions(row) && row.kind != RowKind::Root && row.kind != RowKind::Class, |el| {
                                let drag = ProjectDrag {
                                    paths: if is_selected { drag_paths.to_vec() } else { vec![row.path.clone()] },
                                    label: if is_selected && drag_paths.len() > 1 { format!("{} items", drag_paths.len()) } else { row.name.clone() },
                                };
                                el.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                            })
                            .when(ProjectView::has_actions(row) && matches!(row.kind, RowKind::Dir | RowKind::Root), |el| {
                                let (drop_row, drop_bg) = (row.clone(), palette.selection);
                                el.drag_over::<ProjectDrag>(move |el, _, _, _| el.bg(drop_bg))
                                    .on_drop(cx.listener(move |this, drag: &ProjectDrag, window, cx| this.drop_on(&drop_row, drag, window, cx)))
                            })
                            .context_menu({
                                // Built when the menu opens: a folder's target lists
                                // every file under it, too costly for each row drawn.
                                let (view, row) = (cx.entity().downgrade(), row.clone());
                                move |m, window, cx| match view.upgrade().and_then(|view| view.read(cx).target(&row, cx)) {
                                    Some(target) => crate::ui::file_menus::project_menu(m, target, window, cx),
                                    None => m,
                                }
                            })
                            .into_any_element()
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let mode = self.mode;
        let mode_entity = entity.clone();
        let new_entity = entity.clone();
        let options_entity = entity.clone();
        let current = self.current_file.is_some();
        v_flex()
            .size_full()
            .bg(palette.panel)
            .key_context("ProjectView")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                h_flex()
                    .h(px(crate::ui::common::header_height()))
                    .px_1()
                    .gap_0p5()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(
                        Button::new("project-mode")
                            .ghost()
                            .xsmall()
                            .label(mode.label())
                            .icon(icons::CHEVRON_DOWN)
                            .dropdown_menu(move |mut menu, _, _| {
                                for m in ProjectMode::ALL {
                                    let entity = mode_entity.clone();
                                    menu = menu.item(PopupMenuItem::new(m.label()).checked(m == mode).on_click(move |_, _, cx| {
                                        entity.update(cx, |this, cx| {
                                            if matches!(m, ProjectMode::Android | ProjectMode::Project) {
                                                Settings::update(cx, |s| s.project_view = m.label().to_owned());
                                            }
                                            this.set_mode(m, cx)
                                        })
                                    }));
                                }
                                menu
                            }),
                    )
                    .child(div().flex_1())
                    .child(tool_button("project-new", icons::ADD, "New").dropdown_menu(move |menu, _, cx| match new_entity.read(cx).new_target(cx) {
                        Some(target) => crate::ui::file_menus::new_menu(menu, &target),
                        None => menu,
                    }))
                    .child(
                        tool_button("project-locate", icons::LOCATE, "Select Opened File")
                            .disabled(!current)
                            .on_click(cx.listener(|this, _, window, cx| this.select_opened_file(window, cx))),
                    )
                    .child(tool_button("project-expand", icons::EXPAND_ALL, "Expand All").on_click(cx.listener(|this, _, _, cx| this.expand_all(cx))))
                    .child(tool_button("project-collapse", icons::COLLAPSE_ALL, "Collapse All").on_click(cx.listener(|this, _, _, cx| this.collapse_all(cx))))
                    .child(
                        tool_button("project-options", icons::MORE_VERTICAL, "Options")
                            .dropdown_menu(move |menu, window, cx| Self::options_menu(menu, options_entity.clone(), window, cx)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .when_some(self.new_popup.as_ref(), |el, (menu, at, _)| {
                        el.child(deferred(anchored().position(*at).snap_to_window_with_margin(px(8.)).child(menu.clone())).with_priority(1))
                    })
                    .when_some(self.search.clone(), |el, q| {
                        let found = q.is_empty() || self.rows.iter().any(|r| self.matches(r));
                        el.child(
                            h_flex()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(24.))
                                .px_2()
                                .gap_1()
                                .text_sm()
                                .bg(Hsla { a: 1.0, ..palette.panel })
                                .border_b_1()
                                .border_color(palette.border)
                                .shadow_sm()
                                .child(common::icon(icons::SEARCH).text_color(palette.text_secondary))
                                .child(div().text_color(if found { palette.text } else { palette.status_unversioned }).child(if q.is_empty() { "Search for:".to_owned() } else { q })),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod skipped_tests {
    use super::skipped_folders;

    #[test]
    fn finds_the_build_folders_beside_listed_files() {
        let dir = std::env::temp_dir().join(format!("junction-skipped-{}", std::process::id()));
        for folder in ["build", ".git", "app/build", "app/src"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        assert_eq!(skipped_folders(&dir, &["app/src/A.kt".to_owned()]), ["build/", "app/build/"]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
