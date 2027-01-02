//! The file editor: a working-tree file (editable, saved with Ctrl+S) or a
//! file at a revision (read-only), with syntax highlighting and IntelliJ's
//! change markers against HEAD. Its context menu carries the editor's Git
//! actions: Show History for Selection, Annotate, Show Current Revision,
//! Rollback Lines.

mod breakpoints;
mod coverage;
mod disk_conflict;
pub(crate) mod editing;
mod fixes;
pub(crate) use fixes::apply_text_edits;
mod generate;
mod templates;
pub use breakpoints::RunToCursor;
mod previews;
mod resource_folds;
mod vector_preview;
mod merged_manifest;
mod parameter_info;
mod import_hint;
mod folds;
mod quick_doc;
mod show_usages;
mod implementations;
mod quick_definition;
mod refactor_this;
pub(crate) use show_usages::LABEL as SHOW_USAGES_LABEL;
mod in_place;
pub(crate) mod postfix;
pub(crate) mod overrides;
mod problems;
mod test_marks;
mod caret_usages;
mod deprecated;
mod unused;
mod reference_colors;
mod todo_marks;
mod usages_in_file;
pub use usages_in_file::FindUsagesInFile;
pub(crate) mod goto_error;
mod hover_fix;
pub(crate) mod method_nav;
pub(crate) mod custom_folding;
mod rename_in_place;
pub(crate) mod brace_match;
pub(crate) mod scrolling;
mod double_modifier;
pub(crate) mod context_info;
pub(crate) mod type_info;
mod sticky_lines;
mod error_stripe;
mod stripe_lens;
mod inspection_popup;
pub mod documents;

use std::cell::RefCell;
use crate::domain::line_edit;
use crate::ui::as_icons as icons;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::{
    h_flex,
    input::{
        Copy, Cut, DefinitionProvider, DiagnosticActions, DiagnosticEntry, Editor, EditorState, HoverProvider, HoverSettings, InputEvent, Paste, Rope, RopeExt as _,
        ShowDocumentHandler,
    },
    native_menu::NativeMenu,
    v_flex,
};
use gpui_kit::{
    AppContext as _, Bounds, Context, DispatchPhase, Entity, EventEmitter, InteractiveElement as _, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, actions, anchored, canvas, deferred, div, fill, point, prelude::FluentBuilder as _, px, size,
};

use crate::git::Repository;
use crate::index::nav::{self, Target};
use crate::index::service::CodeIndex;
use crate::git::diff::{self, Hunk};
use crate::theme::ActivePalette as _;
use crate::ui::annotation_gutter::{Annotation, AnnotationAction};
use crate::ui::common::{self, tool_button};
use crate::ui::diff_view::DiffSource;

actions!(
    file_editor,
    [
        SaveFile,
        ShowSelectionHistory,
        ShowLocalSelectionHistory,
        AnnotateFile,
        ShowFileHistory,
        ShowCurrentRevision,
        RollbackLines,
        ShowFileDiff,
        OpenOnHosting,
        CreateGist,
        GotoDeclaration,
        FindUsages,
        RenameElement,
        MoveElement,
        CopyElement,
        OptimizeImports,
        ReformatCode,
        ReformatFile,
        RearrangeCode,
        ParameterInfo,
        QuickDocumentation,
        ShowUsages,
        GotoImplementation,
        GotoSuperMethod,
        GotoRelated,
        GotoTypeDeclaration,
        GotoTest,
        QuickDefinition,
        HighlightUsagesInFile,
        IntroduceVariable,
        IntroduceConstant,
        IntroduceField,
        ExtractMethod,
        IntroduceParameter,
        ChangeSignature,
        RefactorThis,
        CallHierarchy,
        TypeHierarchy,
        MethodHierarchy,
        SurroundWith,
        SurroundWithLiveTemplate,
        Generate,
        FindNext,
        FindPrevious,
        CloseChangePopup,
        NextChange,
        PreviousChange,
        OpenFind,
        OpenReplace,
        CompareWithClipboard,
        DeleteLine,
        CloseFindBar,
        ToggleLineNumbers,
        ToggleBookmark,
        ToggleBookmarkWithMnemonic,
        ToggleSoftWrap,
        ToggleGutterIcons,
        ToggleIndentGuides,
        ToggleStickyLines,
        ToggleWhitespaces,
        ConfigureSoftWraps,
        ConfigureGutterIcons,
        CopyAbsolutePath,
        CopyPathReference,
        TriggerCompletion,
        RevealInFiles,
        OpenInTerminal,
        OpenInAssociatedApplication
    ]
);

const CONTEXT: &str = "FileEditor";
const POPUP_CONTEXT: &str = "ChangePopup";
/// The change marker strip: its width, and the gap to the text.
const MARKER_WIDTH: f32 = 3.;
const MARKER_GAP: f32 = 4.;
/// IntelliJ's gutter icons are 14px, one per 16px slot.
const GUTTER_ICON: f32 = 14.;
const GUTTER_ICON_SLOT: f32 = 16.;
/// Space between the line numbers and the icons.
const GUTTER_ICON_GAP: f32 = 4.;

pub fn init(cx: &mut gpui_kit::App) {
    register_grammars();
    fixes::init(cx);
    overrides::init(cx);
    test_marks::init(cx);
    breakpoints::init(cx);
    editing::init(cx);
    cx.bind_keys(goto_error::bindings(CONTEXT));
    cx.bind_keys(hover_fix::bindings(CONTEXT));
    cx.bind_keys(method_nav::bindings(CONTEXT));
    cx.bind_keys(custom_folding::bindings(CONTEXT));
    cx.bind_keys(brace_match::bindings(CONTEXT));
    cx.bind_keys(scrolling::bindings(CONTEXT));
    cx.bind_keys(context_info::bindings(CONTEXT));
    cx.bind_keys(type_info::bindings(CONTEXT));
    cx.bind_keys([
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" }, SaveFile, Some(CONTEXT)),
        KeyBinding::new("secondary-alt-z", RollbackLines, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-b" } else { "ctrl-b" }, GotoDeclaration, Some(CONTEXT)),
        // Next / Previous Change: Ctrl+Alt+Shift+Down / Up (⌃⌥⇧↓ / ↑ on macOS).
        KeyBinding::new("ctrl-alt-shift-down", NextChange, Some(CONTEXT)),
        KeyBinding::new("ctrl-alt-shift-up", PreviousChange, Some(CONTEXT)),
        KeyBinding::new("alt-f7", FindUsages, Some(CONTEXT)),
        KeyBinding::new("shift-f6", RenameElement, Some(CONTEXT)),
        KeyBinding::new("f5", CopyElement, Some(CONTEXT)),
        KeyBinding::new("f6", MoveElement, Some(CONTEXT)),
        KeyBinding::new("ctrl-alt-o", OptimizeImports, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-l" } else { "ctrl-alt-l" }, ReformatCode, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-shift-l" } else { "ctrl-alt-shift-l" }, ReformatFile, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-p" } else { "ctrl-p" }, ParameterInfo, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "f1" } else { "ctrl-q" }, QuickDocumentation, Some(CONTEXT)),
        KeyBinding::new(show_usages::KEYSTROKE, ShowUsages, Some(CONTEXT)),
        KeyBinding::new("secondary-alt-b", GotoImplementation, Some(CONTEXT)),
        KeyBinding::new("secondary-u", GotoSuperMethod, Some(CONTEXT)),
        KeyBinding::new("secondary-shift-b", GotoTypeDeclaration, Some(CONTEXT)),
        KeyBinding::new("secondary-shift-t", GotoTest, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-ctrl-up" } else { "ctrl-alt-home" }, GotoRelated, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-y" } else { "ctrl-shift-i" }, QuickDefinition, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-shift-f7" } else { "ctrl-shift-f7" }, HighlightUsagesInFile, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-f7" } else { "ctrl-f7" }, FindUsagesInFile, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-v" } else { "ctrl-alt-v" }, IntroduceVariable, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-c" } else { "ctrl-alt-c" }, IntroduceConstant, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-f" } else { "ctrl-alt-f" }, IntroduceField, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-m" } else { "ctrl-alt-m" }, ExtractMethod, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-p" } else { "ctrl-alt-p" }, IntroduceParameter, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-f6" } else { "ctrl-f6" }, ChangeSignature, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "ctrl-t" } else { "ctrl-alt-shift-t" }, RefactorThis, Some(CONTEXT)),
        KeyBinding::new("ctrl-alt-h", CallHierarchy, Some(CONTEXT)),
        KeyBinding::new("ctrl-h", TypeHierarchy, Some(CONTEXT)),
        // Over the input's own Ctrl+H (Replace, which is Ctrl+R here).
        KeyBinding::new("ctrl-h", TypeHierarchy, Some("FileEditor > Input")),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-shift-h" } else { "ctrl-shift-h" }, MethodHierarchy, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-t" } else { "ctrl-alt-t" }, SurroundWith, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-j" } else { "ctrl-alt-j" }, SurroundWithLiveTemplate, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-n" } else { "alt-insert" }, Generate, Some(CONTEXT)),
        // Bookmarks: F11, Ctrl+F11 (F3 / ⌥F3 in the macOS keymap).
        KeyBinding::new(if cfg!(target_os = "macos") { "f3" } else { "f11" }, ToggleBookmark, Some(CONTEXT)),
        KeyBinding::new(if cfg!(target_os = "macos") { "alt-f3" } else { "ctrl-f11" }, ToggleBookmarkWithMnemonic, Some(CONTEXT)),
        // Basic completion: Ctrl+Space (⌃Space).
        KeyBinding::new("ctrl-space", TriggerCompletion, Some("FileEditor > Input")),
        // Copy Absolute Path: Ctrl+Shift+C (⇧⌘C).
        KeyBinding::new("secondary-shift-c", CopyAbsolutePath, Some(CONTEXT)),
        // IntelliJ: Ctrl+R replaces (Ctrl+F finds, from the editor itself), F3 / Shift+F3 step.
        KeyBinding::new("secondary-f", OpenFind, Some(CONTEXT)),
        KeyBinding::new("secondary-r", OpenReplace, Some(CONTEXT)),
        // Over the text field's own Ctrl+F / Ctrl+H panel.
        KeyBinding::new("secondary-f", OpenFind, Some("FileEditor > Input")),
        KeyBinding::new("secondary-r", OpenReplace, Some("FileEditor > Input")),
        KeyBinding::new("f3", FindNext, Some(CONTEXT)),
        KeyBinding::new("shift-f3", FindPrevious, Some(CONTEXT)),
        KeyBinding::new("escape", CloseChangePopup, Some(POPUP_CONTEXT)),
        // Esc in the text closes the find bar too, once the text field has
        // passed on it (no menu, extra cursors or completion to dismiss).
        KeyBinding::new("escape", CloseFindBar, Some(CONTEXT)),
        // IntelliJ: Next / Previous Occurrence of the Find window's results.
        KeyBinding::new("secondary-alt-down", crate::ui::workspace::NextOccurrence, Some("FileEditor > Input")),
        KeyBinding::new("secondary-alt-up", crate::ui::workspace::PreviousOccurrence, Some("FileEditor > Input")),
        // IntelliJ's keymap: Ctrl+Shift+Z redoes, Ctrl+Y deletes the line
        // (over the text field's Windows-style Ctrl+Y redo).
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-shift-z", gpui_kit::component::input::Redo, Some("FileEditor > Input")),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-y", DeleteLine, Some("FileEditor > Input")),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-backspace", DeleteLine, Some("FileEditor > Input")),
    ]);
}

pub enum FileEditorEvent {
    Annotate { path: String, revision: Option<String> },
    ShowHistory(String),
    SelectionHistory { path: String, lines: (usize, usize) },
    /// Local History › Show History for Selection: 1-based lines, inclusive.
    LocalSelectionHistory { path: String, lines: (usize, usize) },
    SelectCommit(String),
    OpenDiff(DiffSource),
    FilesChanged,
    CreateGist { name: String, content: String },
    /// Go to Declaration found these (one jumps, several ask in a popup at
    /// `at`: the mouse for Ctrl+click, the caret for Ctrl+B).
    Navigate { targets: Vec<crate::index::nav::Target>, at: Option<Point<Pixels>> },
    /// The caret jumped within the file from here (0-based line, UTF-16
    /// column): the place goes into the navigation history.
    JumpedFrom { line: u32, col: u32 },
    /// Go to Declaration found nothing for the identifier at this offset
    /// (on a declaration itself, IntelliJ shows its usages instead).
    NoDeclaration { text: String, offset: usize, at: Option<Point<Pixels>>, declaration: bool },
    /// Run or Debug a file's `main` (its gutter icon).
    RunMain { path: String, class: String, debug: bool },
    /// A gutter implementation marker: its targets, chosen in a popup at `at`.
    ChooseTargets { title: String, targets: Vec<crate::index::nav::Target>, at: Point<Pixels> },
    /// Go to Test from a class: its tests in a popup at `at`, with Create
    /// New Test… last.
    ChooseTests { title: String, targets: Vec<crate::index::nav::Target>, at: Point<Pixels> },
    /// Find Usages of the identifier at a byte offset of this text.
    FindUsages { text: String, offset: usize },
    /// Alt+Enter › Replace usages of … in whole project.
    ReplaceEverywhere { first: Box<crate::index::replace_with::Replace> },
    /// Show Usages (Ctrl+Alt+F7): the same usages in a popup at `at`.
    ShowUsages { text: String, offset: usize, at: Option<Point<Pixels>> },
    /// Refactor › Rename (Shift+F6) of the identifier at this offset; in
    /// the editor when it can be, unless `dialog`.
    Rename { text: String, offset: usize, dialog: bool },
    /// Refactor › Copy (F5) of the file.
    Copy,
    /// Refactor › Move (F6) at this offset.
    Move { text: String, offset: usize },
    /// A rename in the editor finished: the name's uses in other files
    /// follow (`MemberInplaceRenamer`).
    RenamedInPlace { old: String, new: String, before: String },
    /// Undo (Ctrl+Z) right after a rename in the editor that reached other
    /// files: the whole rename is undone (IntelliJ's global undo).
    UndoRename,
    /// Redo (Ctrl+Shift+Z) right after that undo: the whole rename again.
    RedoRename,
    /// A refactoring's preview in the Find tool window (Safe Delete's
    /// usages in comments and strings): Do Refactor runs `run`.
    PreviewRefactoring { word: String, header: String, occurrences: Vec<crate::domain::rename::Occurrence>, run: std::rc::Rc<dyn Fn(Vec<crate::domain::rename::Occurrence>, &mut Window, &mut gpui_kit::App)> },
    /// Results to list in the Find tool window (Quick Definition's Open
    /// in Find Tool Window), in a tab of this title.
    ShowItems { title: String, items: Vec<crate::ui::find_view::FoundItem> },
    /// Copy Path/Reference…: the Copy popup for this file.
    CopyPathReference,
    /// Saved: re-index this file.
    Saved(String),
    /// Other files written (a language server's code action): reload them.
    FilesWritten(Vec<String>),
    /// Files a language server's code action renamed (from, to): their
    /// tabs follow them.
    FilesMoved(Vec<(String, String)>),
    /// The text was edited (a preview tab becomes a normal one).
    Edited,
    /// The text changed, saved or not: the same file in the other split
    /// follows it.
    TextChanged,
    /// The file is gone from disk (a checkout, say) and had no unsaved edits.
    Deleted,
    /// Call Hierarchy (Ctrl+Alt+H) of the function at this offset.
    CallHierarchy { text: String, offset: usize },
    /// Type Hierarchy (Ctrl+H) of the type at this offset.
    TypeHierarchy { text: String, offset: usize },
    /// Method Hierarchy (Ctrl+Shift+H) of the method at this offset.
    MethodHierarchy { text: String, offset: usize },
    /// The strings banner's Open editor: the Translations Editor of this
    /// values file's res folder.
    OpenTranslations(String),
}

impl EventEmitter<FileEditorEvent> for FileEditor {}

/// A refactoring preview's row: the place at byte `at` of a file's text.
fn preview_row(path: &str, text: &str, at: usize) -> crate::domain::rename::Occurrence {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = text[..at].matches('\n').count() as u32;
    let col = text[start..at].encode_utf16().count() as u32;
    let row = text[start..].split('\n').next().unwrap_or_default().trim().to_owned();
    crate::domain::rename::Occurrence { path: path.to_owned(), line, col, text: row, code: true, other: None }
}

/// Highlighting the toolkit lacks or Android Studio colors differently:
/// C, C++, ObjC, Java and Rust built-in types are keywords; C++'s and TSX's
/// queries are only additions to C's and TypeScript's; Swift has none; Dart,
/// ObjC, XML, Groovy (Gradle), .properties and V aren't built in; CMake,
/// proto and C# come without queries. Ours (Groovy, proto, V) are in
/// assets/highlights.
pub(crate) fn register_grammars() {
    use gpui_kit::component::highlighter::{LanguageConfig, LanguageRegistry};
    let registry = LanguageRegistry::singleton();
    for (name, language, highlights) in grammars() {
        // Rust's macro bodies are Rust again.
        let (injection_languages, injections) = match name {
            "rust" => (vec!["rust".into()], include_str!("../../vendor/gpui-component/src/highlighter/languages/rust/injections.scm")),
            _ => (Vec::new(), ""),
        };
        registry.register(name, &LanguageConfig::new(name, language, injection_languages, &highlights, injections, ""));
    }
    use crate::index::kotlin_syntax::{colors, file_colors, script_colors};
    registry.register_token_colors("java", crate::index::java_syntax::colors);
    registry.register_token_colors("kotlin", colors);
    registry.register_token_colors("kt", file_colors);
    registry.register_token_colors("kts", script_colors);
    for name in ["kotlin", "kt", "kts"] {
        registry.register_parse_mask(name, crate::index::symbols::kotlin_unreadable);
    }
}

/// Android Studio colors built-in types (`int`, `i32`) as keywords; the
/// first pattern matching a node wins, so these go first.
const C_BUILTINS: &str = "(primitive_type) @keyword\n(sized_type_specifier) @keyword\n";

fn grammars() -> Vec<(&'static str, tree_sitter::Language, String)> {
    vec![
        ("c", tree_sitter_c::LANGUAGE.into(), format!("{C_BUILTINS}{}", tree_sitter_c::HIGHLIGHT_QUERY)),
        ("cpp", tree_sitter_cpp::LANGUAGE.into(), format!("{C_BUILTINS}{}\n{}", tree_sitter_cpp::HIGHLIGHT_QUERY, tree_sitter_c::HIGHLIGHT_QUERY)),
        (
            "java",
            tree_sitter_java::LANGUAGE.into(),
            format!("[(integral_type) (floating_point_type) (boolean_type) (void_type)] @keyword\n{}", tree_sitter_java::HIGHLIGHTS_QUERY),
        ),
        (
            "rust",
            tree_sitter_rust::LANGUAGE.into(),
            format!("(primitive_type) @keyword\n[(integer_literal) (float_literal)] @number\n{}", include_str!("../../vendor/gpui-component/src/highlighter/languages/rust/highlights.scm")),
        ),
        ("swift", tree_sitter_swift::LANGUAGE.into(), tree_sitter_swift::HIGHLIGHTS_QUERY.to_owned()),
        ("dart", tree_sitter_dart::LANGUAGE.into(), tree_sitter_dart::HIGHLIGHTS_QUERY.to_owned()),
        // TSX's query is only TypeScript's additions, like C++'s.
        (
            "tsx",
            tree_sitter_typescript::LANGUAGE_TSX.into(),
            format!("{}\n{}\n{}", tree_sitter_typescript::HIGHLIGHTS_QUERY, tree_sitter_javascript::JSX_HIGHLIGHT_QUERY, tree_sitter_javascript::HIGHLIGHT_QUERY),
        ),
        ("objc", tree_sitter_objc::LANGUAGE.into(), format!("{C_BUILTINS}{}\n{}", tree_sitter_objc::HIGHLIGHTS_QUERY, tree_sitter_c::HIGHLIGHT_QUERY)),
        ("xml", tree_sitter_xml::LANGUAGE_XML.into(), tree_sitter_xml::XML_HIGHLIGHT_QUERY.to_owned()),
        ("dtd", tree_sitter_xml::LANGUAGE_DTD.into(), tree_sitter_xml::DTD_HIGHLIGHT_QUERY.to_owned()),
        ("properties", tree_sitter_properties::LANGUAGE.into(), tree_sitter_properties::HIGHLIGHTS_QUERY.to_owned()),
        ("groovy", tree_sitter_groovy::LANGUAGE.into(), include_str!("../../assets/highlights/groovy.scm").to_owned()),
        ("cmake", tree_sitter_cmake::LANGUAGE.into(), tree_sitter_cmake::HIGHLIGHTS_QUERY.to_owned()),
        ("proto", tree_sitter_proto::LANGUAGE.into(), include_str!("../../assets/highlights/proto.scm").to_owned()),
        ("csharp", tree_sitter_c_sharp::LANGUAGE.into(), tree_sitter_c_sharp::HIGHLIGHTS_QUERY.to_owned()),
        ("v", tree_sitter_vlang::LANGUAGE.into(), include_str!("../../assets/highlights/v.scm").to_owned()),
    ]
}

#[cfg(test)]
#[test]
fn registered_grammars_compile() {
    for (name, language, highlights) in grammars() {
        if let Err(error) = tree_sitter::Query::new(&language, &highlights) {
            panic!("{name}: {error}");
        }
    }
}

/// The tab width and indent a read-only preview shows `text` of `path`
/// with: the file's own indent or Code Style's, as its editor would
/// (`FileEditor::apply_indent`, without `.editorconfig`).
pub fn preview_tab_size(path: &str, language: &str, text: &str, cx: &gpui_kit::App) -> gpui_kit::component::input::TabSize {
    let style = &crate::settings::Settings::get(cx).code_style;
    let indent = style.detected_indent(language, path, None, text).unwrap_or_else(|| style.configured_indent(language, path, None));
    gpui_kit::component::input::TabSize { tab_size: indent.size, hard_tabs: indent.tab }
}

/// The name an editor of `path` highlights `language` by: Kotlin's alias for
/// the file, since a script's code means something else.
fn highlighted_as(language: String, path: &str) -> String {
    match path.rsplit_once('.') {
        Some((_, extension @ ("kt" | "kts"))) if language == "kotlin" => extension.to_owned(),
        _ => language,
    }
}

/// The tree-sitter language for a file name (plain text when unknown).
pub fn language_for(path: &str) -> &'static str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_ascii_lowercase();
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    // C++ standard headers have no extension (External Libraries).
    if ext.is_empty() && crate::index::store::ProjectIndex::is_external(path) && crate::index::libraries::library_lang(path).is_some() {
        return "cpp";
    }
    match (name.as_str(), ext) {
        (_, "swiftinterface") => "swift",
        ("cmakelists.txt", _) | (_, "cmake") => "cmake",
        ("makefile" | "gnumakefile", _) | (_, "mk") => "make",
        (_, "rs") => "rust",
        (_, "kt" | "kts") => "kotlin",
        (_, "java") => "java",
        (_, "swift") => "swift",
        (_, "dart") => "dart",
        (_, "go") => "go",
        (_, "v" | "vsh") => "v",
        (_, "c" | "h") => "c",
        (_, "cc" | "cpp" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "h++" | "ipp" | "inl" | "tpp") => "cpp",
        (_, "m" | "mm") => "objc",
        (_, "js" | "mjs" | "cjs" | "jsx") => "javascript",
        (_, "ts" | "mts" | "cts") => "typescript",
        (_, "tsx") => "tsx",
        (_, "py" | "pyi") => "python",
        (_, "json" | "jsonc") => "json",
        (_, "toml") => "toml",
        (_, "yml" | "yaml") => "yaml",
        (_, "md" | "markdown") => "markdown",
        (_, "sh" | "bash" | "zsh") | ("gradlew", _) => "bash",
        (_, "proto") => "proto",
        (_, "xml" | "xsd" | "xsl" | "xslt" | "svg" | "plist" | "iml" | "xib" | "storyboard" | "pom" | "kml") => "xml",
        (_, "dtd") => "dtd",
        (_, "html" | "htm" | "xhtml") => "html",
        (_, "css") => "css",
        (_, "gradle" | "groovy") => "groovy",
        (_, "properties") => "properties",
        (_, "sql") => "sql",
        (_, "lua") => "lua",
        (_, "rb") | ("gemfile" | "rakefile" | "podfile", _) => "ruby",
        (_, "php") => "php",
        (_, "cs") => "csharp",
        (_, "scala" | "sc") => "scala",
        (_, "diff" | "patch") => "diff",
        _ => "plaintext",
    }
}

/// An image opened in the editor.
struct ImageFile {
    image: std::sync::Arc<gpui_kit::Image>,
    format: gpui_kit::ImageFormat,
    width: u32,
    height: u32,
    size: usize,
    /// The viewer's size at the last paint, for Fit Zoom to Window.
    viewport: Rc<std::cell::Cell<gpui_kit::Size<Pixels>>>,
}

impl ImageFile {
    fn new(format: gpui_kit::ImageFormat, bytes: Vec<u8>) -> Self {
        let (width, height) = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()
            .and_then(|r| r.into_dimensions().ok())
            .unwrap_or((0, 0));
        let size = bytes.len();
        Self { image: std::sync::Arc::new(gpui_kit::Image::from_bytes(format, bytes)), format, width, height, size, viewport: Rc::default() }
    }

    /// "64x64 PNG 1.2 kB", as IntelliJ's image editor shows it.
    fn info(&self) -> String {
        let name = format!("{:?}", self.format).to_uppercase();
        let size = if self.size < 1024 { format!("{} B", self.size) } else if self.size < 1024 * 1024 { format!("{:.1} kB", self.size as f64 / 1024.) } else { format!("{:.1} MB", self.size as f64 / (1024. * 1024.)) };
        format!("{}x{} {name} {size}", self.width, self.height)
    }
}

/// The image formats the editor shows as pictures. SVG stays text (XML).
fn image_format(path: &str) -> Option<gpui_kit::ImageFormat> {
    use gpui_kit::ImageFormat::*;
    let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => Png,
        "jpg" | "jpeg" => Jpeg,
        "gif" => Gif,
        "webp" => Webp,
        "bmp" => Bmp,
        "ico" => Ico,
        "tif" | "tiff" => Tiff,
        _ => return None,
    })
}

pub struct FileEditor {
    repository: Repository,
    /// The file inside `repository` (git's path for it).
    own: String,
    path: String,
    /// `None` for the working tree.
    revision: Option<String>,
    state: Entity<EditorState>,
    /// Ctrl+F / Ctrl+R.
    find: Entity<crate::ui::find_bar::FindBar>,
    /// Line separator and indent, for the status bar.
    format: TextFormat,
    /// HEAD's version, for change markers.
    base: std::sync::Arc<str>,
    /// Not under version control (neither in HEAD nor in the index): no
    /// change markers, as IntelliJ shows none for unversioned files.
    unversioned: bool,
    saved: String,
    hunks: Vec<Hunk>,
    /// The last Run with Coverage's lines of this file (0-based).
    coverage: Vec<(u32, crate::domain::coverage::LineCoverage)>,
    /// The change block whose popup is open (a click on its gutter marker).
    popup: Option<usize>,
    /// Where the popup goes: under its block, as the last paint laid it out.
    popup_anchor: Rc<std::cell::Cell<Option<Point<Pixels>>>>,
    /// Whether the last right-click landed on the line-number gutter, which
    /// has its own menu (Annotate with Git Blame), as in IntelliJ.
    gutter_click: Rc<std::cell::Cell<bool>>,
    /// The line the gutter was right-clicked on, for the menu's bookmark
    /// items (F11 from the keyboard takes the caret's line).
    gutter_line: Rc<std::cell::Cell<Option<usize>>>,
    /// Icon slots the implementation markers take.
    hierarchy_slots: usize,
    /// Resource previews by line (color swatches, drawable thumbnails).
    previews: Vec<(u32, crate::usecase::android_resources::Preview)>,
    /// The strings banner's Hide notification.
    strings_banner_hidden: bool,
    /// Download Sources on a decompiled class: in progress, or why it failed.
    sources_status: Option<(bool, String)>,
    /// Extend Selection's steps (every caret's selection, sorted), for
    /// Shrink Selection.
    selection_steps: Vec<Vec<std::ops::Range<usize>>>,
    /// Where the carets were when Extend Selection started: they stay put.
    selection_carets: Vec<usize>,
    /// The language server's code actions being asked for (Alt+Enter).
    server_actions_task: Option<gpui_kit::Task<()>>,
    /// Add names to call arguments, waiting on the callee's declaration.
    argument_names_task: Option<gpui_kit::Task<()>>,
    /// A vector drawable's preview, and Code / Split / Design.
    vector: Option<vector_preview::VectorPreview>,
    vector_mode: vector_preview::VectorMode,
    /// The preview's zoom, px per dp; none: fit.
    vector_zoom: Option<f32>,
    /// The drawable preview's transparency chessboard (off, as IntelliJ's image viewer starts).
    vector_chessboard: bool,
    /// The manifest editor's Merged Manifest tab is selected.
    manifest_merged: bool,
    merged: Option<merged_manifest::MergedManifest>,
    /// The gutter's vector drawable icons, by file.
    vector_icons: Rc<std::collections::HashMap<String, std::sync::Arc<gpui_kit::Image>>>,
    previews_task: Option<gpui_kit::Task<()>>,
    /// Android string references folded to their values.
    resource_folds: resource_folds::ResourceFolds,
    /// Parameter Info (Ctrl+P) shown, and its lookup or autopopup.
    parameter_info: Option<parameter_info::ParameterInfo>,
    /// The caret Quick Documentation (Ctrl+Q) was asked at, while it shows.
    quick_doc_caret: Option<usize>,
    /// The caret last seen by `follow_folds`.
    fold_caret: usize,
    parameter_task: Option<gpui_kit::Task<()>>,
    /// The auto-import hint over a class name on the caret's line, the
    /// look for one after a pause (and what it was for: text length and
    /// caret), and the names Esc dismissed it for.
    import_hint: Option<import_hint::ImportHint>,
    import_hint_task: Option<gpui_kit::Task<()>>,
    context_info: Option<context_info::Shown>,
    type_info: Option<type_info::Shown>,
    /// The text right after a rename in the editor reached other files:
    /// Undo here undoes all of it (`rename_in_place::undo_rename`).
    global_undo: Option<String>,
    /// The text right after that rename was undone: Redo here redoes it.
    global_redo: Option<String>,
    sticky_scopes: Rc<Vec<crate::index::sticky_lines::Scope>>,
    sticky_task: Option<gpui_kit::Task<()>>,
    import_hint_key: (usize, usize),
    caret_usages: caret_usages::CaretUsages,
    /// Find Usages in File's usages, for F3 / Shift+F3.
    usages_in_file: Option<usages_in_file::UsagesInFile>,
    braces: brace_match::BraceHighlight,
    reference_colors: reference_colors::ReferenceColors,
    deprecated: deprecated::DeprecatedUses,
    unused: unused::Unused,
    todos: todo_marks::TodoMarks,
    stripe_lens: stripe_lens::StripeLens,
    /// Where F2 left the caret with a problem's description showing.
    error_popup_at: Option<gpui_kit::component::input::Position>,
    /// Its quick fix, asked of a language server.
    error_popup_fix: Option<gpui_kit::Task<()>>,
    import_hint_dismissed: Vec<String>,
    /// The test classes and methods of a test file, for the gutter's run
    /// icons, and the popup a click on one opens.
    test_marks: Vec<crate::domain::testing::TestMark>,
    /// The mains of a JVM module's file, beside the tests' icons.
    main_marks: Vec<crate::domain::jvm_main::MainMark>,
    jvm_module: bool,
    test_marks_task: Option<gpui_kit::Task<()>>,
    test_menu: Option<(test_marks::RunMark, Point<Pixels>)>,
    /// The color picker a click on a color literal's gutter swatch opens.
    color_edit: Option<previews::ColorEdit>,
    /// A breakpoint's properties popup (a right-click on it).
    breakpoint_popup: Option<breakpoints::BreakpointPopup>,
    /// Lines before the last edit: breakpoints below it move along.
    line_count: usize,
    /// The text before the last edit, for breakpoints to follow it.
    breakpoint_text: Option<gpui_kit::component::input::Rope>,
    /// Inspections of the text (a newer dependency version in a Gradle file).
    inspection_problems: Vec<crate::domain::diagnostics::Problem>,
    inspections_task: Option<gpui_kit::Task<()>>,
    /// Alt+Enter's popup.
    context_actions: Option<fixes::ContextActions>,
    /// A live template being filled in.
    template: Option<templates::TemplateState>,
    /// In-place Introduce Variable, while its name is being edited.
    in_place: Option<in_place::InPlace>,
    renaming: Option<rename_in_place::RenameInPlace>,
    /// Code completion doesn't pop up while typing (a rename in place,
    /// whose own names lookup narrows instead, as IntelliJ's).
    completion_quiet: Rc<std::cell::Cell<bool>>,
    context_focus: gpui_kit::FocusHandle,
    popup_focus: gpui_kit::FocusHandle,
    /// The file couldn't be read: no editing, saving or reloading.
    error: Option<String>,
    /// A failed action (Open on GitHub, Stage Lines…): shown until the next
    /// edit, without blocking the editor.
    notice: Option<String>,
    code_index: Option<Entity<CodeIndex>>,
    /// Syntax errors of the current text, and the compiler's problems from
    /// the last build (see `problems.rs`).
    syntax_problems: Vec<crate::domain::diagnostics::Problem>,
    compiler_problems: Vec<crate::domain::diagnostics::Problem>,
    /// The language server's problems, once it has published for the
    /// file; whether it has yet to see the latest text (edits are counted
    /// so one made while the text was on its way isn't missed), and the
    /// server's publish count last read (see `watch_server`).
    server_problems: Option<Vec<crate::domain::diagnostics::Problem>>,
    server_dirty: bool,
    server_edits: u64,
    server_revision: u64,
    server_task: Option<gpui_kit::Task<()>>,
    problems_task: Option<gpui_kit::Task<()>>,
    /// Annotate with Git Blame, shown in the gutter.
    annotation: Option<Annotation>,
    annotation_task: Option<gpui_kit::Task<()>>,
    /// The annotation hover card: its line and where the mouse rested.
    hover_card: Option<(usize, Point<Pixels>)>,
    hover_task: Option<gpui_kit::Task<()>>,
    markers_task: Option<gpui_kit::Task<()>>,
    /// The gutter's implementation markers (see `hierarchy_strip`).
    /// Sorted by line, each with its slot (two marks on one line keep the
    /// gutter order: up, then down), shared with the paint callback.
    hierarchy: Rc<Vec<(u32, usize, crate::index::hierarchy::GutterMark)>>,
    hierarchy_task: Option<gpui_kit::Task<()>>,
    _subscriptions: Vec<Subscription>,
    /// Double Ctrl, hold, ↑ / ↓: Clone Caret Above / Below.
    double_modifier: double_modifier::Gesture,
    /// An image file, shown instead of the text (IntelliJ's image viewer).
    image: Option<ImageFile>,
    /// The image's zoom; `None` fits it to the window (shrinking only).
    zoom: Option<f32>,
}

/// Ctrl+click / Ctrl+hover and Quick Documentation through the code index.
struct IndexProvider {
    editor: gpui_kit::WeakEntity<FileEditor>,
    index: Entity<CodeIndex>,
    path: String,
    /// All targets of the last lookup: the editor follows only the first,
    /// the show-document hook hands the whole list on.
    last: Rc<RefCell<Vec<Target>>>,
    /// The last lookup was on a declaration itself, at this offset of this
    /// text: Ctrl+click shows its usages, as IntelliJ does.
    declaration: Rc<RefCell<Option<(String, usize)>>>,
}

fn lsp_position(line: u32, col: u32) -> lsp_types::Position {
    lsp_types::Position { line, character: col }
}

impl DefinitionProvider for IndexProvider {
    fn definitions(&self, text: &Rope, offset: usize, _: &mut Window, cx: &mut gpui_kit::App) -> gpui_kit::Task<anyhow::Result<Vec<lsp_types::LocationLink>>> {
        let text = text.to_string();
        let origin = nav::name_at(crate::index::lang::Lang::from_path(&self.path), &text, offset).map(|(_, r)| {
            let (sl, sc) = nav::position(&text, r.start);
            let (el, ec) = nav::position(&text, r.end);
            lsp_types::Range { start: lsp_position(sl, sc), end: lsp_position(el, ec) }
        });
        let root = self.index.read(cx).root().map(|r| r.to_path_buf()).unwrap_or_default();
        let task = self.index.read(cx).go_to(self.path.clone(), text.clone(), offset, cx);
        let (last, declaration, path) = (self.last.clone(), self.declaration.clone(), self.path.clone());
        cx.spawn(async move |_| {
            let nav = task.await;
            *declaration.borrow_mut() = None;
            let on_declaration = matches!(nav, crate::index::service::Nav::Declaration);
            let targets = match nav {
                crate::index::service::Nav::Targets(targets) => targets,
                crate::index::service::Nav::Declaration => Vec::new(),
            };
            *last.borrow_mut() = targets.clone();
            // On a declaration: a link to itself, so Ctrl+hover underlines it
            // and Ctrl+click reaches the show-document hook (usages).
            if on_declaration {
                *declaration.borrow_mut() = Some((text.clone(), offset));
                let uri = crate::index::lsp::path_to_uri(&root.join(&path)).parse::<lsp_types::Uri>()?;
                let origin = origin.unwrap_or(lsp_types::Range::default());
                return Ok(vec![lsp_types::LocationLink { origin_selection_range: Some(origin), target_uri: uri, target_range: origin, target_selection_range: origin }]);
            }
            Ok(targets
                .iter()
                .filter_map(|t| {
                    let uri = crate::index::lsp::path_to_uri(&root.join(&t.path)).parse::<lsp_types::Uri>().ok()?;
                    let range = lsp_types::Range { start: lsp_position(t.line, t.col), end: lsp_position(t.line, t.col) };
                    Some(lsp_types::LocationLink { origin_selection_range: origin, target_uri: uri, target_range: range, target_selection_range: range })
                })
                .collect())
        })
    }
}

impl HoverProvider for IndexProvider {
    fn hover(&self, text: &Rope, offset: usize, _: &mut Window, cx: &mut gpui_kit::App) -> gpui_kit::Task<anyhow::Result<Option<lsp_types::Hover>>> {
        // An XML attribute's name: its documentation from `attrs.xml`.
        if self.path.ends_with(".xml") {
            if let Some(value) = crate::ui::completion::xml_attribute_doc(&self.index, &self.path, &text.to_string(), offset, cx) {
                return gpui_kit::Task::ready(Ok(Some(lsp_types::Hover { contents: lsp_types::HoverContents::Markup(lsp_types::MarkupContent { kind: lsp_types::MarkupKind::Markdown, value }), range: None })));
            }
        }
        let task = self.index.read(cx).hover(self.path.clone(), text.to_string(), offset, cx);
        markdown_hover(task, cx)
    }

    /// A completion item's: the index's documentation, on text that is not
    /// the file's, so neither the index nor a language server keeps it.
    fn completion_documentation(&self, text: &Rope, offset: usize, _: &mut Window, cx: &mut gpui_kit::App) -> gpui_kit::Task<anyhow::Result<Option<lsp_types::Hover>>> {
        let task = self.index.read(cx).preview_hover(self.path.clone(), text.to_string(), offset, cx);
        markdown_hover(task, cx)
    }

    fn diagnostic_actions(&self, text: &Rope, offset: usize, problems: &[DiagnosticEntry], _: &mut Window, cx: &mut gpui_kit::App) -> gpui_kit::Task<Option<DiagnosticActions>> {
        let Some(editor) = self.editor.upgrade() else { return gpui_kit::Task::ready(None) };
        editor.read(cx).hover_actions(self.editor.clone(), &text.to_string(), offset, problems, cx)
    }

    fn hover_settings(&self, cx: &gpui_kit::App) -> HoverSettings {
        let settings = &crate::settings::Settings::get(cx).diff;
        HoverSettings { delay: std::time::Duration::from_millis(settings.tooltip_delay_ms.into()), documentation: settings.quick_doc_on_hover }
    }
}

fn markdown_hover(task: gpui_kit::Task<Option<String>>, cx: &mut gpui_kit::App) -> gpui_kit::Task<anyhow::Result<Option<lsp_types::Hover>>> {
    cx.spawn(async move |_| {
        Ok(task.await.map(|value| lsp_types::Hover {
            contents: lsp_types::HoverContents::Markup(lsp_types::MarkupContent { kind: lsp_types::MarkupKind::Markdown, value }),
            range: None,
        }))
    })
}

fn line_start(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n').nth(line - 1).map_or(text.len(), |(ix, _)| ix + 1)
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count()
}

/// What the status bar shows about a file besides the caret.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFormat {
    pub crlf: bool,
    /// "4 spaces", "2 spaces" or "Tab": what typing indents with
    /// (`FileEditor::apply_indent`).
    pub indent: String,
    /// Where that indent came from, for the Indents Detection popup.
    pub indent_source: IndentSource,
}

/// A file's indent and where it came from (IntelliJ's indent options and
/// `DetectableIndentOptionsProvider`'s discarded options).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IndentSource {
    pub used: crate::domain::code_style::EditingIndent,
    /// What the settings (or `.editorconfig`) give the file.
    pub configured: crate::domain::code_style::EditingIndent,
    /// `used` is the file's own, detected and different from `configured`.
    pub detected: bool,
    /// A detected indent set aside for this file ("Indent New Lines with…").
    pub rejected: Option<crate::domain::code_style::EditingIndent>,
    /// "Detect and use existing file indents for editing".
    pub detection_on: bool,
}

impl TextFormat {
    pub fn of(text: &str) -> Self {
        let crlf = line_edit::crlf_of(text).unwrap_or(line_edit::SYSTEM_CRLF);
        Self { crlf, indent: "4 spaces".to_owned(), indent_source: IndentSource::default() }
    }
}

impl FileEditor {
    /// The status bar's caret position (1-based line and column).
    pub fn caret(&self, cx: &gpui_kit::App) -> (u32, u32) {
        let position = self.state.read(cx).cursor_position();
        (position.line + 1, position.character + 1)
    }

    pub fn format(&self) -> &TextFormat {
        &self.format
    }

    /// Sets the indent that Enter, Tab and the other smart keys use, and
    /// the status bar shows, as IntelliJ's indent options for the file:
    /// `.editorconfig`, the file's own indent, else Code Style's.
    fn apply_indent(&mut self, text: &str, cx: &mut Context<Self>) {
        let (editorconfig, max_line) = crate::infra::editorconfig::style_for(self.repository.root(), &self.absolute_path());
        let language = self.language(cx);
        let style = &crate::settings::Settings::get(cx).code_style;
        let configured = style.configured_indent(&language, &self.path, editorconfig.as_deref());
        let mut rejected = self.format.indent_source.rejected;
        if !style.detect_indents {
            rejected = None;
        }
        let detected = if rejected.is_some() { None } else { style.detected_indent(&language, &self.path, editorconfig.as_deref(), text) };
        let used = detected.unwrap_or(configured);
        self.format.indent = used.label();
        self.format.indent_source = IndentSource { used, configured, detected: detected.is_some(), rejected, detection_on: style.detect_indents };
        let (continuation, code_continuation) = (style.markup_continuation(&self.path, used), style.code_continuation(&self.path, used));
        let parameters = style.parameter_layout(&self.path, used);
        let align_arguments = style.align_call_arguments(&self.path);
        let indent_case = style.wrapping(crate::domain::code_style::StyleLang::Java).indent_case;
        // IntelliJ's default "Reformat on paste: Indent each line", for the
        // languages Reformat Code knows.
        let paste_mode = crate::settings::Settings::get(cx).diff.reformat_on_paste;
        let paste_hook = self.jvm_style().zip(crate::domain::code_style::StyleLang::of_path(&self.path)).filter(|_| paste_mode != crate::domain::reformat::PasteReformat::None).map(|((_, import_style), lang)| {
            let indents = style.indents(lang, editorconfig.clone(), max_line);
            let hook: gpui_kit::component::input::PasteHook = std::rc::Rc::new(move |text, pasted| crate::domain::reformat::paste_edits(paste_mode, import_style, &text.to_string(), pasted, &indents));
            hook
        });
        self.state.update(cx, |state, cx| {
            state.set_paste_hook(paste_hook);
            state.set_tab_size(gpui_kit::component::input::TabSize { tab_size: used.size, hard_tabs: used.tab }, cx);
            state.set_markup_continuation(continuation);
            state.set_code_continuation(code_continuation);
            let (align, align_records, unaligned) = parameters.map_or((false, false, None), |(a, r, u)| (a, r, Some(u)));
            state.set_parameter_layout(align, align_records, unaligned);
            state.set_align_arguments(align_arguments);
            state.set_indent_case(indent_case);
        });
    }

    /// The Indents Detection popup's "Indent New Lines with 4 Spaces" (and,
    /// with `reindent`, "Reindent File with 4 Spaces"): the configured
    /// indent for this file instead of the detected one.
    pub fn reject_detected_indent(&mut self, reindent: bool, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.format.indent_source;
        if !source.detected {
            return;
        }
        self.format.indent_source.rejected = Some(source.used);
        let text = self.state.read(cx).value().to_string();
        if reindent {
            let new = crate::domain::code_style::reindent(&text, source.used, source.configured);
            if new != text {
                let cursor = self.state.read(cx).cursor();
                let line = text[..cursor.min(text.len())].matches('\n').count();
                let caret = new.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>();
                let caret = caret + new[caret..].len() - new[caret..].trim_start_matches([' ', '\t']).len();
                // One edit over the changed lines.
                let prefix = text.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
                let start = text[..prefix].rfind('\n').map_or(0, |i| i + 1);
                let suffix = text.bytes().rev().zip(new.bytes().rev()).take_while(|(a, b)| a == b).count().min(text.len().min(new.len()) - start);
                let old_end = text.len() - suffix;
                let old_end = text[old_end..].find('\n').map_or(text.len(), |i| old_end + i);
                let new_end = new.len() - (text.len() - old_end);
                let replacement = new[start..new_end].to_owned();
                self.state.update(cx, |state, cx| {
                    state.set_selected_range(start..old_end, cx);
                    state.replace(replacement, window, cx);
                    state.set_selected_range(caret..caret, cx);
                });
            }
        }
        let text = self.state.read(cx).value().to_string();
        self.apply_indent(&text, cx);
        cx.notify();
    }

    /// The popup's "Indent New Lines with 2 spaces  detected": the detected
    /// indent again after it was set aside.
    pub fn restore_detected_indent(&mut self, cx: &mut Context<Self>) {
        self.format.indent_source.rejected = None;
        let text = self.state.read(cx).value().to_string();
        self.apply_indent(&text, cx);
        cx.notify();
    }

    fn language(&self, cx: &gpui_kit::App) -> gpui_kit::SharedString {
        let language = self.state.read(cx).language_name();
        if matches!(language.as_ref(), "kt" | "kts") { "kotlin".into() } else { language }
    }

    /// The language's name as the popup says it ("Configure Indents for
    /// Kotlin…").
    pub fn language_display_name(&self, cx: &gpui_kit::App) -> String {
        let language = self.language(cx);
        match language.as_ref() {
            "plaintext" => "Plain text".to_owned(),
            "xml" | "json" | "yaml" | "toml" | "html" | "css" | "sql" | "php" => language.to_uppercase(),
            "javascript" => "JavaScript".to_owned(),
            "typescript" | "tsx" => "TypeScript".to_owned(),
            "cpp" => "C/C++".to_owned(),
            "c" => "C".to_owned(),
            "objc" => "Objective-C".to_owned(),
            "csharp" => "C#".to_owned(),
            "bash" => "Shell Script".to_owned(),
            "make" => "Makefile".to_owned(),
            "cmake" => "CMake".to_owned(),
            "proto" => "Protocol Buffer".to_owned(),
            "properties" => "Properties".to_owned(),
            other => {
                let mut chars = other.chars();
                chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
            }
        }
    }

    pub fn input(&self) -> &Entity<EditorState> {
        &self.state
    }

    /// `path` is the project path the workspace knows the file by; `own`
    /// the same file inside `repository` (they differ for a nested root).
    pub fn new(repository: Repository, own: String, path: String, revision: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let image = image_format(&path).map(|format| {
            let bytes = match &revision {
                Some(rev) => repository.run_bytes(["show", &format!("{rev}:{own}")]).map_err(|e| e.to_string()),
                None => std::fs::read(repository.root().join(&own)).map_err(|e| e.to_string()),
            };
            bytes.map(|bytes| ImageFile::new(format, bytes))
        });
        let (image, image_error) = match image {
            Some(Ok(image)) => (Some(image), None),
            Some(Err(error)) => (None, Some(error)),
            None => (None, None),
        };
        let (content, error) = if image_error.is_some() || image.is_some() { (String::new(), image_error) } else { match &revision {
            Some(rev) => match repository.run(["show", &format!("{rev}:{own}")]) {
                Ok(text) => (text, None),
                Err(error) => (String::new(), Some(error.to_string())),
            },
            None => match std::fs::read(repository.root().join(&own)) {
                Ok(bytes) if bytes.contains(&0) => (String::new(), Some("Binary file".to_owned())),
                Ok(bytes) => (String::from_utf8_lossy(&bytes).into_owned(), None),
                Err(error) => (String::new(), Some(error.to_string())),
            },
        } };
        // The editor holds LF, as IntelliJ's document does; saving writes
        // the file's own separator back.
        let format = TextFormat::of(&content);
        let content = line_edit::into_lf(content);
        // A library's source (External Libraries) isn't in the repository.
        let external = crate::index::store::ProjectIndex::is_external(&path);
        // (A project without version control has nothing to compare with.)
        let (base, unversioned) = if revision.is_none() && !external && image.is_none() && repository.is_versioned() {
            match crate::git::ops::head_text(&repository, &own) {
                Some(base) => (line_edit::into_lf(base), false),
                None => (String::new(), repository.run(["ls-files", "--error-unmatch", "--", &own]).is_err()),
            }
        } else {
            (content.clone(), !repository.is_versioned())
        };
        let language = crate::infra::file_type_store::language_of(&repository.root().join(&own)).unwrap_or_else(|| language_for(&path).to_owned());
        let initial = content.clone();
        // Settings › Editor › General: line numbers, whitespaces, indent guides, soft wrap.
        let view = crate::settings::Settings::get(cx).diff.clone();
        // Code Folding › Fold by default: the file header, the imports and
        // the custom regions folded by default.
        let mut default_folds = crate::domain::default_folds::default_fold_lines(&initial, view.fold_file_header, view.fold_imports);
        default_folds.extend(gpui_kit::component::input::custom_regions_folded_by_default(&initial, view.fold_custom_regions));
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(highlighted_as(language, &path))
                .line_number(view.show_line_numbers)
                .show_whitespaces(view.show_whitespaces)
                .indent_guides(view.show_indent_guides)
                .soft_wrap(view.soft_wrap)
                .searchable(true)
                .default_value(initial)
                .fold_by_default(default_folds)
        });
        // Settings › Editor › General › Smart Keys.
        let markup = brace_match::markup_of(&path);
        let html = markup == Some(true);
        let xml_options = std::rc::Rc::new(std::cell::Cell::new(xml_typed_options(&view, html)));
        state.update(cx, |state, cx| apply_smart_keys(state, &view, window, cx));
        if revision.is_none() && !external && markup.is_some() {
            // IntelliJ's closing tags on `>` and `</`, and an attribute's
            // quotes on `=`, in XML and HTML.
            let options = xml_options.clone();
            // Where `=` last left the caret between the quotes it added.
            let quoted_at = std::rc::Rc::new(std::cell::Cell::new(None::<usize>));
            let hook: gpui_kit::component::input::TypedHook = std::rc::Rc::new(move |text, caret, typed| {
                let inserted_at = quoted_at.take();
                if typed == "\"" {
                    let before = caret.checked_sub(1).and_then(|at| text.get_char(at).ok());
                    let after = text.get_char(caret).ok();
                    let drop = crate::index::xml_typed::drops_quote(before, after, caret, typed, inserted_at);
                    return drop.then(|| gpui_kit::component::input::TypedEdit { before: 0, text: String::new(), replaces: 0, caret: 0 });
                }
                if typed != ">" && typed != "/" && typed != "=" {
                    return None;
                }
                let t = crate::index::xml_typed::typed(&text.to_string(), caret, typed, options.get())?;
                if typed == "=" {
                    quoted_at.set(Some(caret + t.caret));
                }
                Some(gpui_kit::component::input::TypedEdit { before: t.before, text: t.text, replaces: t.replaces, caret: t.caret })
            });
            // IntelliJ's XmlTagNameSynchronizer: a tag's two names change
            // together.
            let options = xml_options.clone();
            let find = std::rc::Rc::new(move |text: &gpui_kit::component::input::Rope, caret: usize| {
                let options = options.get();
                if !options.sync_tags {
                    return None;
                }
                // Cheaply: a `<` within the name's reach before the caret.
                let near = text
                    .chars_at(caret)
                    .reversed()
                    .take(51)
                    .take_while(|&c| c == '<' || c == '/' || crate::index::xml_typed::is_tag_name_char(c))
                    .any(|c| c == '<');
                if !near {
                    return None;
                }
                crate::index::xml_typed::linked_tag_names(&text.to_string(), caret, options.html)
            });
            let linked = gpui_kit::component::input::LinkedNames { find, is_name_char: crate::index::xml_typed::is_tag_name_char };
            state.update(cx, |state, _| {
                state.set_typed_hook(Some(hook));
                state.set_linked_names(Some(linked));
            });
        }
        let settings_state = state.clone();
        let mut shown = view;
        let mut shown_style = crate::settings::Settings::get(cx).code_style.clone();
        let settings = cx.observe_global_in::<crate::settings::Settings>(window, move |this, window, cx| {
            let style = crate::settings::Settings::get(cx).code_style.clone();
            if style != shown_style {
                let text = this.state.read(cx).value().to_string();
                this.apply_indent(&text, cx);
                shown_style = style;
                cx.notify();
            }
            let view = crate::settings::Settings::get(cx).diff.clone();
            if view == shown {
                return;
            }
            if view.reformat_on_paste != shown.reformat_on_paste {
                let text = this.state.read(cx).value().to_string();
                this.apply_indent(&text, cx);
            }
            if view.sticky_lines != shown.sticky_lines || view.sticky_lines_off != shown.sticky_lines_off {
                this.update_sticky_lines(false, cx);
            }
            if view.show_gutter_icons != shown.show_gutter_icons {
                this.apply_gutter_extra(cx);
            }
            if view.fold_android_strings != shown.fold_android_strings {
                this.update_previews(false, cx);
            }
            xml_options.set(xml_typed_options(&view, html));
            settings_state.update(cx, |state, cx| {
                apply_smart_keys(state, &view, window, cx);
                state.set_line_number(view.show_line_numbers, window, cx);
                state.set_show_whitespaces(view.show_whitespaces, window, cx);
                state.set_indent_guides(view.show_indent_guides, window, cx);
                state.set_soft_wrap(view.soft_wrap, window, cx);
            });
            shown = view;
        });
        let bookmarks = cx.observe_global::<crate::bookmarks::Bookmarks>(|this, cx| {
            this.apply_gutter_extra(cx);
            cx.notify();
        });
        let subscriptions = vec![settings, bookmarks, cx.observe(&state, |this, _, cx| {
            this.follow_import_hint(cx);
            this.follow_quick_doc(cx);
            this.follow_folds(cx);
            this.follow_resource_folds(cx);
            this.follow_caret_usages(cx);
            this.follow_braces(cx);
            this.follow_error_popup(cx);
        }), cx.subscribe(&state, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                // IntelliJ closes the change popup on typing.
                this.popup = None;
                this.notice = None;
                this.hide_stripe_lens(cx);
                this.update_markers(cx);
                this.update_hierarchy(true, cx);
                this.update_reference_colors(true, cx);
                this.update_sticky_lines(true, cx);
                this.update_problems(true, cx);
                this.update_inspections(true, cx);
                this.server_edits += 1;
                this.server_dirty = true;
                this.update_previews(true, cx);
                this.update_test_marks(true, cx);
                this.follow_breakpoints(cx);
                this.follow_bookmarks(cx);
                // The annotations follow the edit (new lines: Not Committed Yet).
                if this.annotation.is_some() {
                    this.load_annotations(true, cx);
                }
                if this.is_dirty(cx) {
                    cx.emit(FileEditorEvent::Edited);
                }
                cx.emit(FileEditorEvent::TextChanged);
                cx.notify();
            }
        }), cx.subscribe_in(&state, window, |this, _, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change => {
                    this.template_edited(window, cx);
                    this.parameter_info_autopopup(window, cx);
                }
                InputEvent::ReadOnlyEdit => this.read_only_hint(window, cx),
                // A live template picked in the completion popup expands.
                InputEvent::CompletionCommand { command, .. } if command == crate::domain::live_templates::EXPAND_COMMAND => {
                    this.expand_template(window, cx);
                }
                // A postfix template picked there: `expr.nn` expands.
                InputEvent::CompletionCommand { command, argument } if command == postfix::POSTFIX_COMMAND => {
                    this.expand_postfix(argument.as_deref(), window, cx);
                }
                // An XML attribute name put in `=""`: its values pop up.
                InputEvent::CompletionCommand { command, .. } if command == crate::ui::completion::VALUE_POPUP_COMMAND => {
                    this.state.update(cx, |state, cx| state.trigger_completion(window, cx));
                }
                // A layout tag's required attributes, filled in one by one.
                // So are a Kotlin lambda's parameters.
                InputEvent::CompletionCommand { command, argument } if [crate::ui::completion::TAG_TAIL_COMMAND, crate::ui::completion::LAMBDA_COMMAND, crate::ui::completion::DOC_TYPES_COMMAND].contains(&command.as_ref()) => {
                    if let Some(tail) = argument.as_deref().and_then(|a| serde_json::from_str::<serde_json::Value>(a).ok()) {
                        let text = tail["text"].as_str().unwrap_or_default().to_owned();
                        let values = tail["values"].as_array().into_iter().flatten().filter_map(|v| Some(v[0].as_u64()? as usize..v[1].as_u64()? as usize)).collect();
                        if command == crate::ui::completion::LAMBDA_COMMAND {
                            this.insert_lambda(text, values, window, cx);
                        } else if command == crate::ui::completion::DOC_TYPES_COMMAND {
                            this.insert_doc_types(text, values, window, cx);
                        } else {
                            this.insert_tag_tail(text, values, window, cx);
                        }
                    }
                }
                // A server completion's auto-import, computed once picked.
                InputEvent::CompletionCommand { command, argument } if command == crate::ui::completion::RESOLVE_COMMAND => {
                    if let Some(item) = argument.as_deref().and_then(|a| serde_json::from_str(a).ok()) {
                        this.resolve_completion(item, window, cx);
                    }
                }
                _ => {}
            }
        })];
        let read_only = revision.is_some() || external;
        let find = cx.new(|cx| crate::ui::find_bar::FindBar::new(state.clone(), read_only, window, cx));
        documents::register(cx.weak_entity(), cx);
        let mut this = Self {
            find,
            repository,
            own,
            path,
            revision,
            state,
            base: base.into(),
            unversioned,
            format,
            saved: content,
            hunks: Vec::new(),
            coverage: Vec::new(),
            popup: None,
            popup_anchor: Rc::default(),
            gutter_click: Rc::default(),
            gutter_line: Rc::default(),
            hierarchy_slots: 0,
            previews: Vec::new(),
            strings_banner_hidden: false,
            sources_status: None,
            selection_steps: Vec::new(),
            selection_carets: Vec::new(),
            server_actions_task: None,
            argument_names_task: None,
            vector: None,
            vector_mode: Default::default(),
            vector_zoom: None,
            vector_chessboard: false,
            manifest_merged: false,
            merged: None,
            vector_icons: Rc::default(),
            previews_task: None,
            resource_folds: Default::default(),
            parameter_info: None,
            quick_doc_caret: None,
            fold_caret: 0,
            parameter_task: None,
            import_hint: None,
            import_hint_task: None,
            context_info: None,
            type_info: None,
            global_undo: None,
            global_redo: None,
            sticky_scopes: Rc::default(),
            sticky_task: None,
            import_hint_key: (0, 0),
            caret_usages: Default::default(),
            usages_in_file: None,
            braces: Default::default(),
            reference_colors: Default::default(),
            deprecated: Default::default(),
            unused: Default::default(),
            todos: Default::default(),
            stripe_lens: Default::default(),
            error_popup_at: None,
            error_popup_fix: None,
            import_hint_dismissed: Vec::new(),
            test_marks: Vec::new(),
            main_marks: Vec::new(),
            jvm_module: false,
            test_marks_task: None,
            test_menu: None,
            color_edit: None,
            line_count: 0,
            breakpoint_text: None,
            breakpoint_popup: None,
            inspection_problems: Vec::new(),
            inspections_task: None,
            context_actions: None,
            template: None,
            in_place: None,
            renaming: None,
            completion_quiet: Default::default(),
            context_focus: cx.focus_handle(),
            popup_focus: cx.focus_handle(),
            error,
            notice: None,
            code_index: None,
            syntax_problems: Vec::new(),
            compiler_problems: Vec::new(),
            server_problems: None,
            server_dirty: false,
            server_edits: 0,
            server_revision: 0,
            server_task: None,
            problems_task: None,
            annotation: None,
            annotation_task: None,
            hover_card: None,
            hover_task: None,
            markers_task: None,
            hierarchy: Rc::default(),
            hierarchy_task: None,
            image,
            zoom: None,
            _subscriptions: subscriptions,
            double_modifier: Default::default(),
        };
        this._subscriptions.push(Self::watch_double_modifier(cx));
        this.update_markers(cx);
        let saved = this.saved.clone();
        this.apply_indent(&saved, cx);
        this.line_count = this.state.read(cx).text().lines_len();
        if this.breakpoint_file().is_some() {
            this.breakpoint_text = Some(this.state.read(cx).text().clone());
        }
        this.update_test_marks(false, cx);
        if this.breakpoint_file().is_some() {
            // Breakpoints and the execution point.
            let debug = crate::ui::debug_service::DebugService::global(cx);
            this._subscriptions.push(cx.observe(&debug, |_, _, cx| cx.notify()));
        }
        // The error stripe shows the Find bar's matches.
        this._subscriptions.push(cx.observe(&this.find, |_, _, cx| cx.notify()));
        // The "Gradle files have changed" banner comes and goes.
        let sync = crate::ui::sync_service::SyncService::global(cx);
        this._subscriptions.push(cx.observe(&sync, |this, _, cx| {
            // Sync says which modules' mains can run.
            this.update_jvm_module(cx);
            cx.notify()
        }));
        this.update_jvm_module(cx);
        this.watch_coverage(cx);
        if this.bookmark_file().is_some_and(|f| crate::domain::testing::test_kind(&f).is_some()) {
            // The run icons show the last run's outcomes.
            let tests = crate::ui::test_service::TestService::global(cx);
            this._subscriptions.push(cx.observe(&tests, |_, _, cx| cx.notify()));
        }
        this.apply_gutter_extra(cx);
        this.update_sticky_lines(false, cx);
        this
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// Override File Type: highlight as `language` from now on.
    pub fn set_language(&mut self, language: String, cx: &mut Context<Self>) {
        let language = highlighted_as(language, &self.path);
        self.state.update(cx, |state, cx| state.set_highlighter(language, cx));
        cx.notify();
    }

    /// The repository the file is read from, and its path there.
    pub fn source(&self) -> (Repository, String) {
        (self.repository.clone(), self.own.clone())
    }

    /// The caret's 0-based line.
    pub fn caret_line(&self, cx: &gpui_kit::App) -> usize {
        self.state.read(cx).cursor_position().line as usize
    }

    /// The selected lines (1-based) for a web URL.
    pub fn url_lines(&self, cx: &gpui_kit::App) -> (usize, usize) {
        self.selected_lines(cx)
    }

    /// The text as edited and as last saved, for the same file's editor in
    /// the other split.
    pub fn buffer(&self, cx: &gpui_kit::App) -> (String, String) {
        (self.text(cx), self.saved.clone())
    }

    /// Takes the other split's text and saved state for the same file, as
    /// IntelliJ's splits share one document: only the changed span is
    /// replaced, and this editor's caret stays where it was in the text.
    pub fn mirror(&mut self, text: &str, saved: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        self.saved = saved.to_owned();
        let own = self.text(cx);
        if own != text {
            let caret = self.state.read(cx).cursor();
            let prefix = own.bytes().zip(text.bytes()).take_while(|(a, b)| a == b).count();
            let suffix = own.bytes().rev().zip(text.bytes().rev()).take_while(|(a, b)| a == b).count().min(own.len().min(text.len()) - prefix);
            // A caret after the edit moves with the text after it.
            let caret = if caret >= own.len() - suffix { caret + text.len() - own.len() } else { caret.min(prefix) };
            // Only the split typed in scrolls to its caret.
            let scroll = self.state.read(cx).scroll_offset();
            self.replace_text(&own, text, caret, window, cx);
            self.state.update(cx, |state, cx| state.set_scroll_offset(scroll, cx));
        }
        cx.notify();
    }

    /// Takes the file's text from disk after something else wrote it, as
    /// IntelliJ's `FileDocumentManagerImpl.reloadFromDisk`: the selection
    /// stays at its text and the view where it is, the keyboard isn't
    /// taken, and Undo undoes it (without `undoable`, the history goes).
    pub fn take_from_disk(&mut self, disk: String, undoable: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() || self.error.is_some() {
            return;
        }
        let format = TextFormat::of(&disk);
        let disk = line_edit::into_lf(disk);
        if disk == self.saved {
            // Only the separators changed.
            if format.crlf != self.format.crlf {
                self.format.crlf = format.crlf;
                cx.notify();
            }
            return;
        }
        self.format = format;
        self.apply_indent(&disk, cx);
        self.saved = disk.clone();
        let own = self.text(cx);
        let (selection, scroll) = (self.state.read(cx).selected_range(), self.state.read(cx).scroll_offset());
        let start = diff::follow_offset(&own, &disk, selection.start);
        let end = if selection.is_empty() { start } else { diff::follow_offset(&own, &disk, selection.end).max(start) };
        if undoable {
            self.replace_text(&own, &disk, start, window, cx);
        } else {
            (self.global_undo, self.global_redo) = (None, None);
            self.set_text(disk, window, cx);
        }
        self.state.update(cx, |state, cx| {
            state.set_selected_range(start..end, cx);
            state.set_scroll_offset(scroll, cx);
        });
        self.update_markers(cx);
        cx.notify();
    }

    /// The same for the file as it is on disk now.
    pub fn reload_from_disk(&mut self, undoable: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(bytes) = std::fs::read(self.disk_path()) {
            self.take_from_disk(String::from_utf8_lossy(&bytes).into_owned(), undoable, window, cx);
        }
    }

    /// An image, or a file that couldn't be read: shown anew, not edited in place.
    pub fn has_text(&self) -> bool {
        self.image.is_none() && self.error.is_none()
    }

    /// Replaces the text (unsaved), e.g. a moved file's edits.
    pub fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// The zoom that fits the image in the last laid-out viewer, 1 at most.
    fn fit_zoom(&self) -> f32 {
        let Some(image) = &self.image else { return 1. };
        let bounds = image.viewport.get();
        if image.width == 0 || image.height == 0 || bounds.width <= px(0.) {
            return 1.;
        }
        let margin = 32.;
        let fit = ((f32::from(bounds.width) - margin) / image.width as f32).min((f32::from(bounds.height) - margin) / image.height as f32);
        fit.clamp(1. / 32., 1.)
    }

    /// The image, centered at its zoom, scrollable when larger than the view.
    fn render_image(&self, image: &ImageFile, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let palette = cx.palette().clone();
        let zoom = self.zoom.unwrap_or_else(|| self.fit_zoom());
        let (w, h) = (image.width as f32 * zoom, image.height as f32 * zoom);
        let viewport = image.viewport.clone();
        let entity = cx.entity().downgrade();
        div()
            .id("image-viewer")
            .flex_1()
            .min_h_0()
            .overflow_scroll()
            .bg(gpui_kit::component::ActiveTheme::theme(&**cx).highlight_theme.style.editor_background.unwrap_or(palette.panel))
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        // A resize changes the fit: draw again with the new size.
                        if viewport.replace(bounds.size) != bounds.size {
                            entity.update(cx, |_, cx| cx.notify()).ok();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                h_flex().min_w_full().min_h_full().justify_center().items_center().p_4().child(
                    gpui_kit::img(image.image.clone())
                        .w(px(w))
                        .h(px(h))
                        .flex_none()
                        .border_1()
                        .border_color(palette.border),
                ),
            )
            .into_any_element()
    }

    /// Navigation through the project's code index: Ctrl+click, hover,
    /// Go to Declaration and Find Usages.
    pub fn attach_index(&mut self, index: Entity<CodeIndex>, cx: &mut Context<Self>) {
        let last: Rc<RefCell<Vec<Target>>> = Rc::default();
        let declaration: Rc<RefCell<Option<(String, usize)>>> = Rc::default();
        let provider = Rc::new(IndexProvider { editor: cx.weak_entity(), index: index.clone(), path: self.path.clone(), last: last.clone(), declaration: declaration.clone() });
        let editor = cx.entity().downgrade();
        // Ctrl+click: several targets, or a declaration's usages, list in a
        // popup where the mouse is (IntelliJ on Windows).
        let show: ShowDocumentHandler = Rc::new(move |_, window, cx| {
            // The popup's corner just right of and below the mouse.
            let at = Some(window.mouse_position() + point(px(2.), px(12.)));
            let event = match declaration.borrow().clone() {
                Some((text, offset)) => FileEditorEvent::NoDeclaration { text, offset, at, declaration: true },
                None => FileEditorEvent::Navigate { targets: last.borrow().clone(), at },
            };
            editor.update(cx, |_, cx| cx.emit(event)).ok();
            true
        });
        let editable = !self.read_only();
        let completion = Rc::new(crate::ui::completion::IndexCompletion { index: index.clone(), path: self.path.clone(), index_only: false, quiet: self.completion_quiet.clone() });
        self.state.update(cx, |state, cx| {
            let lsp = state.lsp_mut();
            lsp.definition_provider = Some(provider.clone());
            lsp.hover_provider = Some(provider);
            lsp.show_document = Some(show);
            if editable {
                lsp.completion_provider = Some(completion);
                // Room for the package at the right, as IntelliJ shows it.
                lsp.completion_menu.max_width = px(560.);
            }
            cx.notify();
        });
        if !self.read_only() {
            let text = self.state.read(cx).value().to_string();
            index.read(cx).warm_up(&self.path, text, cx);
        }
        self._subscriptions.push(cx.subscribe(&index, |this, _, event: &crate::index::service::IndexEvent, cx| {
            if matches!(event, crate::index::service::IndexEvent::Changed) {
                this.update_hierarchy(false, cx);
                this.update_previews(false, cx);
                // Its classes are checked against the index.
                if this.in_manifest() {
                    this.update_inspections(false, cx);
                }
            }
            this.reference_colors_changed(event, cx);
        }));
        self.code_index = Some(index);
        self.reference_colors_changed(&crate::index::service::IndexEvent::Changed, cx);
        self.update_hierarchy(false, cx);
        self.update_problems(false, cx);
        self.update_inspections(false, cx);
        self.update_previews(false, cx);
        self.attach_compiler(cx);
        self.watch_server(cx);
    }

    /// The gutter's implementation markers, recomputed from the text after
    /// an edit (a moment later) or when the index changes.
    fn update_hierarchy(&mut self, debounce: bool, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let marked = crate::index::service::CodeIndex::lang_of(&self.path, "").is_some() || crate::index::related::resource_file(&self.path).is_some();
        if self.revision.is_some() || self.image.is_some() || !marked {
            return;
        }
        let path = self.path.clone();
        self.hierarchy_task = Some(cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
            }
            let Ok(task) = this.update(cx, |this, cx| {
                let text = this.text(cx);
                // Unsaved changes: later queries and the Structure view read them.
                let unsaved = (text != this.saved && !this.read_only()).then(|| text.clone());
                index.update(cx, |index, cx| index.edited(path.clone(), unsaved, cx));
                index.read(cx).gutter_marks(path, text, cx)
            }) else { return };
            let marks = task.await;
            this.update(cx, |this, cx| {
                // Room for two icons where a member both overrides and is overridden.
                let mut per_line: std::collections::HashMap<u32, usize> = Default::default();
                for m in &marks {
                    *per_line.entry(m.line).or_default() += 1;
                }
                this.hierarchy_slots = per_line.values().copied().max().unwrap_or(1).clamp(1, 2);
                this.hierarchy = Rc::new(slotted(marks));
                this.apply_gutter_extra(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// IntelliJ's implementation markers (I↓ O↓ I↑ O↑) between the line
    /// numbers and the fold icons; a click lists where they lead.
    fn hierarchy_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.clone();
        let this = cx.entity().downgrade();
        let dark = cx.palette().dark;
        let marks = self.hierarchy.clone();
        let kotlin = self.path.ends_with(".kt") || self.path.ends_with(".kts");
        let layout = self.path.ends_with(".xml");
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let state = state.read(cx);
                let (Some(line_height), Some(visible), Some(left)) = (state.line_height(), state.visible_row_range(), state.gutter_extra_left()) else { return };
                let rope = state.text();
                let lines = rope.lines_len().max(1);
                let mut hits: Vec<(Bounds<Pixels>, usize)> = Vec::new();
                let first = marks.partition_point(|(line, _, _)| (*line as usize) < visible.start);
                for (i, (line, slot, mark)) in marks.iter().enumerate().skip(first) {
                    let line = *line as usize;
                    if line > visible.end || line >= lines {
                        break;
                    }
                    if state.is_line_folded_away(line) {
                        continue;
                    }
                    let at = rope.line_start_offset(line);
                    let Some(top) = state.range_to_bounds(&(at..at)).map(|b| b.top()) else { continue };
                    let icon = px(GUTTER_ICON);
                    let rect = Bounds::new(point(left + px(GUTTER_ICON_GAP + 1. + GUTTER_ICON_SLOT * *slot as f32), top + (line_height - icon) / 2.), size(icon, icon));
                    if !bounds.contains(&rect.center()) {
                        continue;
                    }
                    let icon = match mark.kind {
                        crate::index::hierarchy::MarkKind::Implemented => icons::GUTTER_IMPLEMENTED_METHOD,
                        crate::index::hierarchy::MarkKind::Overridden => icons::GUTTER_OVERRIDEN_METHOD,
                        crate::index::hierarchy::MarkKind::Implementing => icons::GUTTER_IMPLEMENTING_METHOD,
                        crate::index::hierarchy::MarkKind::Overriding => icons::GUTTER_OVERRIDING_METHOD,
                        crate::index::hierarchy::MarkKind::Related if layout => icons::CLASS,
                        crate::index::hierarchy::MarkKind::Related => icons::FILE_XML,
                    };
                    for (path, rgba) in if dark { icon.dark } else { icon.light } {
                        let color: gpui_kit::Hsla = gpui_kit::rgba(*rgba).into();
                        window.paint_svg(rect, (*path).into(), None, gpui_kit::TransformationMatrix::unit(), color, cx).ok();
                    }
                    hits.push((rect, i));
                }
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || e.button != MouseButton::Left {
                        return;
                    }
                    let Some(&(rect, i)) = hits.iter().find(|(r, _)| r.dilate(px(2.)).contains(&e.position)) else { return };
                    let mark = &marks[i].2;
                    cx.stop_propagation();
                    // The popup's corner at the icon's bottom right, as IntelliJ's.
                    let event = FileEditorEvent::ChooseTargets { title: mark.title(kotlin), targets: mark.targets.clone(), at: rect.bottom_right() };
                    this.update(cx, |_, cx| cx.emit(event)).ok();
                    window.refresh();
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// Moves the cursor to a 0-based line and UTF-16 column. A line out of
    /// view scrolls to a third of the way down at the next layout (with the
    /// size the editor is shown at then), as IntelliJ's `MAKE_VISIBLE`: for
    /// carets put back (Back, a restored session, a reloaded tab).
    pub fn go_to(&mut self, line: u32, col: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.put_caret(line, col, cx);
        self.focus(window, cx);
    }

    /// `go_to` that leaves the keyboard where it is.
    pub fn put_caret(&mut self, line: u32, col: u32, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let at = state.text().position_to_offset(&lsp_position(line, col));
            state.set_selected_range(at..at, cx);
            state.scroll_caret_to_center_on_layout(false, cx);
        });
    }

    /// `go_to` for navigation (Go to Declaration, Find Usages, Go to
    /// Line): the line scrolls to a third of the way down even when in
    /// view, as IntelliJ's `OpenFileDescriptor` (`ScrollType.CENTER`), and
    /// collapsed folds touching it open (`unfoldCurrentLine`).
    pub fn navigate_to(&mut self, line: u32, col: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.set_cursor_position(lsp_position(line, col), window, cx);
            state.unfold_line(line as usize, cx);
            state.scroll_caret_to_center_on_layout(true, cx);
        });
    }

    /// (line, UTF-16 column) of the cursor, for navigation history.
    pub fn cursor(&self, cx: &gpui_kit::App) -> (u32, u32) {
        let p = self.state.read(cx).cursor_position();
        (p.line, p.character)
    }

    fn goto_declaration(&mut self, _: &GotoDeclaration, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.code_index.clone() else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let task = index.read(cx).go_to(self.path.clone(), text.clone(), offset, cx);
        cx.spawn(async move |this, cx| {
            let nav = task.await;
            this.update(cx, |this, cx| {
                // Ctrl+B's popups open under the caret.
                let at = this.state.read(cx).range_to_bounds(&(offset..offset)).map(|b| b.bottom_left() + point(px(0.), px(4.)));
                let event = match nav {
                    crate::index::service::Nav::Declaration => FileEditorEvent::NoDeclaration { text, offset, at, declaration: true },
                    crate::index::service::Nav::Targets(targets) if targets.is_empty() => FileEditorEvent::NoDeclaration { text, offset, at, declaration: false },
                    crate::index::service::Nav::Targets(targets) => FileEditorEvent::Navigate { targets, at },
                };
                cx.emit(event)
            })
            .ok();
        })
        .detach();
    }

    fn find_usages(&mut self, _: &FindUsages, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        cx.emit(FileEditorEvent::FindUsages { text, offset });
    }

    fn rename_element(&mut self, _: &RenameElement, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming() {
            return self.rename_with_dialog(window, cx);
        }
        self.rename(cx);
    }

    /// Refactor › Rename at the caret (Shift+F6).
    pub fn rename(&mut self, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        cx.emit(FileEditorEvent::Rename { text, offset, dialog: false });
    }

    fn copy_element(&mut self, _: &CopyElement, _: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        self.save_now(cx);
        cx.emit(FileEditorEvent::Copy);
    }

    fn move_element(&mut self, _: &MoveElement, _: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        cx.emit(FileEditorEvent::Move { text, offset });
    }

    /// Shift+F6 again while renaming in place: the old name back, and the
    /// Rename dialog with its options, as IntelliJ's in-place rename does.
    fn rename_with_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.revert_rename(window, cx);
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        cx.emit(FileEditorEvent::Rename { text, offset, dialog: true });
    }

    fn optimize_imports_action(&mut self, _: &OptimizeImports, window: &mut Window, cx: &mut Context<Self>) {
        self.optimize_imports(window, cx);
    }

    /// Code › Optimize Imports (Ctrl+Alt+O) of a Java or Kotlin file, an
    /// undoable edit, its result in a hint as Android Studio shows it; of
    /// another language's file, by its language server.
    pub fn optimize_imports(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let style = crate::index::lang::Lang::from_path(&self.path).and_then(crate::infra::index_code_model::IndexCodeModel::import_style);
        let Some(style) = style else {
            // Other languages: their language server's Organize Imports.
            self.server_optimize_imports(window, cx);
            return;
        };
        let text = self.text(cx);
        let hint = |message: String, window: &mut Window, cx: &mut Context<Self>| Self::hint("Optimize Imports", message, window, cx);
        let Some(edit) = crate::domain::imports::optimize_with(style, &text, &crate::settings::Settings::get(cx).code_style.star_imports(style)) else {
            hint("Unused imports not found".into(), window, cx);
            return;
        };
        let cursor = self.state.read(cx).cursor();
        // The caret stays on its text: after the block it moves with it.
        let cursor = if cursor >= edit.range.end {
            cursor + edit.text.len() - edit.range.len()
        } else {
            cursor.min(edit.range.start)
        };
        self.state.update(cx, |state, cx| {
            // Not selected first: Undo leaves the caret, not the block.
            state.edit_range(edit.range.clone(), edit.text.clone(), window, cx);
            state.set_selected_range(cursor..cursor, cx);
        });
        let notice = match (edit.removed, edit.added) {
            (0, 0) => "Rearranged imports".to_owned(),
            (1, 0) => "Removed 1 unused import".to_owned(),
            (n, 0) => format!("Removed {n} unused imports"),
            (n, m) => format!("Removed {}, added {}", imports_count(n), imports_count(m)),
        };
        hint(notice, window, cx);
    }

    /// Code › Reformat Code (Ctrl+Alt+L), as IntelliJ's: the selected
    /// lines, else the file, in IntelliJ's default code style, as one
    /// undoable edit; the caret stays on its text. Imports are optimized
    /// when the last Reformat File run asked for it, as IntelliJ does.
    pub fn reformat_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::reformat_dialog::{ReformatOptions, ReformatScope, last_options};
        let selected = !self.state.read(cx).selected_range().is_empty();
        let (optimize_imports, code_cleanup, rearrange) = last_options();
        let scope = if selected { ReformatScope::Selected } else { ReformatScope::WholeFile };
        self.run_reformat(ReformatOptions { scope, optimize_imports, rearrange, code_cleanup }, window, cx);
    }

    /// Code › Reformat File… (Ctrl+Alt+Shift+L): the scope and options in
    /// IntelliJ's dialog, then the reformat.
    pub fn reformat_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let style = self.jvm_style();
        if self.read_only() || (style.is_none() && !self.path.ends_with(".xml") && !self.path.ends_with(".gradle")) {
            return;
        }
        let name = std::path::Path::new(&self.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let selected = !self.state.read(cx).selected_range().is_empty();
        let changed = self.hunks.iter().any(|h| !h.new.is_empty());
        let this = cx.entity().downgrade();
        crate::ui::reformat_dialog::open(
            &name,
            selected,
            changed,
            style.is_some(),
            self.path.ends_with(".java"),
            move |options, window, cx| {
                let _ = this.update(cx, |editor, cx| editor.run_reformat(options, window, cx));
            },
            window,
            cx,
        );
    }

    /// Code › Rearrange Code: a Java file's members in IntelliJ's default
    /// arrangement, as one undoable edit, without reformatting.
    pub fn rearrange_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() || !self.path.ends_with(".java") {
            return;
        }
        let text = self.text(cx);
        // A selection: only the members it touches.
        let selection = self.state.read(cx).selected_range();
        let new = crate::domain::rearrange::rearrange_java_in(&text, (!selection.is_empty()).then(|| std::slice::from_ref(&selection)));
        if new == text {
            return Self::hint("Rearrange Code", "Nothing to rearrange", window, cx);
        }
        let prefix = text.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        let suffix = text.bytes().rev().zip(new.bytes().rev()).take_while(|(a, b)| a == b).count().min(text.len().min(new.len()) - prefix);
        let (mut start, mut old_end) = (prefix, text.len() - suffix);
        while !text.is_char_boundary(start) || !new.is_char_boundary(start) {
            start -= 1;
        }
        while !text.is_char_boundary(old_end) {
            old_end += 1;
        }
        let new_end = new.len() - (text.len() - old_end);
        let replacement = new[start..new_end].to_owned();
        self.state.update(cx, |state, cx| {
            state.set_selected_range(start..old_end, cx);
            state.replace(replacement, window, cx);
            state.set_selected_range(start..start, cx);
        });
        cx.notify();
        Self::hint("Rearrange Code", "Rearranged code", window, cx);
    }

    fn run_reformat(&mut self, options: crate::ui::reformat_dialog::ReformatOptions, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::reformat_dialog::ReformatScope;
        let xml = self.path.ends_with(".xml");
        let groovy = self.path.ends_with(".gradle");
        let style = self.jvm_style().map(|(_, s)| s);
        if self.read_only() || (style.is_none() && !xml && !groovy) {
            return;
        }
        let text = self.text(cx);
        let (selection, cursor) = {
            let state = self.state.read(cx);
            (state.selected_range(), state.cursor())
        };
        let line_of = |offset: usize| text[..offset.min(text.len())].matches('\n').count();
        // The lines to reformat, last first so earlier ones keep their place; none: the file.
        let mut ranges: Vec<std::ops::Range<usize>> = match options.scope {
            ReformatScope::Selected if !selection.is_empty() => {
                // A selection ending at a line's start doesn't take that line.
                let end = if selection.end > 0 && text[..selection.end].ends_with('\n') { selection.end - 1 } else { selection.end };
                vec![line_of(selection.start)..line_of(end) + 1]
            }
            ReformatScope::VcsChanged => self.hunks.iter().map(|h| h.new.clone()).filter(|r| !r.is_empty()).collect(),
            _ => Vec::new(),
        };
        ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
        let whole = options.scope == ReformatScope::WholeFile || (options.scope == ReformatScope::Selected && ranges.is_empty());
        // Read the original byte offsets before normalizing the document.
        let caret_line = line_of(cursor);
        let line_start = text[..cursor].rfind('\n').map_or(0, |i| i + 1);
        let (text, separators) = crate::domain::line_edit::ReformatSeparators::normalize(text);
        // Rearrange code: Java's members in the default arrangement, before
        // the reformat; with a scope, the members its lines touch.
        let rearranged = (options.rearrange && self.path.ends_with(".java"))
            .then(|| {
                if whole {
                    return crate::domain::rearrange::rearrange_java(&text);
                }
                let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
                let offset = |line: usize| starts.get(line).copied().unwrap_or(text.len());
                let bytes: Vec<std::ops::Range<usize>> = ranges.iter().map(|r| offset(r.start)..offset(r.end)).collect();
                crate::domain::rearrange::rearrange_java_in(&text, Some(&bytes))
            })
            .filter(|r| *r != text);
        let source = rearranged.clone().unwrap_or_else(|| text.clone());
        // The scope's lines in the rearranged text: those around the moved
        // members shift, those among them take all of them.
        if !whole && rearranged.is_some() {
            let (old, new): (Vec<&str>, Vec<&str>) = (text.split('\n').collect(), source.split('\n').collect());
            let same_start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
            let same_end = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count().min(old.len().min(new.len()) - same_start);
            let (old_end, new_end) = (old.len() - same_end, new.len() - same_end);
            for r in &mut ranges {
                *r = if r.end <= same_start {
                    r.clone()
                } else if r.start >= old_end {
                    r.start + new_end - old_end..r.end + new_end - old_end
                } else {
                    r.start.min(same_start)..if r.end > old_end { r.end + new_end - old_end } else { new_end }
                };
            }
            // Merged where they now overlap, last first again.
            ranges.sort_by_key(|r| r.start);
            let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
            for r in ranges.drain(..) {
                match merged.last_mut() {
                    Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
                    _ => merged.push(r),
                }
            }
            merged.reverse();
            ranges = merged;
        }
        // `.editorconfig`'s indent, over the file's own.
        let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(std::path::Path::to_path_buf)).unwrap_or_else(|| self.repository.root().to_path_buf());
        let (editorconfig, max_line) = crate::infra::editorconfig::style_for(&root, &self.absolute_path());
        let indent = &crate::domain::code_style::StyleLang::of_path(&self.path).map(|l| crate::settings::Settings::get(cx).code_style.indents(l, editorconfig, max_line)).unwrap_or_default();
        let mut new = match style {
            Some(style) if whole => crate::domain::reformat::reformat_indented(style, &source, None, indent),
            Some(style) => ranges.iter().fold(source.clone(), |t, r| crate::domain::reformat::reformat_indented(style, &t, Some(r.clone()), indent)),
            None if groovy && whole => crate::domain::reformat::reformat_groovy(&text, None, indent),
            None if groovy => ranges.iter().fold(text.clone(), |t, r| crate::domain::reformat::reformat_groovy(&t, Some(r.clone()), indent)),
            // XML: the whole file (its tags and attributes don't follow lines).
            None => crate::domain::xml_reformat::reformat_xml_indented(crate::domain::xml_reformat::XmlKind::of(&self.path), &text, indent.unit.as_deref()),
        };
        // The lines the reformat itself changed, for the notice.
        let formatted = new.clone();
        // Optimize imports / Code cleanup (Junction's clean-up removes unused imports).
        let mut removed = 0;
        let mut added = 0;
        if let Some(style) = style.filter(|_| options.optimize_imports || options.code_cleanup) {
            if let Some(edit) = crate::domain::imports::optimize_with(style, &new, &crate::settings::Settings::get(cx).code_style.star_imports(style)) {
                removed = edit.removed;
                added = edit.added;
                new = format!("{}{}{}", &new[..edit.range.start], edit.text, &new[edit.range.end..]);
            }
        }
        let hint = |message: String, window: &mut Window, cx: &mut Context<Self>| Self::hint("Reformat Code", message, window, cx);
        if new == text {
            return hint("No lines changed: content is already properly formatted".into(), window, cx);
        }
        // Only blank lines go away: the n-th non-blank line is the same one.
        let old_lines: Vec<&str> = text.split('\n').collect();
        let new_lines: Vec<&str> = new.split('\n').collect();
        let old_line = old_lines.get(caret_line).copied().unwrap_or("");
        let into_text = (cursor - line_start).saturating_sub(old_line.len() - old_line.trim_start().len());
        // Removed imports above the caret are lines fewer before it.
        let below_imports = old_lines[..caret_line].iter().any(|l| l.trim_start().starts_with("import "));
        let rank = old_lines[..caret_line].iter().filter(|l| !l.trim().is_empty()).count().saturating_sub(if below_imports { removed.saturating_sub(added) } else { 0 });
        let target = new_lines.iter().enumerate().filter(|(_, l)| !l.trim().is_empty()).nth(rank).map(|(i, _)| i).unwrap_or(new_lines.len().saturating_sub(1));
        let new_start: usize = new_lines[..target].iter().map(|l| l.len() + 1).sum();
        let target_line = new_lines.get(target).copied().unwrap_or("");
        let indent = target_line.len() - target_line.trim_start().len();
        let mut caret = (new_start + indent + into_text).min(new_start + target_line.len());
        while !new.is_char_boundary(caret) {
            caret -= 1;
        }
        let changed = {
            let old_lines: Vec<&str> = source.split('\n').collect();
            let formatted_lines: Vec<&str> = formatted.split('\n').collect();
            let mut count = 0;
            let (mut a, mut b) = (old_lines.iter().filter(|l| !l.trim().is_empty()), formatted_lines.iter().filter(|l| !l.trim().is_empty()));
            while let (Some(x), Some(y)) = (a.next(), b.next()) {
                count += usize::from(x != y);
            }
            count + old_lines.len().abs_diff(formatted_lines.len())
        };
        let (range, replacement, caret) = separators.edit(&text, &new, caret);
        self.state.update(cx, |state, cx| {
            state.set_selected_range(range, cx);
            state.replace(replacement, window, cx);
            state.set_selected_range(caret..caret, cx);
        });
        cx.notify();
        let imports = match (removed, added) {
            (0, _) => String::new(),
            (n, 0) => format!(", removed {}", imports_count(n)),
            (n, m) => format!(", removed {}, added {}", imports_count(n), imports_count(m)),
        };
        let rearranged = if rearranged.is_some() { ", rearranged code" } else { "" };
        if changed == 0 && removed > 0 && rearranged.is_empty() {
            if added > 0 {
                return hint(format!("Removed {}, added {}", imports_count(removed), imports_count(added)), window, cx);
            }
            return hint(format!("Removed {removed} unused {}", if removed == 1 { "import" } else { "imports" }), window, cx);
        }
        if changed == 0 && removed == 0 {
            return hint("Rearranged code".to_owned(), window, cx);
        }
        hint(format!("Formatted {changed} {}{imports}{rearranged}", if changed == 1 { "line" } else { "lines" }), window, cx);
    }

    /// A refactoring's result or why it can't run, as Android Studio's
    /// hint shows it.
    fn hint(title: &str, message: impl Into<String>, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::{notification::Notification, WindowExt as _};
        window.push_notification(Notification::info(message.into()).title(title.to_owned()), cx);
    }

    /// The Java / Kotlin import style of this file, for refactorings.
    fn jvm_style(&self) -> Option<(crate::index::lang::Lang, crate::domain::imports::ImportStyle)> {
        let lang = crate::index::lang::Lang::from_path(&self.path)?;
        Some((lang, crate::infra::index_code_model::IndexCodeModel::import_style(lang)?))
    }

    fn introduce_variable_action(&mut self, _: &IntroduceVariable, window: &mut Window, cx: &mut Context<Self>) {
        self.introduce(crate::ui::introduce_dialog::Introduce::Variable, window, cx);
    }

    /// Extract Method / Function (Ctrl+Alt+M): the selected statements or
    /// expression into a new private method after this one, through the
    /// dialog; the new method's name selected after.
    fn extract_method_action(&mut self, _: &ExtractMethod, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::imports::ImportStyle;
        if self.read_only() {
            return;
        }
        let Some((lang, style)) = self.jvm_style() else { return self.server_refactor(crate::index::lsp::ServerRefactor::ExtractFunction, window, cx) };
        let title = if style == ImportStyle::Java { "Extract Method" } else { "Extract Function" };
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        let index = self.code_index.as_ref().map(|i| i.read(cx).index.clone());
        let planned = {
            use crate::index::kotlin_types::{it_lambda, smart_cast_at, type_ending};
            let index = index.as_ref().and_then(|i| i.read().ok());
            let infer = crate::index::extract_method::Inference {
                ty: &|end| type_ending(index.as_deref()?, &text, end),
                it: &|at| it_lambda(index.as_deref()?, &text, at),
                cast: &|range| smart_cast_at(index.as_deref()?, &text, range).map(|c| c.0),
            };
            crate::index::extract_method::plan_with(lang, &text, selection, &infer)
        };
        let plan = match planned {
            Ok(plan) => plan,
            Err(message) => return Self::hint(title, format!("Cannot perform refactoring.\n{message}"), window, cx),
        };
        let editor = cx.entity().downgrade();
        let dialog_plan = plan.clone();
        crate::ui::extract_method_dialog::open(style, dialog_plan, move |request, window, cx| {
            let Some(this) = editor.upgrade() else { return };
            let text = this.read(cx).text(cx);
            // One edit: the selection, the duplicates taken, the new method.
            let apply = {
                let (editor, plan, request, text) = (editor.clone(), plan.clone(), request.clone(), text.clone());
                // The classes the Kotlin signature names and the file doesn't import.
                let imports: Vec<String> = match index.as_ref().and_then(|i| i.read().ok()).filter(|_| style == ImportStyle::Kotlin) {
                    Some(index) => {
                        let types = request.parameters.iter().map(|(_, ty)| ty.as_str()).chain(plan.output.as_ref().map(|o| o.ty()));
                        crate::index::kotlin_types::imports(&index, ImportStyle::Kotlin, &text, &types.collect::<Vec<_>>().join(", "))
                    }
                    None => Vec::new(),
                };
                move |duplicates: &[crate::domain::extract_method::Duplicate], window: &mut Window, cx: &mut gpui_kit::App| {
                    editor
                        .update(cx, |this, cx| {
                            if this.text(cx) != text {
                                return;
                            }
                            let unit = crate::domain::surround::indent_unit(&text);
                            match crate::domain::extract_method::extract(style, &text, &plan, &request, &unit, duplicates) {
                                Err(message) => Self::hint(title, message, window, cx),
                                Ok(done) => {
                                    let (range, new, shift) = with_imports(style, &text, done.range.clone(), &done.text, &imports);
                                    this.state.update(cx, |state, cx| {
                                        state.set_selected_range(range, cx);
                                        state.replace(&new, window, cx);
                                        state.set_selected_range(done.select.start + shift..done.select.end + shift, cx);
                                    })
                                }
                            }
                        })
                        .ok();
                }
            };
            // IntelliJ's duplicates: the same code elsewhere in the file can
            // become the call too.
            // With a parameter not passed, a duplicate's value for it would be lost.
            let duplicates = if request.skipped.is_empty() { crate::index::extract_method::duplicates(lang, &text, &plan, request.is_static) } else { Vec::new() };
            if duplicates.is_empty() {
                return apply(&[], window, cx);
            }
            let n = duplicates.len();
            let message = if n == 1 {
                "Junction found 1 code fragment in this file that can be replaced with a call to the extracted method. Replace it?".to_owned()
            } else {
                format!("Junction found {n} code fragments in this file that can be replaced with a call to the extracted method. Replace them?")
            };
            let details = duplicates
                .iter()
                .map(|d| {
                    let line = text[..d.range.start].matches('\n').count() + 1;
                    format!("line {line}: {}", text[d.range.clone()].lines().next().unwrap_or_default().trim())
                })
                .collect();
            let apply = std::rc::Rc::new(apply);
            let skip: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new({
                let apply = apply.clone();
                move |window, cx| apply(&[], window, cx)
            });
            let replace: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |window, cx| apply(&duplicates, window, cx));
            // After the Extract dialog closes.
            window.defer(cx, move |window, cx| crate::ui::dialogs::choose(title, message, details, "Cancel", vec![("Skip", skip), ("Replace", replace)], window, cx));
        }, window, cx);
    }

    /// Introduce Parameter (Ctrl+Alt+P): the selected expression becomes
    /// the function's new last parameter; its calls in the project pass
    /// the expression (or, in Kotlin, it's the parameter's default value).
    fn introduce_parameter_action(&mut self, _: &IntroduceParameter, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::introduce_parameter::{apply, call_edit_at, edits};
        use crate::index::introduce_parameter::{call_sites, plan_with};
        use crate::index::lang::Lang;
        use crate::infra::project_files::DiskFiles;
        use crate::usecase::update_calls;
        const TITLE: &str = "Introduce Parameter";
        let Some((lang, style)) = self.jvm_style().filter(|_| !self.read_only()) else { return };
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        let (mut plan, source) = match plan_with(lang, &text, selection, &|n| self.class_texts(n, false, cx)) {
            Ok(found) => found,
            Err(message) => return Self::hint(TITLE, format!("Cannot perform refactoring.\n{message}"), window, cx),
        };
        if plan.ty.is_empty() {
            plan.ty = self.kotlin_type(&text, plan.occurrences[plan.selected].clone(), cx).map(|t| t.ty).unwrap_or_default();
        }
        let plan = plan;
        let suggestions = crate::domain::introduce_variable::suggest_names(style, &source, &|n| plan.taken.iter().any(|t| t == n) || plan.params.iter().any(|p| p == n));
        let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(|r| r.to_path_buf()));
        let own = self.path.clone();
        // The calls here (not inside what's replaced) and in the project's other Kotlin / Java files.
        let in_occurrence = |c: &crate::domain::introduce_parameter::CallSite| plan.occurrences.iter().any(|o| o.start <= c.args_close && c.args_close < o.end);
        let name_at = text[..plan.params_close.min(text.len())].rfind(&format!("{}(", plan.function)).unwrap_or(plan.params_close);
        let ours = self.our_calls(&text, name_at, &plan.function, cx);
        let here: Vec<_> = ours.keep(&own, &text, call_sites(lang, &text, &plan.function, plan.params.len())).into_iter().filter(|c| !in_occurrence(c)).collect();
        let (function, params) = (plan.function.clone(), plan.params.len());
        let files = root.clone().map(|root| DiskFiles { root, repository: None });
        let task = cx.background_spawn(async move {
            let Some(root) = root else { return Vec::new() };
            let files = DiskFiles { root, repository: None };
            update_calls::find(&files, &own, &function, &|path, text| ours.keep(path, text, Lang::from_path(path).map(|lang| call_sites(lang, text, &function, params)).unwrap_or_default()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let elsewhere = task.await;
            this.update_in(cx, |_, window, cx| {
                let editor = cx.entity().downgrade();
                let calls = here.len() + elsewhere.iter().map(|f| f.calls.len()).sum::<usize>();
                let dialog_plan = plan.clone();
                crate::ui::introduce_parameter_dialog::open(style, dialog_plan, suggestions, calls, move |request, window, cx| {
                    editor
                        .update(cx, |this, cx| {
                            if this.text(cx) != text {
                                return Self::hint(TITLE, "The file changed; try again", window, cx);
                            }
                            let changes = match edits(style, &plan, &here, &request) {
                                Ok(changes) => changes,
                                Err(message) => return Self::hint(TITLE, message, window, cx),
                            };
                            // The caret where the selected occurrence was.
                            let at = plan.occurrences[plan.selected].start;
                            let caret = changes.iter().filter(|(r, _)| r.start < at).fold(at as isize, |c, (r, s)| c + s.len() as isize - r.len() as isize) as usize;
                            let new = apply(&text, changes);
                            this.replace_text(&text, &new, caret, window, cx);
                            // The other files' calls, unless the value is a default or an overload delegates.
                            let written = match (&files, request.keeps_calls()) {
                                (Some(files), false) => update_calls::rewrite(files, &elsewhere, &|f| {
                                    let place = crate::domain::introduce_parameter::CallPlace::elsewhere(&f.text);
                                    f.calls.iter().filter_map(|c| call_edit_at(&plan, c, &request.name, request.getters, &place)).collect()
                                }),
                                _ => Vec::new(),
                            };
                            if !written.is_empty() {
                                cx.emit(FileEditorEvent::FilesWritten(written));
                            }
                        })
                        .ok();
                }, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The calls of the function named at `name_at` here, not of others of its name.
    fn our_calls(&self, text: &str, name_at: usize, name: &str, cx: &gpui_kit::App) -> crate::index::introduce_parameter::OurCalls {
        crate::index::introduce_parameter::OurCalls {
            index: self.code_index.as_ref().map(|i| i.read(cx).index.clone()),
            declaration: self.path.clone(),
            line: text[..name_at.min(text.len())].matches('\n').count() as u32,
            name: name.to_owned(),
        }
    }

    /// Change Signature (Ctrl+F6): the function at the caret's name, return
    /// type and parameters through the dialog; the declaration, its body's
    /// uses of renamed parameters and the calls in the project follow.
    fn change_signature_action(&mut self, _: &ChangeSignature, window: &mut Window, cx: &mut Context<Self>) {
        const TITLE: &str = "Change Signature";
        let Some((lang, style)) = self.jvm_style().filter(|_| !self.read_only()) else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        let signature = match crate::index::change_signature::signature_at(lang, &text, offset) {
            Ok(s) => s,
            Err(message) => return Self::hint(TITLE, message, window, cx),
        };
        self.signature_change(lang, style, text, signature, window, cx, |change, window, cx| {
            let editor = cx.entity().downgrade();
            let calls = change.calls();
            crate::ui::change_signature_dialog::open(change.style, change.signature.clone(), calls, move |request, window, cx| {
                editor.update(cx, |this, cx| change.apply(this, TITLE, &request, window, cx)).ok();
            }, window, cx);
        });
    }

    /// Finds what a change of `signature` touches besides its declaration
    /// (its calls here and elsewhere, the overrides), then hands it to `then`.
    fn signature_change(
        &mut self,
        lang: crate::index::lang::Lang,
        style: crate::domain::imports::ImportStyle,
        text: String,
        signature: crate::domain::change_signature::Signature,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(SignatureChange, &mut Window, &mut Context<Self>) + 'static,
    ) {
        use crate::index::introduce_parameter::call_sites;
        use crate::index::lang::Lang;
        use crate::infra::project_files::DiskFiles;
        use crate::usecase::update_calls;
        let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(|r| r.to_path_buf()));
        let own = self.path.clone();
        let name = signature.name.clone();
        let ours = self.our_calls(&text, signature.name_range.start, &name, cx);
        let here = ours.keep(&own, &text, call_sites(lang, &text, &name, signature.params.len()));
        let params = signature.params.len();
        let files = root.clone().map(|root| DiskFiles { root, repository: None });
        let task = cx.background_spawn({
            let (name, own, own_text) = (name.clone(), own.clone(), text.clone());
            async move {
                let Some(root) = root else { return (Vec::new(), Vec::new()) };
                // The overriding (and overridden) declarations, with as many parameters.
                let mut overrides = Vec::new();
                for (path, line, col) in ours.overrides() {
                    let Some(lang) = Lang::from_path(&path) else { continue };
                    // This file as edited; others as on disk.
                    let read = if path == own { Ok(own_text.clone()) } else { std::fs::read_to_string(root.join(&path)) };
                    let Ok(text) = read else { continue };
                    let Some(at) = crate::domain::rename::offset_of(&text, line, col) else { continue };
                    if let Some(other) = crate::index::change_signature::signature_at(lang, &text, at).ok().filter(|o| o.name == name && o.params.len() == params) {
                        overrides.push((path, text, other));
                    }
                }
                let files = DiskFiles { root, repository: None };
                let calls = update_calls::find(&files, &own, &name, &|path, text| ours.keep(path, text, Lang::from_path(path).map(|lang| call_sites(lang, text, &name, params)).unwrap_or_default()));
                (calls, overrides)
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let (elsewhere, overrides) = task.await;
            this.update_in(cx, |_, window, cx| then(SignatureChange { style, text, signature, own, here, elsewhere, overrides, files }, window, cx)).ok();
        })
        .detach();
    }

    /// Inline Function, as IntelliJ's dialog: Inline All and Remove (every
    /// call in the project becomes the function's body, the declaration
    /// goes) or, invoked on a call, Inline This Only.
    pub(super) fn inline_function(&mut self, lang: crate::index::lang::Lang, text: String, offset: usize, plan: crate::domain::introduce_parameter::ParameterPlan, declaration: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::inline_function::{call_edit, edits, inline_calls};
        use crate::domain::introduce_parameter::apply;
        use crate::index::introduce_parameter::call_sites;
        use crate::index::lang::Lang;
        use crate::infra::project_files::DiskFiles;
        use crate::usecase::update_calls;
        const TITLE: &str = "Inline Function";
        let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(|r| r.to_path_buf()));
        let own = self.path.clone();
        let (function, params) = (plan.function.clone(), plan.params.len());
        let name_at = crate::domain::inline_function::name_in(&text, declaration.clone(), &function);
        let ours = self.our_calls(&text, name_at, &function, cx);
        let here = ours.keep(&own, &text, call_sites(lang, &text, &function, params));
        // Invoked on a call (not the declaration): that one can go alone.
        let this_call = here.iter().find(|c| c.name_range.start <= offset && offset <= c.name_range.end && !declaration.contains(&offset)).cloned();
        let files = root.clone().map(|root| DiskFiles { root, repository: None });
        let own_path = own.clone();
        let task = cx.background_spawn(async move {
            let Some(root) = root else { return Vec::new() };
            let files = DiskFiles { root, repository: None };
            update_calls::find(&files, &own, &function, &|path, text| ours.keep(path, text, Lang::from_path(path).map(|lang| call_sites(lang, text, &function, params)).unwrap_or_default()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let elsewhere = task.await;
            this.update_in(cx, |_, window, cx| {
                let calls = here.iter().filter(|c| !(declaration.start <= c.name_range.start && c.name_range.end <= declaration.end)).count() + elsewhere.iter().map(|f| f.calls.len()).sum::<usize>();
                let editor = cx.entity().downgrade();
                let message = format!("Function {}() has {calls} usages.", plan.function);
                let mut options: Vec<(&'static str, std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>)> = Vec::new();
                if let Some(call) = this_call {
                    let (editor, plan, text) = (editor.clone(), plan.clone(), text.clone());
                    options.push(("Inline This Only", std::rc::Rc::new(move |window, cx| {
                        editor
                            .update(cx, |this, cx| {
                                if this.text(cx) != text {
                                    return Self::hint(TITLE, "The file changed; try again", window, cx);
                                }
                                match call_edit(&plan, &text, &call) {
                                    Ok((range, body)) => {
                                        let new = apply(&text, vec![(range.clone(), body)]);
                                        this.replace_text(&text, &new, range.start, window, cx);
                                    }
                                    Err(message) => Self::hint(TITLE, message, window, cx),
                                }
                            })
                            .ok();
                    })));
                }
                // Preview: the calls in the Find window; Do Refactor inlines the
                // ones kept, and only with all of them does the declaration go.
                let own_calls: Vec<_> = here.iter().filter(|c| !(declaration.start <= c.name_range.start && c.name_range.end <= declaration.end)).cloned().collect();
                let mut occurrences: Vec<crate::domain::rename::Occurrence> = own_calls.iter().map(|c| preview_row(&own_path, &text, c.name_range.start)).collect();
                occurrences.extend(elsewhere.iter().flat_map(|f| f.calls.iter().map(|c| preview_row(&f.path, &f.text, c.name_range.start))));
                let preview = {
                    let (editor, plan, text, own, own_calls, elsewhere, files) = (editor.clone(), plan.clone(), text.clone(), own_path.clone(), own_calls.clone(), elsewhere.clone(), files.clone());
                    let total = occurrences.len();
                    let header = format!("Inline function {}() — {}", plan.function, if total == 1 { "1 usage".to_owned() } else { format!("{total} usages") });
                    let word = plan.function.clone();
                    move |all: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>| -> (String, String, Vec<crate::domain::rename::Occurrence>, std::rc::Rc<dyn Fn(Vec<crate::domain::rename::Occurrence>, &mut Window, &mut gpui_kit::App)>) {
                        let run = std::rc::Rc::new(move |kept: Vec<crate::domain::rename::Occurrence>, window: &mut Window, cx: &mut gpui_kit::App| {
                            if kept.len() == total {
                                return all(window, cx);
                            }
                            let keeps = |path: &str, t: &str, at: usize| kept.iter().any(|o| o.path == path && o.line == t[..at].matches('\n').count() as u32);
                            editor
                                .update(cx, |this, cx| {
                                    if this.text(cx) != text {
                                        return Self::hint(TITLE, "The file changed; try again", window, cx);
                                    }
                                    let mut changes = Vec::new();
                                    for call in own_calls.iter().filter(|c| keeps(&own, &text, c.name_range.start)) {
                                        match call_edit(&plan, &text, call) {
                                            Ok(edit) => changes.push(edit),
                                            Err(message) => return Self::hint(TITLE, message, window, cx),
                                        }
                                    }
                                    if !changes.is_empty() {
                                        let at = changes[0].0.start;
                                        let new = apply(&text, changes);
                                        this.replace_text(&text, &new, at.min(new.len()), window, cx);
                                    }
                                    let written = files.as_ref().map_or_else(Vec::new, |files| {
                                        update_calls::rewrite(files, &elsewhere, &|f| f.calls.iter().filter(|c| keeps(&f.path, &f.text, c.name_range.start)).filter_map(|c| call_edit(&plan, &f.text, c).ok()).collect())
                                    });
                                    if !written.is_empty() {
                                        cx.emit(FileEditorEvent::FilesWritten(written));
                                    }
                                })
                                .ok();
                        });
                        (word, header, occurrences, run)
                    }
                };
                let editor_for_preview = editor.clone();
                let inline_all: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |window, cx| {
                    editor
                        .update(cx, |this, cx| {
                            if this.text(cx) != text {
                                return Self::hint(TITLE, "The file changed; try again", window, cx);
                            }
                            // Every call must inline before anything is written.
                            let changes = match edits(&plan, &text, declaration.clone(), &here) {
                                Ok(changes) => changes,
                                Err(message) => return Self::hint(TITLE, message, window, cx),
                            };
                            if let Some(message) = elsewhere.iter().find_map(|f| inline_calls(&plan, &f.text, &f.calls).err()) {
                                return Self::hint(TITLE, message, window, cx);
                            }
                            let new = apply(&text, changes);
                            this.replace_text(&text, &new, declaration.start.min(new.len()), window, cx);
                            let written = files.as_ref().map_or_else(Vec::new, |files| {
                                update_calls::rewrite(files, &elsewhere, &|f| f.calls.iter().filter_map(|c| call_edit(&plan, &f.text, c).ok()).collect())
                            });
                            if !written.is_empty() {
                                cx.emit(FileEditorEvent::FilesWritten(written));
                            }
                        })
                        .ok();
                });
                let (word, header, occurrences, run) = preview(inline_all.clone());
                options.push(("Preview", std::rc::Rc::new(move |_, cx| {
                    let (word, header, occurrences, run) = (word.clone(), header.clone(), occurrences.clone(), run.clone());
                    editor_for_preview.update(cx, |_, cx| cx.emit(FileEditorEvent::PreviewRefactoring { word, header, occurrences, run })).ok();
                })));
                options.push(("Inline All and Remove", inline_all));
                crate::ui::dialogs::choose(TITLE, message, Vec::new(), "Cancel", options, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Inline Property / Field: the references (this one only, when on
    /// one) become the initializer; with all of them, the declaration goes.
    /// The project's other files are searched first; a reference that can't
    /// be told apart stops it.
    pub(super) fn inline_field(&mut self, lang: crate::index::lang::Lang, text: String, field: crate::index::inline_field::Field, on: Option<crate::index::inline_field::Reference>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::introduce_parameter::apply;
        use crate::index::inline_field::{References, edits, references};
        use crate::index::lang::Lang;
        use crate::infra::project_files::DiskFiles;
        use crate::usecase::project_edits;
        let title = format!("Inline {}", field.kind);
        // `other.name`: the index's Go to Declaration tells whether it's this one.
        let index = self.code_index.as_ref().map(|i| i.read(cx).index.clone());
        let line = text[..field.name_range.start].matches('\n').count() as u32;
        let mut here = references(lang, &text, &field, true);
        here.resolve_in(index.as_ref().and_then(|i| i.read().ok()).as_deref(), &self.path, line, &field.name, &self.path, &text);
        if let Some(&at) = here.unresolved.first() {
            let line = text[..at].matches('\n').count() + 1;
            return Self::hint(&title, format!("Cannot inline {} {}: the reference on line {line} can't be followed.", field.kind.to_lowercase(), field.name), window, cx);
        }
        let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(|r| r.to_path_buf()));
        let own = self.path.clone();
        let own_path = own.clone();
        let files = root.clone().map(|root| DiskFiles { root, repository: None });
        let task = cx.background_spawn({
            let field = field.clone();
            async move {
                let Some(root) = root else { return Vec::new() };
                let files = DiskFiles { root, repository: None };
                let declaration = own.clone();
                project_edits::scan(&files, &own, &field.name, &|path, text| {
                    let mut found = references(Lang::from_path(path)?, text, &field, false);
                    found.resolve_in(index.as_ref().and_then(|i| i.read().ok()).as_deref(), &declaration, line, &field.name, path, text);
                    (!found.refs.is_empty() || !found.imports.is_empty() || !found.unresolved.is_empty()).then_some(found)
                })
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let elsewhere: Vec<project_edits::FileChange<References>> = task.await;
            this.update_in(cx, |_, window, cx| {
                if let Some(file) = elsewhere.iter().find(|f| !f.found.unresolved.is_empty()) {
                    let line = file.text[..file.found.unresolved[0]].matches('\n').count() + 1;
                    return Self::hint(&title, format!("Cannot inline {} {}: the reference at {}:{line} can't be followed.", field.kind.to_lowercase(), field.name, file.path), window, cx);
                }
                let others: usize = elsewhere.iter().map(|f| f.found.refs.len()).sum();
                if others > 0 && !field.portable {
                    let file = &elsewhere.iter().find(|f| !f.found.refs.is_empty()).unwrap().path;
                    return Self::hint(&title, format!("Cannot inline {} {} into {file}: its initializer names things that may mean something else there.", field.kind.to_lowercase(), field.name), window, cx);
                }
                let usages = here.refs.len() + others;
                let editor = cx.entity().downgrade();
                let mut options: Vec<(&'static str, std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>)> = Vec::new();
                if let Some(reference) = on.clone() {
                    let (editor, field, text, title) = (editor.clone(), field.clone(), text.clone(), title.clone());
                    options.push(("Inline This Only", std::rc::Rc::new(move |window, cx| {
                        editor
                            .update(cx, |this, cx| {
                                if this.text(cx) != text {
                                    return Self::hint(&title, "The file changed; try again", window, cx);
                                }
                                let one = References { refs: vec![reference.clone()], ..Default::default() };
                                let new = apply(&text, edits(&field, &one));
                                this.replace_text(&text, &new, reference.range.start, window, cx);
                            })
                            .ok();
                    })));
                }
                let message = format!("{} {} has {usages} usages.", field.kind, field.name);
                let dialog_title = title.clone();
                // Preview: the references in the Find window; Do Refactor inlines
                // the ones kept, and only with all of them does the declaration go.
                let own_refs: Vec<_> = here.refs.iter().filter(|r| r.range.end <= field.declaration.start || r.range.start >= field.declaration.end).cloned().collect();
                let mut occurrences: Vec<crate::domain::rename::Occurrence> = own_refs.iter().map(|r| preview_row(&own_path, &text, r.range.start)).collect();
                occurrences.extend(elsewhere.iter().flat_map(|f| f.found.refs.iter().map(|r| preview_row(&f.path, &f.text, r.range.start))));
                let partial = {
                    let (editor, field, text, title, own_path, elsewhere, files) = (editor.clone(), field.clone(), text.clone(), title.clone(), own_path.clone(), elsewhere.clone(), files.clone());
                    move |kept: &[crate::domain::rename::Occurrence], window: &mut Window, cx: &mut gpui_kit::App| {
                        let keeps = |path: &str, t: &str, at: usize| kept.iter().any(|o| o.path == path && o.line == t[..at].matches('\n').count() as u32);
                        editor
                            .update(cx, |this, cx| {
                                if this.text(cx) != text {
                                    return Self::hint(&title, "The file changed; try again", window, cx);
                                }
                                let mine = References { refs: own_refs.iter().filter(|r| keeps(&own_path, &text, r.range.start)).cloned().collect(), ..Default::default() };
                                if let Some(first) = mine.refs.first() {
                                    let at = first.range.start;
                                    let new = apply(&text, edits(&field, &mine));
                                    this.replace_text(&text, &new, at.min(new.len()), window, cx);
                                }
                                let written = files.as_ref().map_or_else(Vec::new, |files| {
                                    project_edits::write(files, &elsewhere, &|f| edits(&field, &References { refs: f.found.refs.iter().filter(|r| keeps(&f.path, &f.text, r.range.start)).cloned().collect(), ..Default::default() }))
                                });
                                if !written.is_empty() {
                                    cx.emit(FileEditorEvent::FilesWritten(written));
                                }
                            })
                            .ok();
                    }
                };
                let preview_header = format!("Inline {} {} — {}", field.kind.to_lowercase(), field.name, if occurrences.len() == 1 { "1 usage".to_owned() } else { format!("{} usages", occurrences.len()) });
                let (preview_word, preview_editor) = (field.name.clone(), editor.clone());
                let inline_all: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |window, cx| {
                    editor
                        .update(cx, |this, cx| {
                            if this.text(cx) != text {
                                return Self::hint(&title, "The file changed; try again", window, cx);
                            }
                            let mut changes = edits(&field, &here);
                            changes.retain(|(r, _)| r.end <= field.declaration.start || r.start >= field.declaration.end);
                            changes.push((field.declaration.clone(), String::new()));
                            let new = apply(&text, changes);
                            this.replace_text(&text, &new, field.declaration.start.min(new.len()), window, cx);
                            let written = files.as_ref().map_or_else(Vec::new, |files| project_edits::write(files, &elsewhere, &|f| edits(&field, &f.found)));
                            if !written.is_empty() {
                                cx.emit(FileEditorEvent::FilesWritten(written));
                            }
                        })
                        .ok();
                });
                let total = occurrences.len();
                let run: std::rc::Rc<dyn Fn(Vec<crate::domain::rename::Occurrence>, &mut Window, &mut gpui_kit::App)> = {
                    let all = inline_all.clone();
                    std::rc::Rc::new(move |kept, window, cx| if kept.len() == total { all(window, cx) } else { partial(&kept, window, cx) })
                };
                options.push(("Preview", std::rc::Rc::new(move |_, cx| {
                    let (word, header, occurrences, run) = (preview_word.clone(), preview_header.clone(), occurrences.clone(), run.clone());
                    preview_editor.update(cx, |_, cx| cx.emit(FileEditorEvent::PreviewRefactoring { word, header, occurrences, run })).ok();
                })));
                options.push(("Inline All and Remove", inline_all));
                crate::ui::dialogs::choose(dialog_title, message, Vec::new(), "Cancel", options, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Safe Delete (Alt+Delete): the declaration at the caret goes when
    /// nothing uses it; with usages, IntelliJ's "Usages Detected" offers to
    /// view them or delete anyway.
    fn safe_delete(&mut self, _: &editing::SafeDelete, window: &mut Window, cx: &mut Context<Self>) {
        const TITLE: &str = "Safe Delete";
        let Some(lang) = crate::index::lang::Lang::from_path(&self.path).filter(|_| !self.read_only()) else { return };
        let text = self.text(cx);
        let offset = self.state.read(cx).cursor();
        // A parameter: out of the declaration and every call, as Change Signature would.
        if let Some((_, style)) = self.jvm_style() {
            if let Ok(signature) = crate::index::change_signature::signature_at(lang, &text, offset) {
                if let Some(ix) = signature.params.iter().position(|p| p.name_range.start <= offset && offset <= p.name_range.end) {
                    return self.safe_delete_parameter(lang, style, text, signature, ix, window, cx);
                }
            }
        }
        let Some(decl) = crate::index::safe_delete::declaration_at(lang, &text, offset) else {
            return Self::hint(TITLE, "Cannot perform refactoring. Caret should be positioned at the name of element to be deleted.", window, cx);
        };
        let Some(index) = self.code_index.clone() else { return };
        let task = index.read(cx).usages(self.path.clone(), text.clone(), decl.name_offset, cx);
        // IntelliJ's "Search in comments and strings", on by default.
        let mentions = index.read(cx).text_occurrences(decl.name.clone(), cx);
        let path = self.path.clone();
        cx.spawn_in(window, async move |this, cx| {
            let (_, usages) = task.await;
            // Uses outside the declaration itself (a recursive call isn't one).
            let first = text[..decl.lines.start].matches('\n').count() as u32;
            let last = first + text[decl.lines.clone()].trim_end_matches('\n').matches('\n').count() as u32;
            let mut mentions = mentions.await;
            mentions.retain(|o| !(o.path == path && (first..=last).contains(&o.line)));
            // Imports and plain field writes go with it (IntelliJ's safe usages).
            let (safe, unsafe_uses): (Vec<_>, Vec<_>) = usages
                .into_iter()
                .filter(|u| u.group != "Declarations" && u.group != crate::index::usage_types::COMMENT && !(u.path == path && (first..=last).contains(&u.line)))
                .partition(|u| crate::index::safe_delete::safe_use(decl.kind, &decl.name, &u.text).is_some());
            let mut uses: Vec<String> = unsafe_uses.iter().map(|u| format!("{}:{}", u.path, u.line + 1)).collect();
            // Several uses on one line are listed once.
            uses.dedup();
            let imports = safe.iter().filter(|u| crate::index::safe_delete::safe_use(decl.kind, &decl.name, &u.text) == Some(crate::index::safe_delete::SafeUse::Import)).count();
            let assignments = safe.len() - imports;
            let safe: Vec<(String, u32, String)> = safe.into_iter().map(|u| (u.path, u.line, u.text)).collect();
            this.update_in(cx, |_, window, cx| {
                let editor = cx.entity().downgrade();
                // The file's only class goes with its file, as IntelliJ's.
                let mut rest = text.clone();
                rest.replace_range(decl.lines.clone(), "");
                let file_goes = matches!(decl.kind, "Class" | "Object") && crate::index::safe_delete::only_header(&rest);
                let delete: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = {
                    let (editor, text, lines, safe, kind, name, own) = (editor.clone(), text.clone(), decl.lines.clone(), safe.clone(), decl.kind, decl.name.clone(), path.clone());
                    std::rc::Rc::new(move |window, cx| {
                        editor
                            .update(cx, |this, cx| {
                                use crate::index::safe_delete::{line_range, safe_use, without};
                                if this.text(cx) != text {
                                    return Self::hint(TITLE, "The file changed; try again", window, cx);
                                }
                                // A safe use's line, if it still holds it.
                                let line_of = |text: &str, line: u32, was: &str| line_range(text, line).filter(|r| text[r.clone()].trim() == was.trim() && safe_use(kind, &name, was).is_some());
                                // The other files' safe uses, from disk.
                                let root = this.code_index.as_ref().and_then(|i| i.read(cx).root().map(|r| r.to_path_buf()));
                                let mut others: Vec<&str> = safe.iter().map(|(p, _, _)| p.as_str()).filter(|p| *p != own).collect();
                                others.sort();
                                others.dedup();
                                let mut written = Vec::new();
                                if let Some(root) = root {
                                    use crate::domain::project_files::ProjectFiles;
                                    let files = crate::infra::project_files::DiskFiles { root, repository: None };
                                    for other in others {
                                        let Ok(old) = files.read(other) else { continue };
                                        let ranges: Vec<_> = safe.iter().filter(|(p, _, _)| p == other).filter_map(|(_, l, was)| line_of(&old, *l, was)).collect();
                                        if !ranges.is_empty() && files.write(other, &without(&old, ranges)).is_ok() {
                                            written.push(other.to_owned());
                                        }
                                    }
                                }
                                if !written.is_empty() {
                                    cx.emit(FileEditorEvent::FilesWritten(written));
                                }
                                if file_goes {
                                    if let Err(e) = std::fs::remove_file(this.repository.root().join(&this.own)) {
                                        return Self::hint(TITLE, format!("Cannot delete the file: {e}"), window, cx);
                                    }
                                    cx.emit(FileEditorEvent::FilesChanged);
                                    cx.emit(FileEditorEvent::Deleted);
                                    return;
                                }
                                let assignments: Vec<_> = safe.iter().filter(|(p, _, _)| *p == own).filter_map(|(_, l, was)| line_of(&text, *l, was)).collect();
                                // The caret where the declaration was.
                                let before: usize = assignments.iter().filter(|r| r.end <= lines.start).map(|r| r.len()).sum();
                                let mut ranges = assignments.clone();
                                ranges.push(lines.clone());
                                let new = without(&text, ranges.clone());
                                this.replace_text(&text, &new, (lines.start - before).min(new.len()), window, cx);
                                // A constructor parameter that only set it: offered for deletion next, as IntelliJ.
                                if let Some((lang, style)) = this.jvm_style().filter(|_| kind == "Field") {
                                    if let Some((signature, ix)) = crate::index::safe_delete::freed_parameter(lang, &text, &new, &assignments, &ranges) {
                                        this.safe_delete_parameter(lang, style, new, signature, ix, window, cx);
                                    }
                                }
                            })
                            .ok();
                    })
                };
                let what = format!("{} '{}'", decl.kind.to_lowercase(), decl.name);
                // Only mentions in comments and strings: IntelliJ previews them
                // and Do Refactor deletes the declaration, leaving them as they are.
                if uses.is_empty() && !mentions.is_empty() {
                    let n = mentions.len();
                    let header = format!("Safe Delete {what} — {n} occurrence{} in comments and strings", if n == 1 { "" } else { "s" });
                    let run: std::rc::Rc<dyn Fn(Vec<crate::domain::rename::Occurrence>, &mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |_, window, cx| delete(window, cx));
                    cx.emit(FileEditorEvent::PreviewRefactoring { word: decl.name.clone(), header, occurrences: mentions, run });
                    return;
                }
                if uses.is_empty() {
                    let file = path.rsplit('/').next().unwrap_or(&path);
                    let mut message = if file_goes { format!("Delete {what}? Its file {file} is deleted too.") } else { format!("Delete {what}?") };
                    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
                    let going = match (imports, assignments) {
                        (0, 0) => String::new(),
                        (i, 0) => plural(i, "import"),
                        (0, a) => plural(a, "assignment"),
                        (i, a) => format!("{} and {}", plural(i, "import"), plural(a, "assignment")),
                    };
                    if !going.is_empty() {
                        message.push_str(&format!(" {going} {} with it.", if imports + assignments == 1 { "goes" } else { "go" }));
                    }
                    crate::ui::dialogs::choose(TITLE, message, Vec::new(), "Cancel", vec![("Delete", delete)], window, cx);
                    return;
                }
                let n = uses.len();
                let view: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = {
                    let (text, offset) = (text.clone(), decl.name_offset);
                    std::rc::Rc::new(move |_, cx| {
                        editor.update(cx, |_, cx| cx.emit(FileEditorEvent::FindUsages { text: text.clone(), offset })).ok();
                    })
                };
                let message = format!("{} '{}' has {n} usage{} that {} not safe to delete.", decl.kind, decl.name, if n == 1 { "" } else { "s" }, if n == 1 { "is" } else { "are" });
                crate::ui::dialogs::choose("Usages Detected", message, uses, "Cancel", vec![("Delete Anyway", delete), ("View Usages", view)], window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Safe Delete of a parameter, as IntelliJ: refused while the body uses
    /// it (or it's a constructor's property); otherwise it goes from the
    /// declaration, the overrides and every call.
    fn safe_delete_parameter(&mut self, lang: crate::index::lang::Lang, style: crate::domain::imports::ImportStyle, text: String, signature: crate::domain::change_signature::Signature, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::change_signature::{NewParam, SignatureRequest};
        const TITLE: &str = "Safe Delete";
        let param = signature.params[ix].clone();
        if param.property {
            return Self::hint(TITLE, format!("Property '{}' is used beyond the constructor; delete its uses first", param.name), window, cx);
        }
        if !param.uses.is_empty() {
            let lines: Vec<String> = param.uses.iter().map(|r| format!("{}:{}", self.path, text[..r.start].matches('\n').count() + 1)).collect();
            let n = lines.len();
            let message = format!("Parameter '{}' has {n} usage{} that {} not safe to delete.", param.name, if n == 1 { "" } else { "s" }, if n == 1 { "is" } else { "are" });
            return crate::ui::dialogs::choose("Usages Detected", message, lines, "Cancel", Vec::new(), window, cx);
        }
        let request = SignatureRequest {
            name: signature.name.clone(),
            return_type: signature.return_type.clone(),
            params: signature.params.iter().enumerate().filter(|(i, _)| *i != ix).map(|(i, p)| NewParam { old: Some(i), name: p.name.clone(), ty: p.ty.clone(), value: String::new() }).collect(),
            visibility: None,
            delegate: false,
            throws: None,
        };
        self.signature_change(lang, style, text, signature, window, cx, move |change, window, cx| {
            // An override using it can't lose it either.
            let used: Vec<String> = change
                .overrides
                .iter()
                .flat_map(|(path, text, other)| other.params.get(ix).into_iter().flat_map(|p| p.uses.iter()).map(move |r| format!("{path}:{}", text[..r.start].matches('\n').count() + 1)))
                .collect();
            if !used.is_empty() {
                let n = used.len();
                let message = format!("Parameter '{}' has {n} usage{} in overriding methods that {} not safe to delete.", param.name, if n == 1 { "" } else { "s" }, if n == 1 { "is" } else { "are" });
                return crate::ui::dialogs::choose("Usages Detected", message, used, "Cancel", Vec::new(), window, cx);
            }
            let editor = cx.entity().downgrade();
            let calls = change.calls();
            let delete: std::rc::Rc<dyn Fn(&mut Window, &mut gpui_kit::App)> = std::rc::Rc::new(move |window, cx| {
                editor.update(cx, |this, cx| change.apply(this, TITLE, &request, window, cx)).ok();
            });
            let message = match calls {
                0 => format!("Delete parameter '{}'?", param.name),
                n => format!("Delete parameter '{}'? Its argument goes from {n} call{}.", param.name, if n == 1 { "" } else { "s" }),
            };
            crate::ui::dialogs::choose(TITLE, message, Vec::new(), "Cancel", vec![("Delete", delete)], window, cx);
        });
    }

    fn introduce_constant_action(&mut self, _: &IntroduceConstant, window: &mut Window, cx: &mut Context<Self>) {
        self.introduce(crate::ui::introduce_dialog::Introduce::Constant, window, cx);
    }

    fn introduce_field_action(&mut self, _: &IntroduceField, window: &mut Window, cx: &mut Context<Self>) {
        self.introduce(crate::ui::introduce_dialog::Introduce::Field, window, cx);
    }

    /// Refactor › Introduce Variable (Ctrl+Alt+V) / Constant (Ctrl+Alt+C):
    /// the selected expression, or with none the one chosen from those at
    /// the caret.
    pub fn introduce(&mut self, kind: crate::ui::introduce_dialog::Introduce, window: &mut Window, cx: &mut Context<Self>) {
        use crate::index::lsp::ServerRefactor;
        use crate::ui::introduce_dialog::Introduce;
        if self.read_only() {
            return;
        }
        // Ctrl+Alt+F in a Kotlin file is Introduce Property.
        let kind = match (kind, self.jvm_style()) {
            (Introduce::Field, Some((crate::index::lang::Lang::Kotlin, _))) => Introduce::Property,
            _ => kind,
        };
        if kind == Introduce::Field && self.jvm_style().is_none() {
            return Self::hint(Self::introduce_title(kind), "Cannot perform refactoring.\nIntroduce Field works in Java files", window, cx);
        }
        let Some((lang, _)) = self.jvm_style() else {
            let refactor = if kind == Introduce::Variable { ServerRefactor::ExtractVariable } else { ServerRefactor::ExtractConstant };
            return self.server_refactor(refactor, window, cx);
        };
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        // Introduce Field on a local's declared name turns it into the field.
        if let Some(name) = (kind == Introduce::Field).then(|| crate::index::introduce::local_name_at(&text, selection.clone())).flatten() {
            return self.introduce_for(kind, name, window, cx);
        }
        match crate::index::introduce::expressions_at(lang, &text, selection) {
            Err(message) => Self::hint(Self::introduce_title(kind), format!("Cannot perform refactoring.\n{message}"), window, cx),
            Ok(ranges) if ranges.len() == 1 => self.introduce_for(kind, ranges[0].clone(), window, cx),
            Ok(ranges) => self.choose_expression(kind, &text, ranges, window, cx),
        }
    }

    fn introduce_title(kind: crate::ui::introduce_dialog::Introduce) -> &'static str {
        match kind {
            crate::ui::introduce_dialog::Introduce::Variable => "Introduce Variable",
            crate::ui::introduce_dialog::Introduce::Constant => "Introduce Constant",
            crate::ui::introduce_dialog::Introduce::Field => "Introduce Field",
            crate::ui::introduce_dialog::Introduce::Property => "Introduce Property",
        }
    }

    /// Introduce Variable or Constant for the expression at `range`: the
    /// dialog, then the edit, the caret after the new name.
    pub(super) fn introduce_for(&mut self, kind: crate::ui::introduce_dialog::Introduce, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::imports::ImportStyle;
        use crate::domain::introduce_variable::{introduce, introduce_constant, introduce_field, introduce_property, named_after_type, suggest_constant_names, suggest_names};
        use crate::ui::introduce_dialog::Introduce;
        let Some((lang, style)) = self.jvm_style() else { return };
        let title = Self::introduce_title(kind);
        let text = self.text(cx);
        let fail = |message: String, window: &mut Window, cx: &mut Context<Self>| Self::hint(title, format!("Cannot perform refactoring.\n{message}"), window, cx);
        // The plan, its names and occurrences, and the edit it makes.
        type Edit = Box<dyn Fn(&str, &crate::ui::introduce_dialog::IntroduceRequest) -> Result<crate::domain::introduce_variable::Introduced, String>>;
        let (mut typed, mut visibility) = (false, false);
        let mut movable: Option<crate::domain::introduce_variable::ConstantPlan> = None;
        // The classes a type found through declarations needs imported.
        let mut imports: Vec<String> = Vec::new();
        let mut kinds = Vec::new();
        // Introduce Field's "Initialize in:", and whether there is a
        // constructor to pick it by.
        let (mut places, mut has_constructor) = (Vec::new(), false);
        let (suggestions, occurrences, has_type, edit): (Vec<String>, usize, bool, Edit) = match kind {
            Introduce::Variable => match crate::index::introduce::extraction(lang, &text, range.clone()) {
                Err(message) => return fail(message, window, cx),
                Ok((mut extraction, taken)) => {
                    // A call's or member's type, from its declaration.
                    if extraction.java_type.is_none() && extraction.kotlin_type.is_none() {
                        if let Some(found) = self.type_at(lang, &text, range.clone(), cx) {
                            if style == ImportStyle::Java {
                                extraction.java_type = Some(found.ty);
                            } else {
                                extraction.kotlin_type = Some(found.ty);
                            }
                            imports = found.imports;
                        }
                    }
                    typed = extraction.kotlin_type.is_some();
                    (
                        suggest_names(style, &named_after_type(&extraction.source, extraction.kotlin_type.as_deref()), &|n| taken.iter().any(|t| t == n)),
                        extraction.occurrences.len(),
                        extraction.java_type.is_some(),
                        Box::new(move |text, r| introduce(style, text, &extraction, r.all, &r.name, r.modifier, r.explicit_type)),
                    )
                }
            },
            Introduce::Constant => match crate::index::introduce::constant(lang, &text, range.clone()) {
                Err(message) => return fail(message, window, cx),
                Ok((plan, taken)) => {
                    visibility = style == ImportStyle::Java && !plan.interface;
                    movable = (style == ImportStyle::Java).then(|| plan.clone());
                    (
                        suggest_constant_names(style, &plan.source, plan.string_content.as_deref(), &|n| taken.iter().any(|t| t == n)),
                        plan.occurrences.len(),
                        plan.java_type.is_some(),
                        Box::new(move |text, r| introduce_constant(style, text, &plan, r.all, &r.name, r.visibility)),
                    )
                }
            },
            Introduce::Property => match crate::index::introduce_property::property(&text, range.clone()) {
                Err(message) => return fail(message, window, cx),
                Ok((mut plan, taken)) => {
                    if plan.kotlin_type.is_none() {
                        if let Some(found) = self.type_at(lang, &text, range.clone(), cx) {
                            plan.kotlin_type = Some(found.ty);
                            imports = found.imports;
                        }
                    }
                    if let Err(message) = crate::index::introduce_property::check(&plan) {
                        return fail(message, window, cx);
                    }
                    typed = plan.kotlin_type.is_some();
                    kinds = plan.kinds.clone();
                    (
                        suggest_names(style, &named_after_type(&plan.source, plan.kotlin_type.as_deref()), &|n| taken.iter().any(|t| t == n)),
                        plan.occurrences.len(),
                        true,
                        Box::new(move |text, r| introduce_property(text, &plan, r.all, &r.name, r.modifier, r.explicit_type, r.property)),
                    )
                }
            },
            Introduce::Field => match crate::index::introduce::field(&text, range.clone()) {
                Err(message) => return fail(message, window, cx),
                Ok((mut plan, taken)) => {
                    let taken_name = |n: &str| taken.iter().any(|t| t == n);
                    let (suggestions, occurrences, has_type) = match (&plan.local, &mut plan.extraction) {
                        (Some(local), _) => (vec![text[local.name.clone()].to_owned()], 1, true),
                        (None, Some(extraction)) => {
                            if extraction.java_type.is_none() {
                                if let Some(found) = self.type_at(lang, &text, range.clone(), cx) {
                                    extraction.java_type = Some(found.ty);
                                    imports = found.imports;
                                }
                            }
                            (suggest_names(style, &extraction.source, &taken_name), extraction.occurrences.len(), extraction.java_type.is_some())
                        }
                        (None, None) => return,
                    };
                    places = plan.places.clone();
                    has_constructor = plan.default_constructor.is_none();
                    (suggestions, occurrences, has_type, Box::new(move |text, r| introduce_field(text, &plan, r.all, &r.name, r.place)))
                }
            },
        };
        if style == ImportStyle::Java && !has_type {
            return fail("Cannot perform refactoring without a type".into(), window, cx);
        }
        let place = crate::domain::introduce_variable::InitializePlace::default_of(&places, crate::ui::introduce_dialog::last_place(), has_constructor);
        // In the editor (IntelliJ's default): the first name, renamed in place.
        if kind == Introduce::Property || kind != Introduce::Constant && crate::settings::Settings::get(cx).diff.refactor_in_editor {
            let Some(name) = suggestions.first().cloned() else { return };
            let plan = Rc::new(in_place::InPlaceIntroduce { edit, name, suggestions: suggestions.clone(), imports, style, typed, occurrences, final_option: kind == Introduce::Variable, kinds, places, place });
            if occurrences < 2 {
                return self.introduce_in_place(plan, false, window, cx);
            }
            return self.choose_occurrences(plan, range, window, cx);
        }
        let editor = cx.entity().downgrade();
        let can_move = movable.is_some();
        let enum_check: Option<crate::ui::introduce_dialog::EnumCheck> = movable.as_ref().and_then(|plan| {
            let index = self.code_index.clone()?;
            let ty = plan.java_type.clone()?;
            let (own, own_text, class_name) = (self.path.clone(), text.clone(), plan.class_name.clone());
            Some(Rc::new(move |class: Option<&str>, cx: &gpui_kit::App| {
                let root = index.read(cx).root().map(std::path::Path::to_path_buf).unwrap_or_default();
                match class {
                    None => crate::index::introduce::enum_accepts(&own_text, &class_name, &ty),
                    Some(class) => resolve_java_class(&index, &root, &own, &own_text, class, cx)
                        .is_ok_and(|(_, target)| crate::index::introduce::enum_accepts(&target, class.rsplit('.').next().unwrap_or(class), &ty)),
                }
            }) as crate::ui::introduce_dialog::EnumCheck)
        });
        crate::ui::introduce_dialog::open(kind, style, suggestions, occurrences, typed, visibility, can_move, enum_check, places, place, move |request, window, cx| {
            editor
                .update(cx, |this, cx| {
                    if let Some(plan) = movable.as_ref().filter(|_| request.move_to.is_some() || request.enum_constant) {
                        if let Err(message) = this.place_constant(plan, &request, window, cx) {
                            Self::hint(title, message, window, cx);
                        }
                        return;
                    }
                    let text = this.text(cx);
                    match edit(&text, &request) {
                        Err(message) => Self::hint(title, message, window, cx),
                        Ok(done) => {
                            // Kotlin writes the type only when asked to.
                            let imports: &[String] = if style == ImportStyle::Java || request.explicit_type { &imports } else { &[] };
                            let (replaced, replacement, shift) = with_imports(style, &text, done.range.clone(), &done.text, imports);
                            this.state.update(cx, |state, cx| {
                                state.set_selected_range(replaced, cx);
                                state.replace(&replacement, window, cx);
                                // The caret after the new name, nothing selected: the
                                // dialog already named it (typing over a selected name
                                // would rename the declaration alone).
                                state.set_selected_range(done.name_at.end + shift..done.name_at.end + shift, cx);
                            })
                        }
                    }
                })
                .ok();
        }, window, cx);
    }

    /// Introduce Constant's "Move to another class" and "Extract as enum
    /// constant": the constant declared in the Java class `class` (simple
    /// or qualified, in this project; none: this file's class, as an enum
    /// constant), this file's occurrences replaced by `Class.NAME` (`NAME`
    /// in that class) and the class imported when it's in another package.
    fn place_constant(&mut self, plan: &crate::domain::introduce_variable::ConstantPlan, request: &crate::ui::introduce_dialog::IntroduceRequest, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        use crate::domain::debugger::package_of;
        use crate::domain::imports::{import_edit, ImportStyle};
        use crate::domain::introduce_variable::{enum_constant, insert_constant, moved_constant};
        use crate::index::introduce::{constant_slot, insert_enum_constant};
        let text = self.text(cx);
        let class = request.move_to.clone().unwrap_or_else(|| plan.class_name.clone());
        let (path, target) = match &request.move_to {
            Some(class) => {
                let index = self.code_index.clone().ok_or_else(|| format!("Class {class} does not exist"))?;
                let root = index.read(cx).root().map(std::path::Path::to_path_buf).unwrap_or_default();
                resolve_java_class(&index, &root, &self.path, &text, class, cx)?
            }
            None => (self.path.clone(), text.clone()),
        };
        let simple = class.rsplit('.').next().unwrap_or(&class).to_owned();
        let (declaration, done) = if request.enum_constant {
            enum_constant(&text, plan, request.all, &request.name, &simple)?
        } else {
            let slot = constant_slot(&target, &simple)?;
            moved_constant(&text, plan, request.all, &request.name, request.visibility, &simple, slot.interface)?
        };
        let declare = |text: &str| -> Result<String, String> {
            if request.enum_constant {
                insert_enum_constant(text, &simple, &declaration)
            } else {
                Ok(insert_constant(text, &constant_slot(text, &simple)?, &declaration))
            }
        };
        let mut new = text.clone();
        new.replace_range(done.range.clone(), &done.text);
        let mut caret = done.name_at.end;
        if path == self.path {
            let declared = declare(&new)?;
            // The declaration went in before the caret unless it's after
            // the first occurrence.
            let first_change = new.bytes().zip(declared.bytes()).take_while(|(a, b)| a == b).count();
            if first_change < caret {
                caret += declared.len() - new.len();
            }
            new = declared;
        } else {
            let root = self.code_index.as_ref().and_then(|i| i.read(cx).root().map(std::path::Path::to_path_buf)).unwrap_or_default();
            let declared = declare(&target)?;
            let crlf = line_edit::crlf_of(&target) == Some(true);
            std::fs::write(root.join(&path), line_edit::with_separators(&declared, crlf).as_bytes()).map_err(|e| e.to_string())?;
            let package = package_of(&target);
            let qualified = if class.contains('.') { class.clone() } else { format!("{package}.{simple}") };
            let imported = new.lines().any(|l| l.trim() == format!("import {qualified};") || l.trim() == format!("import {package}.*;"));
            if !package.is_empty() && package != package_of(&text) && !imported {
                let (at, line) = import_edit(ImportStyle::Java, &new, &qualified);
                new.insert_str(at, &line);
                if at <= caret {
                    caret += line.len();
                }
            }
            cx.emit(FileEditorEvent::FilesWritten(vec![path]));
        }
        self.replace_text(&text, &new, caret, window, cx);
        Ok(())
    }

    fn surround_with_action(&mut self, _: &SurroundWith, window: &mut Window, cx: &mut Context<Self>) {
        self.surround_with(window, cx);
    }

    /// Code › Surround With (Ctrl+Alt+T): the popup of surrounders for the
    /// selected lines (or the caret's), and an expression's when the
    /// selection is part of a line.
    pub fn surround_with(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((lang, style)) = self.jvm_style().filter(|_| !self.read_only()) else { return };
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        let lines = crate::domain::surround::lines_of(&text, selection.clone());
        let line_text = &text[lines.clone()];
        let selected = text[selection.clone()].trim();
        // Part of one line selected: an expression too.
        let expression = (!selected.is_empty() && !selected.contains('\n') && selected != line_text.trim()).then(|| {
            let s = &text[selection.clone()];
            let start = selection.start + (s.len() - s.trim_start().len());
            start..start + selected.len()
        });
        if lines.is_empty() || line_text.trim().is_empty() && expression.is_none() {
            return Self::hint("Surround With", "Cannot perform refactoring.\nNothing to surround", window, cx);
        }
        let expression = match expression {
            Some(range) => Some((range.clone(), crate::index::surround::expression_context(lang, &text, range))),
            // A whole line that is one expression (Kotlin's `x || y`): its surrounders too.
            None if !selected.is_empty() && !selected.contains('\n') => {
                let start = lines.start + text[lines.clone()].find(selected).unwrap_or(0);
                let range = start..start + selected.len();
                crate::index::surround::expression_context(lang, &text, range.clone()).map(|c| (range, Some(c)))
            }
            None => None,
        };
        self.choose_surrounder(style, lines, expression, window, cx);
    }

    /// Code › Surround with Live Template (Ctrl+Alt+J): the popup of the
    /// templates with `$SELECTION$`, for the selection (whole lines when
    /// it spans them, else the selected text) or the caret's line.
    pub fn surround_with_live_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, style)) = self.jvm_style().filter(|_| !self.read_only()) else { return };
        let text = self.text(cx);
        let selection = self.state.read(cx).selected_range();
        let lines = crate::domain::surround::lines_of(&text, selection.clone());
        let partial = !selection.is_empty() && !text[selection.clone()].contains('\n') && text[selection.clone()].trim() != text[lines.clone()].trim();
        let range = if partial { selection } else { lines };
        let compose = self.compose_enabled(&text, cx);
        let templates = crate::domain::live_templates::surrounding(style == crate::domain::imports::ImportStyle::Kotlin, compose);
        if templates.is_empty() || text[range.clone()].trim().is_empty() {
            return Self::hint("Surround with Live Template", "No templates", window, cx);
        }
        self.choose_live_template(templates, range, window, cx);
    }

    /// Applies a surrounder to the lines or the expression at `range`.
    pub(super) fn surround(&mut self, surrounder: crate::domain::surround::Surrounder, range: Range<usize>, expression: bool, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::surround::{indent_unit, moves_declarations, surround_expression, surround_lines, surround_lines_moving};
        let Some((lang, style)) = self.jvm_style() else { return };
        let text = self.text(cx);
        // Declarations the code after still uses go above the new block.
        let out = (!expression).then(|| moves_declarations(style, surrounder)).flatten().and_then(|defaults| crate::index::surround::declarations_out(lang, &text, range.clone(), defaults));
        let mut cast_types = Vec::new();
        let done = match out {
            _ if expression => {
                let mut context = crate::index::surround::expression_context(lang, &text, range.clone()).unwrap_or_default();
                if surrounder == crate::domain::surround::Surrounder::When {
                    context.when_branches = crate::index::surround::when_branches(&text, range.clone(), &|n| self.class_texts(n, false, cx), &|n| self.class_texts(n, true, cx));
                }
                if surrounder == crate::domain::surround::Surrounder::Cast && lang == crate::index::lang::Lang::Java {
                    let classes = |n: &str| self.class_texts(n, false, cx);
                    let guessed = crate::index::surround::container_types(&text, range.clone(), &classes).into_iter().chain(self.derived_types(lang, &text, range.clone(), cx));
                    for ty in guessed {
                        if !context.cast_types.contains(&ty) {
                            context.cast_types.push(ty);
                        }
                    }
                    cast_types = context.cast_types.clone();
                }
                surround_expression(style, surrounder, &text, range.clone(), &indent_unit(&text), &context)
            }
            Some(out) => surround_lines_moving(style, surrounder, &text, range.clone(), &indent_unit(&text), &out),
            None => surround_lines(style, surrounder, &text, range.clone(), &indent_unit(&text)),
        };
        // A catch for each exception the code throws, their classes imported.
        use crate::domain::surround::Surrounder::{TryCatch, TryCatchExpression, TryCatchFinally, TryCatchFinallyExpression};
        let thrown = if matches!(surrounder, TryCatch | TryCatchFinally | TryCatchExpression | TryCatchFinallyExpression) { self.thrown_exceptions(lang, &text, range, cx) } else { Vec::new() };
        let done = crate::domain::surround::with_catches(done, &thrown.iter().map(|t| t.name.clone()).collect::<Vec<_>>());
        let qualified: Vec<String> = thrown.iter().map(|t| t.qualified.clone()).collect();
        let (replaced, replacement, shift) = with_imports(style, &text, done.range.clone(), &done.text, &qualified);
        let moved = |r: &Range<usize>| r.start + shift..r.end + shift;
        let select = moved(&done.stops.first().cloned().unwrap_or(done.select.clone()));
        self.state.update(cx, |state, cx| {
            state.set_selected_range(replaced, cx);
            state.replace(&replacement, window, cx);
            state.set_selected_range(select.clone(), cx);
        });
        if done.stops.len() > 1 {
            let stops = done.stops.iter().map(|r| vec![moved(r)]).collect();
            self.start_template(crate::domain::live_templates::Session { stops, current: 0, end: done.end + shift }, cx);
        } else if cast_types.len() > 1 {
            // Several guessed types: a list to pick one from, the
            // template field's lookup; done at the cast's end.
            let session = crate::domain::live_templates::Session { stops: vec![vec![select]], current: 0, end: done.range.start + shift + done.text.len() };
            self.start_template_with_lookup(session, vec![cast_types], cx);
        }
    }

    /// The classes deriving from `ty` at any depth (the project's, then
    /// the libraries'), nearest first, up to `limit` (None past it).
    fn derived_names(&self, ty: &str, limit: usize, cx: &gpui_kit::App) -> Option<Vec<String>> {
        let name = ty.split('<').next().unwrap_or_default().rsplit('.').next().unwrap_or_default().trim().to_owned();
        if name.is_empty() || name.starts_with(|c: char| c.is_lowercase()) || name.contains('[') {
            return Some(Vec::new());
        }
        let index = self.code_index.as_ref()?;
        let store = index.read(cx).index.clone();
        let store = store.read().ok()?;
        let mut out: Vec<String> = Vec::new();
        let mut queue = std::collections::VecDeque::from([name.clone()]);
        while let Some(parent) = queue.pop_front() {
            for (_, _, symbol) in store.subtypes_of(&parent) {
                if symbol.name != name && !out.contains(&symbol.name) {
                    if out.len() == limit {
                        return None;
                    }
                    out.push(symbol.name.clone());
                    queue.push_back(symbol.name.clone());
                }
            }
        }
        Some(out)
    }

    /// A template's `subtypes(…)` choices after the type itself.
    pub(super) fn subclass_names(&self, ty: &str, cx: &gpui_kit::App) -> Vec<String> {
        self.derived_names(ty, 50, cx).unwrap_or_default()
    }

    /// The classes deriving from the Java expression's type, as cast
    /// guesses (GuessManager's addExprTypesByDerivedClasses): all of them
    /// at any depth, none when there are more than 5.
    fn derived_types(&self, lang: crate::index::lang::Lang, text: &str, range: Range<usize>, cx: &gpui_kit::App) -> Vec<String> {
        const LIMIT: usize = 5;
        if lang != crate::index::lang::Lang::Java {
            return Vec::new();
        }
        let Some(found) = self.type_at(lang, text, range, cx) else { return Vec::new() };
        self.derived_names(&found.ty, LIMIT, cx).unwrap_or_default()
    }

    /// What the code at `range` throws to be caught, looking callees up
    /// in the project's and the libraries' classes.
    fn thrown_exceptions(&self, lang: crate::index::lang::Lang, text: &str, range: Range<usize>, cx: &gpui_kit::App) -> Vec<crate::index::catches::Thrown> {
        crate::index::catches::caught_exceptions(lang, text, range, &|name| self.class_texts(name, false, cx))
    }

    /// What closing a `ty` resource at `offset` throws unhandled, as names
    /// and qualified names.
    pub(super) fn closer_exceptions(&self, text: &str, offset: usize, ty: &str, cx: &gpui_kit::App) -> Vec<(String, String)> {
        let thrown = crate::index::catches::unhandled_closer_exceptions(text, offset, ty, &|name| self.class_texts(name, false, cx));
        thrown.into_iter().map(|t| (t.name, t.qualified)).collect()
    }

    /// The type of the Kotlin expression at `range`, inferred by the index
    /// where no declaration writes it; None in other files.
    fn kotlin_type(&self, text: &str, range: Range<usize>, cx: &gpui_kit::App) -> Option<crate::index::types::Typed> {
        self.jvm_style().filter(|(lang, _)| *lang == crate::index::lang::Lang::Kotlin)?;
        let index = self.code_index.as_ref()?.read(cx).index.clone();
        let index = index.read().ok()?;
        crate::index::kotlin_types::type_of(&index, text, range)
    }

    /// The type of the Java or Kotlin expression at `range`: what its
    /// declarations write or the index infers.
    fn type_at(&self, lang: crate::index::lang::Lang, text: &str, range: Range<usize>, cx: &gpui_kit::App) -> Option<crate::index::types::Typed> {
        let declared = |range| crate::index::types::type_of(lang, text, range, &|n| self.class_texts(n, false, cx));
        if lang != crate::index::lang::Lang::Java {
            return declared(range.clone()).or_else(|| self.kotlin_type(text, range, cx));
        }
        // Inferred first: with what the type parameters stand for.
        let inferred = self.code_index.as_ref().and_then(|index| crate::index::java_types::type_of(&*index.read(cx).index.clone().read().ok()?, text, range.clone()));
        inferred.or_else(|| declared(range))
    }

    /// The texts of the Java / Kotlin files (project's, then libraries')
    /// declaring a class of this simple name, or with `subtypes` those
    /// declaring classes that extend it.
    fn class_texts(&self, name: &str, subtypes: bool, cx: &gpui_kit::App) -> Vec<String> {
        let Some(index) = self.code_index.as_ref() else { return Vec::new() };
        let root = index.read(cx).root().map(std::path::Path::to_path_buf).unwrap_or_default();
        let store = index.read(cx).index.clone();
        let Ok(store) = store.read() else { return Vec::new() };
        let jvm = |p: &str| p.ends_with(".java") || p.ends_with(".kt");
        let mut paths: Vec<&str> = if subtypes {
            store.subtypes_of(name).filter(|(p, _, _)| jvm(p)).map(|(p, _, _)| p).collect()
        } else {
            store.symbols_named(name).filter(|(p, _, s)| s.kind.is_type() && jvm(p)).map(|(p, _, _)| p).collect()
        };
        paths.dedup();
        paths.into_iter().filter_map(|p| std::fs::read_to_string(if crate::index::store::ProjectIndex::is_external(p) { std::path::PathBuf::from(p) } else { root.join(p) }).ok()).collect()
    }

    pub fn selected_text(&self, cx: &gpui_kit::App) -> Option<String> {
        Some(self.state.read(cx).selected_value().to_string()).filter(|s| !s.is_empty())
    }

    /// What Find starts with: the selection, else the word at the caret.
    pub fn search_text(&self, cx: &gpui_kit::App) -> Option<String> {
        let state = self.state.read(cx);
        let selected = state.selected_value().to_string();
        if !selected.is_empty() {
            return Some(selected);
        }
        let text = state.value().to_string();
        crate::index::nav::word_at(&text, state.cursor()).map(|(w, _)| w)
    }

    fn find_next(&mut self, _: &FindNext, window: &mut Window, cx: &mut Context<Self>) {
        self.step_search(true, window, cx);
    }

    fn find_previous(&mut self, _: &FindPrevious, window: &mut Window, cx: &mut Context<Self>) {
        self.step_search(false, window, cx);
    }

    /// F3 / Shift+F3: the next match of the last search, or of the word at the caret.
    fn step_search(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find.read(cx).open && (self.step_usages_in_file(forward, window, cx) || self.step_pinned_usages(forward, cx)) {
            return;
        }
        if self.find.read(cx).query_text(cx).is_empty() || !self.find.read(cx).open {
            let word = self.search_text(cx);
            self.find.update(cx, |f, cx| f.step_from_closed(forward, word, window, cx));
            self.focus(window, cx);
            return;
        }
        self.find.update(cx, |f, cx| f.step(forward, cx));
    }

    fn open_find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A text search: F3 goes on with it, not with Find Usages in File.
        self.usages_in_file = None;
        let selected = self.state.read(cx).selected_value().to_string();
        self.find.update(cx, |f, cx| f.show(replace, Some(selected), window, cx));
    }

    /// Go to Line:Column (Ctrl+G), 1-based.
    pub fn line_count(&self, cx: &gpui_kit::App) -> usize {
        // The line after a final newline counts, as the editor shows it.
        self.state.read(cx).text().lines_len()
    }

    pub fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }

    pub fn text(&self, cx: &gpui_kit::App) -> String {
        self.state.read(cx).text().to_string()
    }

    /// Focuses the text, as switching to the tab does.
    pub fn focus(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        let handle = gpui_kit::Focusable::focus_handle(self.state.read(cx), cx);
        window.focus(&handle, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        gpui_kit::Focusable::focus_handle(self.state.read(cx), cx).contains_focused(window, cx)
    }

    pub fn is_dirty(&self, cx: &gpui_kit::App) -> bool {
        // Compared piece by piece: tabs ask on every frame, and copying a
        // long file out of the editor each time showed up while typing.
        !self.read_only() && *self.state.read(cx).text() != self.saved.as_str()
    }

    /// After git changed the working tree (checkout, pull, rollback…):
    /// takes the file's new text from disk unless it has unsaved edits, as
    /// IntelliJ reloads its editors, and the new HEAD version for the
    /// change markers.
    pub fn sync_with_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() || self.error.is_some() {
            return;
        }
        let (repository, path) = (self.repository.clone(), self.own.clone());
        let task = cx.background_spawn(async move {
            let disk = std::fs::read(repository.root().join(&path)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            let base = crate::git::ops::head_text(&repository, &path);
            let unversioned = base.is_none() && repository.run(["ls-files", "--error-unmatch", "--", &path]).is_err();
            (disk, base, unversioned)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (disk, base, unversioned) = task.await;
            this.update_in(cx, |this, window, cx| {
                if this.is_dirty(cx) {
                    if this.disk_conflict(cx).is_some() {
                        this.ask_about_disk(cx);
                    }
                    return;
                }
                let Some(disk) = disk else {
                    cx.emit(FileEditorEvent::Deleted);
                    return;
                };
                this.take_from_disk(disk, true, window, cx);
                this.unversioned = unversioned;
                this.base = line_edit::into_lf(base.unwrap_or_default()).into();
                this.update_markers(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A revision, or a library's source: neither is edited.
    /// The file on disk: a library file's own path, else the working tree's.
    fn disk_path(&self) -> std::path::PathBuf {
        if crate::index::store::ProjectIndex::is_external(&self.path) { std::path::PathBuf::from(&self.path) } else { self.repository.root().join(&self.own) }
    }

    /// The file to watch for other programs' writes: one being edited.
    pub fn watched_file(&self) -> Option<std::path::PathBuf> {
        (!self.read_only() && self.error.is_none()).then(|| self.disk_path())
    }

    /// Whether `disk` is what was last read from or written to the file.
    pub fn knows(&self, disk: &[u8]) -> bool {
        let disk = String::from_utf8_lossy(disk).into_owned();
        line_edit::crlf_of(&disk).is_none_or(|crlf| crlf == self.format.crlf) && line_edit::into_lf(disk) == self.saved
    }

    pub fn read_only(&self) -> bool {
        self.revision.is_some() || self.image.is_some() || crate::index::store::ProjectIndex::is_external(&self.path)
    }

    /// "< JDK 21 > › java/util/List.java" for a library file.
    fn library_title(&self, cx: &gpui_kit::App) -> Option<String> {
        if !crate::index::store::ProjectIndex::is_external(&self.path) {
            return None;
        }
        let index = self.code_index.as_ref()?.read(cx).index.read().ok()?;
        let library = index.external.library_of(&self.path)?;
        let rel = std::path::Path::new(&self.path).strip_prefix(&library.root).ok()?.to_string_lossy().replace('\\', "/");
        Some(format!("{} › {rel}", library.name))
    }

    /// IntelliJ's change markers (painted in the gutter by `marker_strip`).
    fn update_markers(&mut self, cx: &mut Context<Self>) {
        if self.read_only() || self.error.is_some() || self.unversioned {
            return;
        }
        // Diffing a long file takes a while: off the main thread, the
        // markers following a moment after the typing.
        let (base, text) = (self.base.clone(), self.state.read(cx).text().clone());
        self.markers_task = Some(cx.spawn(async move |this, cx| {
            let hunks = cx.background_spawn(async move { diff::commit_hunks(&base, &text.to_string()) }).await;
            this.update(cx, |this, cx| {
                this.hunks = hunks;
                if this.popup.is_some_and(|ix| ix >= this.hunks.len()) {
                    this.popup = None;
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// The gutter's change markers: added lines a green bar, modified a blue
    /// one, deleted lines a grey wedge between the lines around them. A click
    /// opens the change popup. Painted after the editor, from its layout.
    fn marker_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.clone();
        let hunks = self.hunks.clone();
        let this = cx.entity().downgrade();
        let anchor = self.popup_anchor.clone();
        let popup = self.popup;
        let palette = cx.palette().clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let state = state.read(cx);
                let Some(line_height) = state.line_height() else { return };
                let Some(visible) = state.visible_row_range() else { return };
                let rope = state.text();
                let lines = rope.lines_len().max(1);
                let line_top = |line: usize| {
                    let at = rope.line_start_offset(line.min(lines - 1));
                    state.range_to_bounds(&(at..at)).map(|b| (b.left(), b.top()))
                };
                let mut marks: Vec<(Bounds<Pixels>, usize)> = Vec::new();
                for (ix, hunk) in hunks.iter().enumerate() {
                    let (color, rect) = if hunk.new.is_empty() {
                        // The wedge sits on the boundary above line `start`.
                        let line = hunk.new.start;
                        if line + 1 < visible.start || line > visible.end + 1 {
                            continue;
                        }
                        let Some((left, top)) = (if line >= lines { line_top(lines - 1).map(|(l, t)| (l, t + line_height)) } else { line_top(line) })
                        else {
                            continue;
                        };
                        let x = left - px(MARKER_GAP + MARKER_WIDTH + 2.);
                        (palette.text_secondary, Bounds::new(point(x, top - px(3.)), size(px(MARKER_WIDTH + 4.), px(6.))))
                    } else {
                        let first = hunk.new.start.max(visible.start);
                        let last = (hunk.new.end - 1).min(visible.end.saturating_sub(1)).min(lines - 1);
                        if first > last {
                            continue;
                        }
                        let (Some((left, top)), Some((_, bottom))) = (line_top(first), line_top(last)) else { continue };
                        let x = left - px(MARKER_GAP + MARKER_WIDTH);
                        let color = if hunk.old.is_empty() { palette.status_added } else { palette.status_modified };
                        (color, Bounds::new(point(x, top), size(px(MARKER_WIDTH), bottom + line_height - top)))
                    };
                    let rect = rect.intersect(&bounds);
                    if rect.size.height <= px(0.) {
                        continue;
                    }
                    window.paint_quad(fill(rect, color));
                    marks.push((rect, ix));
                }
                // The popup hangs under its block's last visible line.
                let placed = popup.and_then(|ix| marks.iter().find(|(_, i)| *i == ix)).map(|(r, _)| point(r.left(), r.bottom() + px(2.)));
                if placed != anchor.get() {
                    anchor.set(placed);
                    window.refresh();
                }
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || e.button != MouseButton::Left {
                        return;
                    }
                    // A little slack each side: the bar itself is thin.
                    let hit = marks.iter().find(|(r, _)| {
                        let wide = Bounds::new(point(r.left() - px(4.), r.top()), size(r.size.width + px(8.), r.size.height.max(px(6.))));
                        wide.contains(&e.position)
                    });
                    if let Some(&(_, ix)) = hit {
                        cx.stop_propagation();
                        this.update(cx, |this, cx| this.toggle_popup(ix, window, cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    fn toggle_popup(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.popup = if self.popup == Some(ix) { None } else { Some(ix) };
        if self.popup.is_some() {
            window.focus(&self.popup_focus, cx);
        }
        cx.notify();
    }

    fn close_popup(&mut self, _: &CloseChangePopup, window: &mut Window, cx: &mut Context<Self>) {
        self.popup = None;
        self.focus(window, cx);
        cx.notify();
    }

    /// Previous / Next Change from the popup: moves the caret there and
    /// shows that block's popup, wrapping around as IntelliJ does.
    /// Next / Previous Change: the caret goes to the next changed block,
    /// wrapping around, as IntelliJ's gutter navigation does.
    fn go_to_change(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.hunks.is_empty() {
            return;
        }
        let line = self.state.read(cx).cursor_position().line as usize;
        let starts: Vec<usize> = self.hunks.iter().map(|h| h.new.start).collect();
        let target = if forward {
            starts.iter().copied().find(|&s| s > line).unwrap_or(starts[0])
        } else {
            starts.iter().rev().copied().find(|&s| s < line).unwrap_or(*starts.last().unwrap())
        };
        self.state.update(cx, |state, cx| {
            state.set_cursor_position(gpui_kit::component::input::Position::new(target as u32, 0), window, cx)
        });
        cx.notify();
    }

    fn step_popup(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(ix), count) = (self.popup, self.hunks.len()) else { return };
        if count == 0 {
            return;
        }
        let next = if forward { (ix + 1) % count } else { (ix + count - 1) % count };
        let line = self.hunks[next].new.start as u32;
        self.state.update(cx, |state, cx| {
            state.set_cursor_position(gpui_kit::component::input::Position::new(line, 0), window, cx)
        });
        self.popup = Some(next);
        window.focus(&self.popup_focus, cx);
        cx.notify();
    }

    /// Rollback from the popup: the block goes back to HEAD, as one undoable edit.
    fn rollback_hunk(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hunk) = self.hunks.get(ix).cloned() else { return };
        let text = self.text(cx);
        let content = diff::splice_hunk(&self.base, &text, &hunk, false);
        // Only the block's own bytes change; the rest of the text keeps its
        // offsets, so the edit is local and undo restores it.
        let start = line_start(&text, hunk.new.start);
        let tail = text.len() - line_start(&text, hunk.new.end).max(start);
        let replacement = content[start.min(content.len())..content.len().saturating_sub(tail).max(start.min(content.len()))].to_owned();
        let end = text.len() - tail;
        self.state.update(cx, |state, cx| {
            state.set_selected_range(start..end, cx);
            state.replace(replacement, window, cx);
        });
        self.popup = None;
        self.update_markers(cx);
        // As Rollback Lines does: the Commit window sees it at once.
        self.save_now(cx);
        self.focus(window, cx);
        cx.notify();
    }

    /// Stage from the popup: the block's lines go into the index.
    fn stage_hunk(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hunk) = self.hunks.get(ix).cloned() else { return };
        // Git stages what's on disk.
        self.save_now(cx);
        let text = line_edit::with_separators(&self.text(cx), self.format.crlf).into_owned();
        match diff::stage_lines(&self.repository, &self.own, &text, hunk.new.clone()) {
            Ok(()) => {
                self.popup = None;
                cx.emit(FileEditorEvent::FilesChanged);
            }
            Err(error) => self.set_notice(error.to_string(), cx),
        }
        self.focus(window, cx);
        cx.notify();
    }

    /// The change popup: IntelliJ's toolbar over HEAD's version of the block.
    fn render_popup(&self, ix: usize, at: Point<Pixels>, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette().clone();
        let hunk = self.hunks[ix].clone();
        let old: Vec<String> = self.base.lines().skip(hunk.old.start).take(hunk.old.len()).map(str::to_owned).collect();
        let count = self.hunks.len();
        let shown = old.len().min(30);
        let more = old.len() - shown;
        let toolbar = h_flex()
            .gap_0p5()
            .px_1()
            .py_0p5()
            .child(tool_button("change-prev", icons::UP, "Previous Change").on_click(cx.listener(|this, _, window, cx| this.step_popup(false, window, cx))))
            .child(tool_button("change-next", icons::DOWN, "Next Change").on_click(cx.listener(|this, _, window, cx| this.step_popup(true, window, cx))))
            .child(tool_button("change-rollback", icons::VCS_REVERT, "Rollback  Ctrl+Alt+Z").on_click(cx.listener(move |this, _, window, cx| this.rollback_hunk(ix, window, cx))))
            .child(tool_button("change-diff", icons::VCS_DIFF, "Show Diff").on_click(cx.listener(|this, _, window, cx| {
                this.popup = None;
                this.show_diff(&ShowFileDiff, window, cx);
            })))
            .child(tool_button("change-copy", icons::COPY, "Copy").on_click({
                let old = old.join("\n");
                cx.listener(move |this, _, window, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(old.clone()));
                    this.popup = None;
                    this.focus(window, cx);
                    cx.notify();
                })
            }))
            .child(tool_button("change-stage", icons::ADD, "Stage").on_click(cx.listener(move |this, _, window, cx| this.stage_hunk(ix, window, cx))))
            .child(div().px_1().text_xs().text_color(palette.text_secondary).child(format!("{} of {count}", ix + 1)));
        let body = (!old.is_empty()).then(|| {
            v_flex()
                .id("change-popup-old")
                .max_h(px(360.))
                .overflow_y_scroll()
                .border_t_1()
                .border_color(palette.border)
                .bg(palette.diff_deleted)
                .px_2()
                .py_1()
                .font_family(gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone())
                .text_xs()
                .children(old.into_iter().take(shown).map(|line| div().whitespace_nowrap().child(if line.is_empty() { " ".to_owned() } else { line })))
                .when(more > 0, |el| el.child(div().text_color(palette.text_secondary).child(format!("… {more} more lines"))))
        });
        deferred(
            anchored().position(at).snap_to_window_with_margin(px(8.)).child(
                v_flex()
                    .id("change-popup")
                    .key_context(POPUP_CONTEXT)
                    .track_focus(&self.popup_focus)
                    .on_action(cx.listener(Self::close_popup))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.popup = None;
                        cx.notify();
                    }))
                    .min_w(px(220.))
                    .max_w(px(720.))
                    .bg(gpui_kit::component::ActiveTheme::theme(&**cx).popover)
                    .border_1()
                    .border_color(palette.border)
                    .rounded_md()
                    .shadow_lg()
                    .overflow_hidden()
                    .child(toolbar)
                    .children(body),
            ),
        )
        .with_priority(1)
    }

    /// The selected lines (1-based, inclusive), or the cursor's line.
    fn selected_lines(&self, cx: &gpui_kit::App) -> (usize, usize) {
        let text = self.text(cx);
        let range: Range<usize> = self.state.read(cx).selected_range();
        let start = line_of(&text, range.start) + 1;
        let mut end = line_of(&text, range.end) + 1;
        // A selection ending at a line start doesn't include that line.
        if range.end > range.start && line_start(&text, end - 1) == range.end {
            end -= 1;
        }
        (start, end.max(start))
    }

    fn save(&mut self, _: &SaveFile, window: &mut Window, cx: &mut Context<Self>) {
        self.optimize_imports_on_the_fly(window, cx);
        self.save_now(cx);
    }

    /// Settings › Editor › Auto Import › Optimize imports on the fly: a
    /// save drops unused imports and sorts the rest, silently, unless the
    /// caret is in the import list (someone is typing one).
    fn optimize_imports_on_the_fly(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::index::lang::Lang;
        let lang = Lang::from_path(&self.path);
        let diff = &crate::settings::Settings::get(cx).diff;
        let on = match lang {
            Some(Lang::Java) => diff.optimize_imports_java,
            Some(Lang::Kotlin) => diff.optimize_imports_kotlin,
            _ => false,
        };
        let style = lang.filter(|_| on && !self.read_only()).and_then(crate::infra::index_code_model::IndexCodeModel::import_style);
        let Some(style) = style else { return };
        let text = self.text(cx);
        let Some(edit) = crate::domain::imports::optimize_with(style, &text, &crate::settings::Settings::get(cx).code_style.star_imports(style)) else { return };
        let cursor = self.state.read(cx).cursor();
        if edit.range.contains(&cursor) {
            return;
        }
        let cursor = if cursor >= edit.range.end { cursor + edit.text.len() - edit.range.len() } else { cursor };
        self.state.update(cx, |state, cx| {
            // Not selected first: Undo leaves the caret, not the block.
            state.edit_range(edit.range.clone(), edit.text.clone(), window, cx);
            state.set_selected_range(cursor..cursor, cx);
        });
    }

    /// Shows a failed action's message for a few seconds.
    fn set_notice(&mut self, notice: impl Into<String>, cx: &mut Context<Self>) {
        let notice = notice.into();
        self.notice = Some(notice.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(6)).await;
            this.update(cx, |this, cx| {
                if this.notice.as_deref() == Some(notice.as_str()) {
                    this.notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Saves unsaved text, as IntelliJ does when a tab closes.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let text = self.text(cx);
        // Nothing typed since the last save or load: writing would put a
        // stale buffer over a file changed outside meanwhile.
        if text == self.saved {
            return;
        }
        if self.disk_conflict(cx).is_some() {
            return self.ask_about_disk(cx);
        }
        let written = line_edit::with_separators(&text, self.format.crlf);
        match std::fs::write(self.repository.root().join(&self.own), written.as_bytes()) {
            Ok(()) => {
                self.format = TextFormat { crlf: self.format.crlf, ..TextFormat::of(&text) };
                self.apply_indent(&text, cx);
                self.saved = text;
                if let Some(index) = &self.code_index {
                    index.update(cx, |index, cx| index.edited(self.path.clone(), None, cx));
                }
                cx.emit(FileEditorEvent::FilesChanged);
                cx.emit(FileEditorEvent::Saved(self.path.clone()));
            }
            Err(error) => self.set_notice(error.to_string(), cx),
        }
        cx.notify();
    }

    /// Git › Open on GitHub: the file at this revision (HEAD's commit for the
    /// working tree), with the selected lines highlighted.
    pub(crate) fn open_on_hosting(&mut self, _: &OpenOnHosting, _: &mut Window, cx: &mut Context<Self>) {
        let Some(web) = crate::git::hosting::web_repo(&self.repository) else {
            self.set_notice("No GitHub, GitLab or Bitbucket remote found", cx);
            cx.notify();
            return;
        };
        let revision = match &self.revision {
            Some(revision) => revision.clone(),
            None => self.repository.run(["rev-parse", "HEAD"]).map(|h| h.trim().to_owned()).unwrap_or_else(|_| "HEAD".into()),
        };
        cx.open_url(&web.file_url(&revision, &self.own, Some(self.selected_lines(cx))));
    }

    /// Create Gist: the selection, or the whole file when nothing is selected.
    pub(crate) fn create_gist(&mut self, _: &CreateGist, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let range: Range<usize> = self.state.read(cx).selected_range();
        let content = if range.is_empty() { text } else { text.get(range).unwrap_or_default().to_owned() };
        let name = self.path.rsplit(['/', '\\']).next().unwrap_or(&self.path).to_owned();
        cx.emit(FileEditorEvent::CreateGist { name, content });
    }

    /// Delete Line (Ctrl+Y) at every caret (`line_edit::delete_lines`,
    /// IntelliJ's `DeleteLineAction`): folded code goes with its lines.
    fn delete_line(&mut self, _: &DeleteLine, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return self.read_only_hint(window, cx);
        }
        let text = self.text(cx);
        let state = self.state.read(cx);
        let carets = state.selections_with_carets();
        let (new, carets) = crate::domain::line_edit::delete_lines(&text, &carets, |start, end| {
            state.visual_line_range(start).start..state.visual_line_range(end).end
        });
        let first = carets.first().copied().unwrap_or(0);
        self.replace_text(&text, &new, first, window, cx);
        self.state.update(cx, |state, cx| state.set_selection_ranges(carets.into_iter().map(|c| c..c).collect(), cx));
        cx.notify();
    }

    fn rollback_lines(&mut self, _: &RollbackLines, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        let text = self.text(cx);
        let (start, end) = self.selected_lines(cx);
        let (start, end) = (start - 1, end);
        // Every change block the selection touches goes back to HEAD, bottom-up.
        let touched: Vec<Hunk> = self
            .hunks
            .iter()
            .filter(|h| if h.new.is_empty() { h.new.start >= start && h.new.start <= end } else { h.new.start < end && h.new.end > start })
            .cloned()
            .collect();
        if touched.is_empty() {
            return;
        }
        let mut content = text;
        for hunk in touched.iter().rev() {
            content = diff::splice_hunk(&self.base, &content, hunk, false);
        }
        self.state.update(cx, |state, cx| state.set_value(content, window, cx));
        // set_value doesn't report a change; refresh the markers ourselves.
        self.update_markers(cx);
        if self.annotation.is_some() {
            self.load_annotations(true, cx);
        }
        self.save(&SaveFile, window, cx);
    }

    fn show_selection_history(&mut self, _: &ShowSelectionHistory, _: &mut Window, cx: &mut Context<Self>) {
        let lines = self.selected_lines(cx);
        cx.emit(FileEditorEvent::SelectionHistory { path: self.path.clone(), lines });
    }

    /// Local History › Show History for Selection: saved first, so the
    /// history's newest version is what the editor shows.
    fn show_local_selection_history(&mut self, _: &ShowLocalSelectionHistory, _: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        self.save_now(cx);
        let lines = self.selected_lines(cx);
        cx.emit(FileEditorEvent::LocalSelectionHistory { path: self.path.clone(), lines });
    }

    /// The editor's whole text.
    pub fn current_text(&self, cx: &gpui_kit::App) -> String {
        self.text(cx)
    }

    /// Annotate with Git Blame toggles the gutter annotations, as in IntelliJ.
    fn annotate(&mut self, _: &AnnotateFile, _: &mut Window, cx: &mut Context<Self>) {
        if self.annotation.is_some() {
            self.annotation_action(AnnotationAction::Close, cx);
        } else {
            self.show_annotations(cx);
        }
    }

    /// The gutter menu's Show Line Numbers (Settings › Editor › General).
    fn toggle_line_numbers(&mut self, _: &ToggleLineNumbers, _: &mut Window, cx: &mut Context<Self>) {
        crate::settings::Settings::update(cx, |settings| settings.diff.show_line_numbers = !settings.diff.show_line_numbers);
    }

    /// Tells a right-click on the line-number gutter (left of the text)
    /// from one on the text, for the context menu.
    fn gutter_probe(&self) -> impl IntoElement + use<> {
        let (state, hit, line) = (self.state.clone(), self.gutter_click.clone(), self.gutter_line.clone());
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let (state, hit, line) = (state.clone(), hit.clone(), line.clone());
                window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if e.button != MouseButton::Right {
                        line.set(None);
                        return;
                    }
                    let state = state.read(cx);
                    let input = state.input_bounds();
                    let text_left = state.visible_row_range().and_then(|rows| {
                        let rope = state.text();
                        let at = rope.line_start_offset(rows.start.min(rope.lines_len().saturating_sub(1)));
                        state.range_to_bounds(&(at..at)).map(|b| b.left())
                    });
                    let on_gutter = text_left.is_some_and(|left| input.contains(&e.position) && e.position.x >= input.left() && e.position.x < left);
                    hit.set(on_gutter);
                    // The line under the click: the last one starting above it.
                    let clicked = on_gutter.then(|| state.visible_row_range()).flatten().and_then(|rows| {
                        let rope = state.text();
                        let lines = rope.lines_len().max(1);
                        (rows.start..rows.end.min(lines))
                            .take_while(|&l| {
                                let at = rope.line_start_offset(l);
                                state.range_to_bounds(&(at..at)).is_some_and(|b| b.top() <= e.position.y)
                            })
                            .last()
                    });
                    line.set(clicked);
                });
            },
        )
        .absolute()
        .inset_0()
    }

    pub fn annotation(&self) -> Option<&Annotation> {
        self.annotation.as_ref()
    }

    /// The file bookmarks are kept under: its absolute path (none for a
    /// revision or an image).
    pub fn bookmark_file(&self) -> Option<String> {
        if self.revision.is_some() || self.image.is_some() {
            return None;
        }
        let path = std::path::Path::new(&self.path);
        Some(if path.is_absolute() { self.path.clone() } else { self.repository.root().join(&self.own).to_string_lossy().into_owned() })
    }

    /// The line a bookmark action is for: the right-clicked gutter line,
    /// else the caret's.
    fn bookmark_line(&self, cx: &gpui_kit::App) -> usize {
        self.gutter_line.take().unwrap_or_else(|| self.state.read(cx).cursor_position().line as usize)
    }

    fn line_text(&self, line: usize, cx: &gpui_kit::App) -> String {
        self.text(cx).lines().nth(line).unwrap_or_default().to_owned()
    }

    /// Toggle Bookmark (F11).
    fn toggle_bookmark(&mut self, _: &ToggleBookmark, _: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        let line = self.bookmark_line(cx);
        let text = self.line_text(line, cx);
        crate::bookmarks::Bookmarks::update(cx, |b| b.toggle(&file, Some(line as u32), &text));
    }

    /// Toggle Bookmark with Mnemonic (Ctrl+F11): the mnemonic chooser.
    fn toggle_bookmark_with_mnemonic(&mut self, _: &ToggleBookmarkWithMnemonic, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        let line = self.bookmark_line(cx);
        let text = self.line_text(line, cx);
        crate::ui::bookmark_dialog::choose_mnemonic(file, Some(line as u32), text, window, cx);
    }

    /// Room in the gutter for the implementation markers and bookmarks.
    fn apply_gutter_extra(&mut self, cx: &mut Context<Self>) {
        let shown = crate::settings::Settings::get(cx).diff.show_gutter_icons;
        let bookmarked = self.bookmark_file().is_some_and(|f| crate::bookmarks::Bookmarks::get(cx).of_file(&f).next().is_some());
        let slots = if shown { self.hierarchy_slots + bookmarked as usize + !self.previews.is_empty() as usize + (!self.test_marks.is_empty() || !self.main_marks.is_empty()) as usize } else { 0 };
        let extra = if slots == 0 { px(0.) } else { px(GUTTER_ICON_GAP + GUTTER_ICON_SLOT * slots as f32) };
        self.state.update(cx, |state, cx| state.set_gutter_extra(extra, cx));
    }

    /// The file's bookmarks in the gutter, after the implementation markers:
    /// a bookmark icon, or a mnemonic's letter in a box, as IntelliJ's.
    fn bookmark_strip(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let file = self.bookmark_file()?;
        let marks: Vec<(u32, Option<char>)> = crate::bookmarks::Bookmarks::get(cx).of_file(&file).map(|b| (b.line, b.mnemonic)).collect();
        if marks.is_empty() || !crate::settings::Settings::get(cx).diff.show_gutter_icons {
            return None;
        }
        let state = self.state.clone();
        let slot = self.hierarchy_slots;
        let palette = cx.palette().clone();
        let mono = gpui_kit::component::ActiveTheme::theme(&**cx).mono_font_family.clone();
        Some(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let placed: Vec<(Bounds<Pixels>, Option<char>)> = {
                        let state = state.read(cx);
                        let (Some(line_height), Some(visible), Some(left)) = (state.line_height(), state.visible_row_range(), state.gutter_extra_left()) else { return };
                        let rope = state.text();
                        let lines = rope.lines_len().max(1);
                        marks
                            .iter()
                            .filter(|(line, _)| (*line as usize) >= visible.start && (*line as usize) <= visible.end && (*line as usize) < lines)
                            .filter(|(line, _)| !state.is_line_folded_away(*line as usize))
                            .filter_map(|(line, mnemonic)| {
                                let at = rope.line_start_offset(*line as usize);
                                let top = state.range_to_bounds(&(at..at))?.top();
                                let icon = px(GUTTER_ICON);
                                let rect = Bounds::new(point(left + px(GUTTER_ICON_GAP + 1. + GUTTER_ICON_SLOT * slot as f32), top + (line_height - icon) / 2.), size(icon, icon));
                                bounds.contains(&rect.center()).then_some((rect, *mnemonic))
                            })
                            .collect()
                    };
                    for (rect, mnemonic) in placed {
                        match mnemonic {
                            Some(c) => {
                                window.paint_quad(gpui_kit::quad(rect, px(3.), palette.panel, px(1.), palette.text_secondary, Default::default()));
                                let label: gpui_kit::SharedString = c.to_string().into();
                                let run = gpui_kit::TextRun { len: label.len(), font: gpui_kit::font(mono.clone()), color: palette.text, background_color: None, underline: None, strikethrough: None };
                                let shaped = window.text_system().shape_line(label, px(10.), &[run], None);
                                let x = rect.left() + (rect.size.width - shaped.width) / 2.;
                                let _ = shaped.paint(point(x, rect.top()), rect.size.height, gpui_kit::TextAlign::Left, None, window, cx);
                            }
                            None => {
                                let bookmark = icons::TW_BOOKMARKS;
                                for (path, rgba) in if palette.dark { bookmark.dark } else { bookmark.light } {
                                    let color: gpui_kit::Hsla = gpui_kit::rgba(*rgba).into();
                                    window.paint_svg(rect, (*path).into(), None, gpui_kit::TransformationMatrix::unit(), color, cx).ok();
                                }
                            }
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }

    /// Moves the file's bookmarks along with their lines after an edit.
    fn follow_bookmarks(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.bookmark_file() else { return };
        if crate::bookmarks::Bookmarks::get(cx).of_file(&file).next().is_none() {
            return;
        }
        let text = self.text(cx);
        let lines: Vec<&str> = text.lines().collect();
        let moves = {
            let mut probe = crate::bookmarks::Bookmarks { list: crate::bookmarks::Bookmarks::get(cx).list.clone() };
            probe.follow(&file, &lines)
        };
        if moves {
            crate::bookmarks::Bookmarks::update(cx, |b| {
                b.follow(&file, &lines);
            });
        }
    }

    /// The gutter menu's view toggles (Settings › Editor › General).
    fn toggle_view(&mut self, f: fn(&mut crate::settings::DiffSettings), cx: &mut Context<Self>) {
        crate::settings::Settings::update(cx, |settings| f(&mut settings.diff));
    }

    /// Shows the blame annotations in the gutter (no-op when shown).
    pub fn show_annotations(&mut self, cx: &mut Context<Self>) {
        if self.annotation.is_none() && self.error.is_none() {
            self.annotation = Some(Annotation::loading());
            self.load_annotations(false, cx);
        }
    }

    /// Blames the text shown: the revision, or the editor's own (possibly
    /// unsaved) text of a working-tree file. `debounce` waits for typing to pause.
    fn load_annotations(&mut self, debounce: bool, cx: &mut Context<Self>) {
        let repository = self.repository.clone();
        let path = self.own.clone();
        let revision = self.revision.clone();
        // As the file would hold it, to match the committed lines.
        let text = line_edit::with_separators(&self.text(cx), self.format.crlf).into_owned();
        self.annotation_task = Some(cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
            }
            let result = cx
                .background_spawn(async move {
                    match &revision {
                        Some(rev) => crate::git::blame::blame(&repository, &path, Some(rev)),
                        None => crate::git::blame::blame_contents(&repository, &path, &text),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                let Some(annotation) = this.annotation.as_mut() else { return };
                match result {
                    Ok(blame) => annotation.set_blame(blame),
                    Err(error) => {
                        annotation.loading = false;
                        annotation.error = Some(error.to_string().lines().last().unwrap_or_default().to_owned());
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// Runs what the annotation gutter asked for.
    pub fn annotation_action(&mut self, action: AnnotationAction, cx: &mut Context<Self>) {
        match action {
            AnnotationAction::Annotate { hash, path } => cx.emit(FileEditorEvent::Annotate { path, revision: Some(hash) }),
            AnnotationAction::SelectInLog(hash) => cx.emit(FileEditorEvent::SelectCommit(hash)),
            AnnotationAction::ShowDiff { hash, path } => cx.emit(FileEditorEvent::OpenDiff(DiffSource::Commit { hash, path, old_path: None })),
            AnnotationAction::SetView(view) => {
                if let Some(annotation) = self.annotation.as_mut() {
                    annotation.view = view;
                }
            }
            AnnotationAction::Close => {
                self.annotation = None;
                self.annotation_task = None;
                self.hover_card = None;
                self.hover_task = None;
            }
            AnnotationAction::HideCard => {
                self.hover_card = None;
                self.hover_task = None;
            }
            AnnotationAction::Hover => {
                // IntelliJ's tooltip waits for the mouse to rest.
                self.hover_card = None;
                let hovered = self.annotation.as_ref().and_then(|a| a.hovered.get());
                self.hover_task = hovered.map(|(line, at)| {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
                        this.update(cx, |this, cx| {
                            let still = this.annotation.as_ref().and_then(|a| a.hovered.get()).map(|(l, _)| l);
                            if still == Some(line) {
                                this.hover_card = Some((line, at));
                                cx.notify();
                            }
                        })
                        .ok();
                    })
                });
            }
        }
        cx.notify();
    }

    fn show_history(&mut self, _: &ShowFileHistory, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(FileEditorEvent::ShowHistory(self.path.clone()));
    }

    /// Show Current Revision: selects the last commit that changed the file.
    fn show_current_revision(&mut self, _: &ShowCurrentRevision, _: &mut Window, cx: &mut Context<Self>) {
        let rev = self.revision.clone().unwrap_or_else(|| "HEAD".into());
        match self.repository.run(["log", "-1", "--format=%H", &rev, "--", &self.own]) {
            Ok(hash) if !hash.trim().is_empty() => cx.emit(FileEditorEvent::SelectCommit(hash.trim().to_owned())),
            _ => self.set_notice("The file isn't in any commit yet", cx),
        }
        cx.notify();
    }

    /// Compare with Clipboard: the clipboard against the file (saved first),
    /// which stays editable in the diff.
    fn compare_with_clipboard(&mut self, _: &CompareWithClipboard, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only() {
            return;
        }
        self.save(&SaveFile, window, cx);
        let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        cx.emit(FileEditorEvent::OpenDiff(DiffSource::Clipboard { path: self.path.clone(), text, title: "Clipboard".to_owned() }));
    }

    fn show_diff(&mut self, _: &ShowFileDiff, _: &mut Window, cx: &mut Context<Self>) {
        let source = match &self.revision {
            Some(rev) => DiffSource::Commit { hash: rev.clone(), path: self.path.clone(), old_path: None },
            None => DiffSource::WorkingTree { path: self.path.clone(), unversioned: false },
        };
        cx.emit(FileEditorEvent::OpenDiff(source));
    }
}

impl FileEditor {
    /// Android Studio's banner over a values file with strings: "Edit
    /// translations for all locales in the translations editor."
    /// IntelliJ's banner over a decompiled class, with Download Sources.
    fn decompiled_banner(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.path.replace('\\', "/").contains("/decompiled/gradle/") {
            return None;
        }
        let coordinate = crate::index::libraries::decompiled_coordinate(std::path::Path::new(&self.path))?;
        let palette = cx.palette().clone();
        let status = self.sources_status.clone();
        let busy = status.as_ref().is_some_and(|(busy, _)| *busy);
        Some(
            h_flex()
                .px_2()
                .h(px(30.))
                .gap_4()
                .text_sm()
                .bg(palette.toolbar)
                .border_b_1()
                .border_color(palette.border)
                .child(div().flex_1().child(format!("Decompiled .class file: no sources were found for {coordinate}")))
                .when_some(status.map(|(_, text)| text), |el, text| el.child(div().text_color(palette.text_secondary).child(text)))
                .when(!busy, |el| el.child(div().id("download-sources").text_color(palette.link).cursor_pointer().child("Download Sources").on_click(cx.listener(move |this, _, _, cx| this.download_sources(coordinate.clone(), cx))))),
        )
    }

    /// Downloads the library's sources jar, rescans the libraries, then
    /// opens this class's source in place of the stub.
    fn download_sources(&mut self, coordinate: String, cx: &mut Context<Self>) {
        let mut parts = coordinate.splitn(3, ':');
        let (Some(group), Some(artifact), Some(version)) = (parts.next().map(str::to_owned), parts.next().map(str::to_owned), parts.next().map(str::to_owned)) else { return };
        // Its folder of sources, once the scan unpacks them.
        let Some((library, stub)) = crate::index::libraries::decompiled_library(std::path::Path::new(&self.path)) else { return };
        self.sources_status = Some((true, "Downloading sources…".into()));
        cx.notify();
        let task = cx.background_spawn(async move { crate::infra::sources_download::download(&group, &artifact, &version) });
        // The member the caret is in, to open the source at.
        let (stub_text, caret) = (self.state.read(cx).value().to_string(), self.caret_line(cx) as u32);
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let ok = this
                .update(cx, |this, cx| match result {
                    Err(e) => {
                        this.sources_status = Some((false, e));
                        cx.notify();
                        false
                    }
                    Ok(_) => {
                        this.sources_status = Some((true, "Indexing the sources…".into()));
                        if let Some(index) = this.code_index.clone() {
                            index.update(cx, |index, cx| index.rescan_libraries(cx));
                        }
                        cx.notify();
                        true
                    }
                })
                .unwrap_or(false);
            if !ok {
                return;
            }
            for _ in 0..240 {
                cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                if !crate::index::libraries::unpacked(&library) {
                    continue;
                }
                let found = cx.background_executor().spawn(async move { crate::index::sources::declaration(&library, &stub, &stub_text, caret) }).await;
                if let Some((path, line, col)) = found {
                    this.update(cx, |this, cx| {
                        this.sources_status = None;
                        let path = path.to_string_lossy().replace('\\', "/");
                        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
                        let target = crate::index::nav::Target { path, line, col, name, label: String::new(), container: None };
                        cx.emit(FileEditorEvent::Navigate { targets: vec![target], at: None });
                        // The source replaces the stub, as IntelliJ's.
                        cx.emit(FileEditorEvent::Deleted);
                    })
                    .ok();
                    return;
                }
                break;
            }
            this.update(cx, |this, cx| {
                this.sources_status = Some((false, "Sources downloaded; this class isn't in them".into()));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn strings_banner(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // Not for read-only files (the SDK's framework strings).
        if self.strings_banner_hidden || self.revision.is_some() || self.read_only() || !self.path.ends_with(".xml") {
            return None;
        }
        let folder = std::path::Path::new(&self.path).parent()?.file_name()?.to_string_lossy().into_owned();
        if !(folder == "values" || folder.starts_with("values-")) || !self.state.read(cx).value().contains("<string ") {
            return None;
        }
        let palette = cx.palette().clone();
        let link = |id: &'static str, label: &'static str| div().id(id).text_color(palette.link).cursor_pointer().child(label);
        let path = self.path.clone();
        Some(
            h_flex()
                .px_2()
                .h(px(30.))
                .gap_4()
                .text_sm()
                .bg(palette.toolbar)
                .border_b_1()
                .border_color(palette.border)
                .child(div().flex_1().child("Edit translations for all locales in the translations editor."))
                .child(link("strings-open-editor", "Open editor").on_click(cx.listener(move |_, _, _, cx| cx.emit(FileEditorEvent::OpenTranslations(path.clone())))))
                .child(link("strings-hide", "Hide notification").on_click(cx.listener(|this, _, _, cx| {
                    this.strings_banner_hidden = true;
                    cx.notify();
                }))),
        )
    }
}

impl Render for FileEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.expire_context_info(cx);
        self.expire_type_info(cx);
        self.follow_reference_colors(cx);
        self.follow_todos(cx);
        self.completion_quiet.set(self.renaming());
        let java_file = self.path.ends_with(".java");
        let palette = cx.palette().clone();
        let read_only = self.read_only();
        let title = match &self.revision {
            Some(rev) => format!("{} ({})", self.path, &rev[..rev.len().min(8)]),
            None => self.library_title(cx).unwrap_or_else(|| self.path.clone()),
        };
        let annotated = self.annotation.is_some();
        // IntelliJ has no Git group for a file outside version control.
        let versioned = self.repository.is_versioned() && !crate::index::store::ProjectIndex::is_external(&self.path);
        let gutter_click = self.gutter_click.clone();
        let gutter_line = self.gutter_line.clone();
        // The context menu's Run / Debug of the test at the caret.
        let menu_editor = cx.entity().downgrade();
        let bookmark_file = self.bookmark_file();
        let bookmark_strip = self.bookmark_strip(cx);
        let breakpoint_strip = self.breakpoint_strip(cx);
        let (preview_strip, test_strip) = if crate::settings::Settings::get(cx).diff.show_gutter_icons {
            let bookmarked = self.bookmark_file().is_some_and(|f| crate::bookmarks::Bookmarks::get(cx).of_file(&f).next().is_some());
            let slot = self.hierarchy_slots + bookmarked as usize;
            (self.preview_strip(slot, cx), self.test_strip(slot + !self.previews.is_empty() as usize, cx))
        } else {
            (None, None)
        };
        let icons_shown = crate::settings::Settings::get(cx).diff.show_gutter_icons;
        let annotation_gutter = self
            .annotation
            .as_ref()
            .filter(|a| !a.loading || !a.blame.lines.is_empty())
            .map(|a| a.gutter(self.state.clone(), cx.entity().downgrade(), window, cx).into_any_element());
        let hover_card = self
            .hover_card
            .and_then(|(line, at)| Some((at, self.annotation.as_ref()?.hover_card(line, cx)?.into_any_element())));
        let has_image = self.image.is_some();
        let image_info = self.image.as_ref().map(ImageFile::info);
        let image_body = self.image.as_ref().map(|image| self.render_image(image, cx));
        let vector_buttons = self.vector_mode_buttons(cx);
        let vector_pane = self.vector_pane(cx);
        let manifest_pane = self.manifest_pane(cx);
        let manifest_tabs = self.manifest_tabs(cx);
        // Design or the merged manifest shows instead of the text.
        let vector_design = self.vector_design_only() || manifest_pane.is_some();
        v_flex()
            .size_full()
            .key_context(CONTEXT)
            // A click that moves the caret is a navigation, as IntelliJ's:
            // Back returns to where it was. (Ctrl / Alt clicks jump or add
            // carets and are left to do their own.)
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if e.button != MouseButton::Left || e.click_count != 1 || e.modifiers.secondary() || e.modifiers.alt || this.revision.is_some() {
                    return;
                }
                let (line, col) = this.cursor(cx);
                cx.defer_in(window, move |this, _, cx| {
                    if this.cursor(cx) != (line, col) {
                        cx.emit(FileEditorEvent::JumpedFrom { line, col });
                    }
                });
            }))
            .on_modifiers_changed(cx.listener(|this, e: &gpui_kit::ModifiersChangedEvent, window, _| this.double_modifier_changed(e.modifiers, window)))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Undo, _, cx| {
                if this.undo_rename(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Redo, _, cx| {
                if this.redo_rename(cx) {
                    cx.stop_propagation();
                }
            }))
            // Live templates take Tab, Shift+Tab, Enter and Escape first.
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::IndentInline, window, cx| {
                if this.template_tab(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::OutdentInline, window, cx| {
                if this.template.is_some() && this.template_tab(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Enter, window, cx| {
                if !this.state.read(cx).is_completion_menu_open(cx) && (this.rename_enter(window, cx) || this.template_enter(window, cx)) {
                    cx.stop_propagation();
                }
            }))
            // Select All, Home and End stay in the variable being filled in.
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::SelectAll, _, cx| {
                if this.template_select_all(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveHome, _, cx| {
                if this.template_line_edge(true, false, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveEnd, _, cx| {
                if this.template_line_edge(false, false, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::SelectToStartOfLine, _, cx| {
                if this.template_line_edge(true, true, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::SelectToEndOfLine, _, cx| {
                if this.template_line_edge(false, true, cx) {
                    cx.stop_propagation();
                }
            }))
            // In-place Introduce Variable: its options' Alt keys, its names' Up / Down
            // (a template field's lookup too).
            .capture_key_down(cx.listener(|this, e: &gpui_kit::KeyDownEvent, window, cx| {
                if this.in_place_key(&e.keystroke, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveUp, window, cx| {
                if this.in_place_step(-1, window, cx) || this.lookup_step(-1, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveDown, window, cx| {
                if this.in_place_step(1, window, cx) || this.lookup_step(1, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Escape, window, cx| {
                if this.rename_escape(window, cx) || this.template_escape(cx) {
                    cx.stop_propagation();
                } else if !this.state.read(cx).is_completion_menu_open(cx) && (this.close_quick_doc(cx) || this.close_parameter_info(cx) || this.close_context_info(cx) || this.close_type_info(cx) || this.dismiss_import_hint(cx)) {
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &ParameterInfo, window, cx| this.show_parameter_info(window, cx)))
            .on_action(cx.listener(|this, _: &QuickDocumentation, window, cx| this.show_quick_doc(window, cx)))
            .on_action(cx.listener(|this, _: &ShowUsages, _, cx| this.show_usages(cx)))
            .on_action(cx.listener(|this, _: &GotoImplementation, window, cx| this.goto_implementation(window, cx)))
            .on_action(cx.listener(|this, _: &GotoSuperMethod, window, cx| this.goto_super(window, cx)))
            .on_action(cx.listener(|this, _: &GotoTypeDeclaration, window, cx| this.goto_type_declaration(window, cx)))
            .on_action(cx.listener(|this, _: &GotoTest, window, cx| this.goto_test(window, cx)))
            .on_action(cx.listener(|this, _: &GotoRelated, window, cx| this.goto_related(window, cx)))
            .on_action(cx.listener(|this, _: &QuickDefinition, window, cx| this.quick_definition(window, cx)))
            .on_action(cx.listener(|this, _: &HighlightUsagesInFile, window, cx| this.highlight_usages_in_file(window, cx)))
            .on_action(cx.listener(Self::find_usages_in_file))
            .on_action(cx.listener(|this, _: &goto_error::GotoNextError, window, cx| this.goto_error(true, window, cx)))
            .on_action(cx.listener(|this, _: &goto_error::GotoPreviousError, window, cx| this.goto_error(false, window, cx)))
            .on_action(cx.listener(|this, _: &goto_error::ShowErrorDescription, _, cx| this.show_error_description(cx)))
            .on_action(cx.listener(|this, _: &method_nav::MethodDown, window, cx| this.method_up_down(true, window, cx)))
            .on_action(cx.listener(|this, _: &method_nav::MethodUp, window, cx| this.method_up_down(false, window, cx)))
            .on_action(cx.listener(|this, _: &custom_folding::GotoCustomRegion, window, cx| this.goto_custom_region(window, cx)))
            .on_action(cx.listener(|this, _: &brace_match::MatchBrace, window, cx| this.match_brace(window, cx)))
            .on_action(cx.listener(|this, _: &brace_match::CodeBlockStart, _, cx| this.code_block(false, false, cx)))
            .on_action(cx.listener(|this, _: &brace_match::CodeBlockEnd, _, cx| this.code_block(true, false, cx)))
            .on_action(cx.listener(|this, _: &brace_match::CodeBlockStartWithSelection, _, cx| this.code_block(false, true, cx)))
            .on_action(cx.listener(|this, _: &brace_match::CodeBlockEndWithSelection, _, cx| this.code_block(true, true, cx)))
            .on_action(cx.listener(|this, _: &context_info::ContextInfo, window, cx| this.context_info(window, cx)))
            .on_action(cx.listener(|this, _: &type_info::ExpressionTypeInfo, window, cx| this.expression_type_info(window, cx)))
            .on_action(cx.listener(|this, _: &scrolling::ScrollUp, _, cx| this.scroll_lines(-1, cx)))
            .on_action(cx.listener(|this, _: &scrolling::ScrollToCenter, _, cx| this.scroll_to_center(cx)))
            .on_action(cx.listener(|this, _: &scrolling::ScrollDown, _, cx| this.scroll_lines(1, cx)))
            .on_action(cx.listener(|this, _: &scrolling::PageTop, window, cx| this.page_edge(false, false, window, cx)))
            .on_action(cx.listener(|this, _: &scrolling::PageBottom, window, cx| this.page_edge(true, false, window, cx)))
            .on_action(cx.listener(|this, _: &scrolling::PageTopWithSelection, window, cx| this.page_edge(false, true, window, cx)))
            .on_action(cx.listener(|this, _: &scrolling::PageBottomWithSelection, window, cx| this.page_edge(true, true, window, cx)))
            .on_action(cx.listener(|this, _: &overrides::OverrideMethods, window, cx| this.override_methods(false, window, cx)))
            .on_action(cx.listener(|this, _: &overrides::ImplementMethods, window, cx| this.override_methods(true, window, cx)))
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::show_context_actions))
            .on_action(cx.listener(Self::apply_hover_fix))
            .on_action(cx.listener(Self::run_test_at_caret))
            .on_action(cx.listener(Self::debug_test_at_caret))
            .on_action(cx.listener(Self::toggle_line_breakpoint))
            .on_action(cx.listener(Self::duplicate_line))
            .on_action(cx.listener(Self::comment_line))
            .on_action(cx.listener(Self::comment_block))
            .on_action(cx.listener(Self::move_line_up))
            .on_action(cx.listener(Self::move_line_down))
            .on_action(cx.listener(Self::move_statement_up))
            .on_action(cx.listener(Self::inline))
            .on_action(cx.listener(Self::unwrap_remove))
            .on_action(cx.listener(Self::safe_delete))
            .on_action(cx.listener(Self::collapse_region))
            .on_action(cx.listener(Self::expand_region))
            .on_action(cx.listener(Self::collapse_all_regions))
            .on_action(cx.listener(|this, _: &editing::ExpandRegionRecursively, _, cx| this.fold_recursively(false, cx)))
            .on_action(cx.listener(|this, _: &editing::CollapseRegionRecursively, _, cx| this.fold_recursively(true, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandToLevel1, _, cx| this.expand_to_level(1, false, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandToLevel2, _, cx| this.expand_to_level(2, false, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandToLevel3, _, cx| this.expand_to_level(3, false, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandToLevel4, _, cx| this.expand_to_level(4, false, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandToLevel5, _, cx| this.expand_to_level(5, false, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandAllToLevel1, _, cx| this.expand_to_level(1, true, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandAllToLevel2, _, cx| this.expand_to_level(2, true, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandAllToLevel3, _, cx| this.expand_to_level(3, true, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandAllToLevel4, _, cx| this.expand_to_level(4, true, cx)))
            .on_action(cx.listener(|this, _: &editing::ExpandAllToLevel5, _, cx| this.expand_to_level(5, true, cx)))
            .on_action(cx.listener(Self::select_next_occurrence))
            .on_action(cx.listener(Self::unselect_occurrence))
            .on_action(cx.listener(Self::select_all_occurrences))
            .on_action(cx.listener(Self::expand_all_regions))
            .on_action(cx.listener(Self::move_element_left))
            .on_action(cx.listener(Self::move_element_right))
            .on_action(cx.listener(Self::move_statement_down))
            .on_action(cx.listener(Self::extend_selection))
            .on_action(cx.listener(Self::shrink_selection))
            .on_action(cx.listener(Self::join_lines))
            .on_action(cx.listener(Self::cut_line_end))
            .on_action(cx.listener(Self::paste_plain))
            .on_action(cx.listener(Self::paste_from_history))
            .on_action(cx.listener(Self::toggle_insert_state))
            .on_action(cx.listener(Self::cyclic_expand_word))
            .on_action(cx.listener(Self::cyclic_expand_word_backward))
            .on_action(cx.listener(Self::find_word_at_caret))
            .on_action(cx.listener(Self::copy_reference))
            .on_action(cx.listener(Self::find_prev_word_at_caret))
            .on_action(cx.listener(Self::increase_font_size_global))
            .on_action(cx.listener(Self::decrease_font_size_global))
            .on_action(cx.listener(Self::reset_font_size_global))
            .on_action(cx.listener(Self::toggle_column_mode))
            .on_action(cx.listener(Self::fill_paragraph))
            .on_action(cx.listener(Self::sort_lines))
            .on_action(cx.listener(Self::reverse_lines))
            .on_action(cx.listener(Self::transpose))
            .on_action(cx.listener(Self::start_new_line))
            .on_action(cx.listener(Self::start_new_line_before))
            .on_action(cx.listener(Self::split_line))
            .on_action(cx.listener(Self::add_caret_per_selected_line))
            .on_action(cx.listener(Self::complete_statement))
            .on_action(cx.listener(Self::toggle_case))
            .on_action(cx.listener(Self::run_to_cursor))
            .on_action(cx.listener(Self::evaluate_expression))
            .on_action(cx.listener(|this, _: &NextChange, window, cx| this.go_to_change(true, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousChange, window, cx| this.go_to_change(false, window, cx)))
            .on_action(cx.listener(Self::rollback_lines))
            .on_action(cx.listener(Self::delete_line))
            .on_action(cx.listener(|this, _: &TriggerCompletion, window, cx| {
                if !this.read_only() {
                    this.state.update(cx, |state, cx| state.trigger_completion(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &CloseFindBar, window, cx| {
                if this.find.read(cx).open {
                    this.find.update(cx, |f, cx| f.close(window, cx));
                } else if !this.clear_pinned_usages(cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(Self::open_on_hosting))
            .on_action(cx.listener(Self::create_gist))
            .on_action(cx.listener(Self::goto_declaration))
            .on_action(cx.listener(Self::find_usages))
            .on_action(cx.listener(Self::rename_element))
            .on_action(cx.listener(Self::move_element))
            .on_action(cx.listener(Self::copy_element))
            .on_action(cx.listener(Self::optimize_imports_action))
            .on_action(cx.listener(|this, _: &ReformatCode, window, cx| this.reformat_code(window, cx)))
            .on_action(cx.listener(|this, _: &ReformatFile, window, cx| this.reformat_file(window, cx)))
            .on_action(cx.listener(|this, _: &RearrangeCode, window, cx| this.rearrange_code(window, cx)))
            .on_action(cx.listener(Self::introduce_variable_action))
            .on_action(cx.listener(Self::introduce_constant_action))
            .on_action(cx.listener(Self::introduce_field_action))
            .on_action(cx.listener(Self::extract_method_action))
            .on_action(cx.listener(Self::introduce_parameter_action))
            .on_action(cx.listener(Self::change_signature_action))
            .on_action(cx.listener(|this, _: &CallHierarchy, _, cx| {
                let (text, offset) = (this.text(cx), this.state.read(cx).cursor());
                cx.emit(FileEditorEvent::CallHierarchy { text, offset });
            }))
            .on_action(cx.listener(|this, _: &TypeHierarchy, _, cx| {
                let (text, offset) = (this.text(cx), this.state.read(cx).cursor());
                cx.emit(FileEditorEvent::TypeHierarchy { text, offset });
            }))
            .on_action(cx.listener(|this, _: &MethodHierarchy, _, cx| {
                let (text, offset) = (this.text(cx), this.state.read(cx).cursor());
                cx.emit(FileEditorEvent::MethodHierarchy { text, offset });
            }))
            .on_action(cx.listener(Self::surround_with_action))
            .on_action(cx.listener(|this, _: &RefactorThis, window, cx| this.refactor_this(window, cx)))
            .on_action(cx.listener(|this, _: &SurroundWithLiveTemplate, window, cx| this.surround_with_live_template(window, cx)))
            .on_action(cx.listener(|this, _: &Generate, window, cx| this.generate(window, cx)))
            .on_action(cx.listener(Self::find_next))
            .on_action(cx.listener(|this, _: &OpenFind, window, cx| this.open_find(false, window, cx)))
            .on_action(cx.listener(|this, _: &OpenReplace, window, cx| this.open_find(true, window, cx)))
            .on_action(cx.listener(Self::find_previous))
            .on_action(cx.listener(Self::show_selection_history))
            .on_action(cx.listener(Self::show_local_selection_history))
            .on_action(cx.listener(Self::annotate))
            .on_action(cx.listener(Self::toggle_line_numbers))
            .on_action(cx.listener(Self::toggle_bookmark))
            .on_action(cx.listener(Self::toggle_bookmark_with_mnemonic))
            .on_action(cx.listener(|this, _: &CopyAbsolutePath, _, cx| {
                let path = std::path::Path::new(&this.path);
                let full = if path.is_absolute() { path.to_path_buf() } else { this.repository.root().join(&this.own) };
                let text = full.to_string_lossy().into_owned();
                let text = if cfg!(windows) { text.replace('/', "\\") } else { text };
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
            }))
            .on_action(cx.listener(|_, _: &CopyPathReference, _, cx| cx.emit(FileEditorEvent::CopyPathReference)))
            .on_action(cx.listener(|this, _: &ToggleSoftWrap, _, cx| this.toggle_view(|d| d.soft_wrap = !d.soft_wrap, cx)))
            .on_action(cx.listener(|this, _: &ToggleGutterIcons, _, cx| this.toggle_view(|d| d.show_gutter_icons = !d.show_gutter_icons, cx)))
            .on_action(cx.listener(|this, _: &ToggleIndentGuides, _, cx| this.toggle_view(|d| d.show_indent_guides = !d.show_indent_guides, cx)))
            .on_action(cx.listener(|this, _: &ToggleStickyLines, _, cx| this.toggle_view(|d| d.sticky_lines = !d.sticky_lines, cx)))
            .on_action(cx.listener(|this, _: &ToggleWhitespaces, _, cx| this.toggle_view(|d| d.show_whitespaces = !d.show_whitespaces, cx)))
            .on_action(cx.listener(|_, _: &ConfigureSoftWraps, window, cx| crate::ui::settings_dialog::open_page(None, "General", window, cx)))
            .on_action(cx.listener(|_, _: &ConfigureGutterIcons, window, cx| crate::ui::settings_dialog::open_page(None, "Gutter Icons", window, cx)))
            .on_action(cx.listener(Self::show_history))
            .on_action(cx.listener(Self::show_current_revision))
            .on_action(cx.listener(Self::show_diff))
            .on_action(cx.listener(Self::compare_with_clipboard))
            .on_action(cx.listener(|this, _: &RevealInFiles, _, cx| crate::ui::file_menus::reveal(&this.disk_path(), cx)))
            .on_action(cx.listener(|this, _: &OpenInTerminal, _, _| {
                let file = this.disk_path();
                crate::ui::file_menus::open_terminal(file.parent().unwrap_or(&file));
            }))
            .on_action(cx.listener(|this, _: &OpenInAssociatedApplication, _, cx| crate::ui::file_menus::open_with_system(&this.disk_path(), cx)))
            // Android Studio's editor has no header: the tab names the file,
            // the status bar has the path and the lock. Only the image
            // editor's toolbar and a split editor's Code / Split / Design.
            .when(has_image, |el| el.child(
                h_flex()
                    .h(px(crate::ui::common::header_height()))
                    .px_2()
                    .gap_1()
                    .border_b_1()
                    .border_color(palette.border)
                    .text_sm()
                    .child(common::icon(common::file_icon(&self.path)))
                    .child(div().child(title))
                    .when_some(image_info, |el, info| el.child(div().text_xs().text_color(palette.text_secondary).child(info)))
                    .child(div().flex_1())
                    .child({
                        // IntelliJ's image editor toolbar.
                        let zoom = |id: &'static str, icon: icons::AsIcon, tooltip: &'static str, to: fn(Option<f32>) -> Option<f32>| {
                            tool_button(id, icon, tooltip).on_click(cx.listener(move |this, _, _, cx| {
                                this.zoom = to(this.zoom.or(Some(this.fit_zoom())));
                                cx.notify();
                            }))
                        };
                        h_flex()
                            .gap_1()
                            .child(zoom("image-zoom-in", icons::ZOOM_IN, "Zoom In", |z| z.map(|z| (z * 1.5).min(32.))))
                            .child(zoom("image-zoom-out", icons::ZOOM_OUT, "Zoom Out", |z| z.map(|z| (z / 1.5).max(1. / 32.))))
                            .child(zoom("image-actual", icons::ACTUAL_ZOOM, "Actual Size", |_| Some(1.)))
                            .child(zoom("image-fit", icons::FIT_CONTENT, "Fit Zoom to Window", |_| None).on_click(cx.listener(|this, _, _, cx| {
                                this.zoom = None;
                                cx.notify();
                            })))
                    }),
            ))
            .when_some(vector_buttons, |el, buttons| el.child(
                h_flex()
                    .h(px(crate::ui::common::header_height()))
                    .px_2()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(div().flex_1())
                    .child(buttons),
            ))
            .when_some(self.error.clone().or_else(|| self.notice.clone()), |el, error| {
                el.child(div().px_2().py_1().text_sm().text_color(palette.status_conflict).child(error))
            })
            .when_some(self.revision.is_none().then(|| crate::ui::sync_service::SyncService::editor_banner(cx)).flatten(), |el, banner| el.child(banner))
            .when_some(self.strings_banner(cx), |el, banner| el.child(banner))
            .when_some(self.decompiled_banner(cx), |el, banner| el.child(banner))
            .child(self.find.clone())
            .when_some(self.annotation.as_ref().and_then(|a| a.error.clone()), |el, error| {
                el.child(div().px_2().py_1().text_sm().text_color(palette.status_conflict).child(format!("Cannot annotate: {error}")))
            })
            .when_some(image_body, |el, body| el.child(body))
            .when(!has_image, |el| el.child(
                div().relative().flex_1().min_h_0().child(
                    h_flex().size_full().children(annotation_gutter).child(div().flex_1().min_w_0().h_full().when(vector_design, |el| el.flex_none().w(px(0.)).overflow_hidden()).text_size(px(crate::ui::diff_panes::font_size())).child(
                    Editor::new(&self.state)
                        .h_full()
                        // Settings › Editor › Font's size: the editor's own
                        // style comes after the theme's code size it sets.
                        .text_size(px(crate::ui::diff_panes::font_size()))
                        .bordered(false)
                        .readonly(read_only)
                        .context_menu_with(move |menu: NativeMenu, capabilities, _, cx| {
                            let java_file = java_file;
                            // The gutter has IntelliJ's gutter menu instead.
                            if gutter_click.replace(false) {
                                let view = crate::settings::Settings::get(cx).diff.clone();
                                let appearance = NativeMenu::new()
                                    .menu_with_check("Show Line Numbers", view.show_line_numbers, Box::new(ToggleLineNumbers))
                                    .menu_with_check("Show Gutter Icons", view.show_gutter_icons, Box::new(ToggleGutterIcons))
                                    .menu_with_check("Show Indent Guides", view.show_indent_guides, Box::new(ToggleIndentGuides))
                                    .menu_with_check("Show Sticky Lines", view.sticky_lines, Box::new(ToggleStickyLines))
                                    .menu_with_check("Show Whitespaces", view.show_whitespaces, Box::new(ToggleWhitespaces));
                                let bookmarked = bookmark_file
                                    .as_ref()
                                    .zip(gutter_line.get())
                                    .and_then(|(f, l)| crate::bookmarks::Bookmarks::get(cx).at(f, Some(l as u32)).map(|b| b.mnemonic.is_some()));
                                return menu
                                    .menu(if annotated { "Close Annotations" } else { "Annotate with Git Blame" }, Box::new(AnnotateFile))
                                    .separator()
                                    .menu_with_disabled(if bookmarked.is_some() { "Remove Bookmark" } else { "Add Bookmark" }, bookmark_file.is_none(), Box::new(ToggleBookmark))
                                    .menu_with_disabled(
                                        if bookmarked == Some(true) { "Edit Mnemonic…" } else { "Add Mnemonic Bookmark…" },
                                        bookmark_file.is_none(),
                                        Box::new(ToggleBookmarkWithMnemonic),
                                    )
                                    .separator()
                                    .menu_with_check("Soft-Wrap", view.soft_wrap, Box::new(ToggleSoftWrap))
                                    .menu("Configure Soft Wraps…", Box::new(ConfigureSoftWraps))
                                    .separator()
                                    .submenu("Appearance", appearance)
                                    .menu("Configure Gutter Icons…", Box::new(ConfigureGutterIcons));
                            }
                            // Android Studio's editor menu (IntelliJ's EditorPopupMenu):
                            // Cut and Copy only on a selection, then Find Usages / Go To /
                            // Folding, Rename / Refactor / Generate, Open In, Git, Local
                            // History, Compare with Clipboard.
                            let selected = capabilities.has_selection();
                            let mut menu = menu.menu("Show Context Actions", Box::new(fixes::ShowContextActions)).separator();
                            if selected && !read_only {
                                menu = menu.menu("Cut", Box::new(Cut));
                            }
                            if selected {
                                menu = menu.menu("Copy", Box::new(Copy));
                            }
                            if !read_only {
                                menu = menu.menu("Paste", Box::new(Paste));
                            }
                            // IntelliJ words Go To's super item by what the caret is in.
                            let super_text = menu_editor
                                .upgrade()
                                .and_then(|editor| {
                                    let editor = editor.read(cx);
                                    let kotlin = editor.path.ends_with(".kt") || editor.path.ends_with(".kts");
                                    editor.code_index.as_ref()?.read(cx).super_of(&editor.path, capabilities.caret_line() as _).map(|of| of.menu_text(kotlin))
                                })
                                .unwrap_or("Super Method");
                            let menu = menu
                                .submenu("Copy / Paste Special", {
                                    // IntelliJ's Copy.Paste.Special: Paste as Plain Text after the copies.
                                    let special = NativeMenu::new().menu("Copy Reference", Box::new(editing::CopyReference)).menu("Copy Path/Reference…", Box::new(CopyPathReference));
                                    if read_only {
                                        special
                                    } else {
                                        special.menu("Paste as Plain Text", Box::new(editing::PastePlain)).menu("Paste from History…", Box::new(editing::PasteFromHistory))
                                    }
                                })
                                .separator()
                                .menu("Find Usages", Box::new(FindUsages))
                                .submenu(
                                    "Go To",
                                    NativeMenu::new()
                                        .menu("Declaration or Usages", Box::new(GotoDeclaration))
                                        .menu("Implementation(s)", Box::new(GotoImplementation))
                                        .menu("Type Declaration", Box::new(GotoTypeDeclaration))
                                        .menu(super_text, Box::new(GotoSuperMethod))
                                        .menu("Test", Box::new(GotoTest))
                                        .menu("Related Symbol…", Box::new(GotoRelated)),
                                )
                                .separator()
                                .submenu(
                                    "Folding",
                                    NativeMenu::new()
                                        .menu("Expand", Box::new(editing::ExpandRegion))
                                        .menu("Expand Recursively", Box::new(editing::ExpandRegionRecursively))
                                        .menu("Expand All", Box::new(editing::ExpandAllRegions))
                                        .separator()
                                        .menu("Collapse", Box::new(editing::CollapseRegion))
                                        .menu("Collapse Recursively", Box::new(editing::CollapseRegionRecursively))
                                        .menu("Collapse All", Box::new(editing::CollapseAllRegions))
                                        .separator()
                                        .submenu(
                                            "Expand to Level",
                                            NativeMenu::new()
                                                .menu("1", Box::new(editing::ExpandToLevel1))
                                                .menu("2", Box::new(editing::ExpandToLevel2))
                                                .menu("3", Box::new(editing::ExpandToLevel3))
                                                .menu("4", Box::new(editing::ExpandToLevel4))
                                                .menu("5", Box::new(editing::ExpandToLevel5)),
                                        )
                                        .submenu(
                                            "Expand All to Level",
                                            NativeMenu::new()
                                                .menu("1", Box::new(editing::ExpandAllToLevel1))
                                                .menu("2", Box::new(editing::ExpandAllToLevel2))
                                                .menu("3", Box::new(editing::ExpandAllToLevel3))
                                                .menu("4", Box::new(editing::ExpandAllToLevel4))
                                                .menu("5", Box::new(editing::ExpandAllToLevel5)),
                                        ),
                                )
                                .separator()
                                .menu_with_disabled("Rename…", read_only, Box::new(RenameElement))
                                .submenu(
                                    "Refactor",
                                    NativeMenu::new()
                                        .menu_with_disabled("Rename…", read_only, Box::new(RenameElement))
                                        .menu_with_disabled("Change Signature…", read_only, Box::new(ChangeSignature))
                                        .separator()
                                        .menu_with_disabled("Introduce Variable…", read_only, Box::new(IntroduceVariable))
                                        .menu_with_disabled("Introduce Constant…", read_only, Box::new(IntroduceConstant))
                                        .menu_with_disabled("Introduce Field…", read_only, Box::new(IntroduceField))
                                        .menu_with_disabled("Introduce Parameter…", read_only, Box::new(IntroduceParameter))
                                        .menu_with_disabled(if java_file { "Extract Method…" } else { "Extract Function…" }, read_only, Box::new(ExtractMethod))
                                        .separator()
                                        .menu_with_disabled("Inline…", read_only, Box::new(editing::Inline))
                                        .separator()
                                        .menu_with_disabled("Move…", read_only, Box::new(MoveElement))
                                        .menu_with_disabled("Copy…", read_only, Box::new(CopyElement))
                                        .menu_with_disabled("Safe Delete…", read_only, Box::new(editing::SafeDelete)),
                                )
                                .menu_with_disabled("Generate…", read_only, Box::new(Generate))
                                .separator();
                            // In a test or a file with a main, IntelliJ's run context group: "Run 'ExampleUnitTest'".
                            // (The input is being updated: the caret's line comes with the menu.)
                            let test = menu_editor.upgrade().and_then(|editor| editor.read(cx).run_mark_at(capabilities.caret_line() as _).map(|mark| mark.name()));
                            let menu = match test {
                                Some(name) => menu
                                    .menu(format!("Run '{name}'"), Box::new(test_marks::RunTestAtCaret))
                                    .menu(format!("Debug '{name}'"), Box::new(breakpoints::DebugTestAtCaret))
                                    .separator(),
                                None => menu,
                            };
                            let menu = menu
                                .submenu(
                                    "Open In",
                                    NativeMenu::new()
                                        .menu("Project View", Box::new(crate::ui::workspace::SelectInProject))
                                        .menu(crate::ui::file_menus::EXPLORER, Box::new(RevealInFiles))
                                        .menu("Terminal", Box::new(OpenInTerminal))
                                        .menu("Associated Application", Box::new(OpenInAssociatedApplication)),
                                )
                                .separator();
                            let git = NativeMenu::new()
                                .menu("Show History for Selection", Box::new(ShowSelectionHistory))
                                .menu(if annotated { "Close Annotations" } else { "Annotate with Git Blame" }, Box::new(AnnotateFile))
                                .menu("Show History", Box::new(ShowFileHistory))
                                .menu("Show Current Revision", Box::new(ShowCurrentRevision))
                                .menu("Show Diff", Box::new(ShowFileDiff))
                                .menu_with_disabled("Rollback Lines", read_only, Box::new(RollbackLines))
                                .separator()
                                .menu("Open on GitHub / GitLab", Box::new(OpenOnHosting))
                                .menu("Create Gist…", Box::new(CreateGist));
                            let menu = if versioned { menu.submenu("Git", git) } else { menu };
                            menu.submenu(
                                    "Local History",
                                    NativeMenu::new()
                                        .menu("Show History", Box::new(crate::ui::workspace::ShowLocalHistory))
                                        .menu_with_disabled("Show History for Selection…", read_only, Box::new(ShowLocalSelectionHistory))
                                        .separator()
                                        .menu("Put Label…", Box::new(crate::ui::workspace::PutLocalHistoryLabel)),
                                )
                                .separator()
                                .menu_with_disabled("Compare with Clipboard", read_only, Box::new(CompareWithClipboard))
                        }),
                )).when(!vector_design, |el| el.child(self.render_error_stripe(cx))).children(vector_pane).children(manifest_pane))
                .child(self.gutter_probe())
                // Design shows the drawable alone: no gutter.
                .when(!self.coverage.is_empty() && !vector_design, |el| el.child(self.coverage_strip(cx)))
                .when(!read_only && !vector_design, |el| el.child(self.marker_strip(cx)))
                .when(!self.hierarchy.is_empty() && icons_shown && !vector_design, |el| el.child(self.hierarchy_strip(cx)))
                .children(bookmark_strip.filter(|_| !vector_design))
                .children(preview_strip.filter(|_| !vector_design))
                .children(test_strip.filter(|_| !vector_design))
                .children(breakpoint_strip.filter(|_| !vector_design))
                .when_some(hover_card, |el, (at, card)| {
                    el.child(deferred(anchored().position(point(at.x + px(12.), at.y + px(16.))).child(card)).with_priority(1))
                })
                .when_some(self.popup.zip(self.popup_anchor.get()), |el, (ix, at)| el.child(self.render_popup(ix, at, cx)))
                .children(self.render_expression_highlight(cx))
                .children(self.render_template_stops(cx))
                .children(self.render_in_place(cx))
                .children(self.render_template_lookup(cx))
                .children(self.render_parameter_info(cx))
                .children(self.render_import_hint(cx))
                .children(self.render_sticky_lines(cx))
                .children(self.render_context_info(cx))
                .children(self.render_type_info(cx))
                .children(self.render_context_actions(cx))
                .children(self.render_test_menu(cx))
                .children(self.render_color_edit(window, cx))
                .children(self.render_breakpoint_popup(cx))
                .children(self.render_hot_swap(cx)),
            ))
            .children(manifest_tabs)
    }
}

/// "6 imports", "1 import".
fn imports_count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "import" } else { "imports" })
}

/// Smart Keys › HTML/CSS for the XML typing handlers.
fn xml_typed_options(view: &crate::settings::DiffSettings, html: bool) -> crate::index::xml_typed::Options {
    crate::index::xml_typed::Options { closing_tag: view.xml_closing_tag, auto_close: view.xml_auto_close_tag, attribute_quotes: view.xml_attribute_quotes, sync_tags: view.xml_sync_tags, html }
}

/// Smart Keys' Home, End on a blank line, paired brackets / quotes, surrounding the selection,
/// Tab out of pairs, Unindent on Backspace, Enter's smart indent and
/// Insert pair '}'.
fn apply_smart_keys(state: &mut EditorState, view: &crate::settings::DiffSettings, window: &mut Window, cx: &mut Context<EditorState>) {
    state.set_smart_home(view.smart_home);
    state.set_smart_end(view.smart_end);
    state.set_auto_pairs(view.pair_brackets, view.pair_quotes);
    state.set_surround_selection(view.surround_selection);
    state.set_tab_out(view.tab_out);
    state.set_insert_pair_brace(view.insert_pair_brace);
    state.set_kotlin_data_class_val(view.kotlin_data_class_val);
    state.set_smart_backspace(match view.unindent_on_backspace {
        crate::settings::BackspaceUnindent::Off => gpui_kit::component::input::SmartBackspace::Off,
        crate::settings::BackspaceUnindent::Indent => gpui_kit::component::input::SmartBackspace::Indent,
        crate::settings::BackspaceUnindent::Proper => gpui_kit::component::input::SmartBackspace::AutoIndent,
    });
    state.set_smart_indent(view.smart_indent, window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_languages_and_lines() {
        assert_eq!(language_for("app/src/main/java/A.kt"), "kotlin");
        assert_eq!(language_for("CMakeLists.txt"), "cmake");
        assert_eq!(language_for("native/jni.cpp"), "cpp");
        assert_eq!(language_for("README"), "plaintext");
        let text = "a\nbb\nccc\n";
        assert_eq!(line_start(text, 2), 5);
        assert_eq!(line_of(text, 5), 2);
    }
}

/// `text` with `range` replaced by `with` and the classes `imports`
/// imported where missing, as one edit: the range it replaces, its new
/// text, and how far the replaced range's content moved down.
fn with_imports(style: crate::domain::imports::ImportStyle, text: &str, range: Range<usize>, with: &str, imports: &[String]) -> (Range<usize>, String, usize) {
    use crate::domain::imports::{header, implicit_packages, import_edit, is_visible};
    let mut new_text = text.to_owned();
    new_text.replace_range(range.clone(), with);
    let (mut start, mut shift) = (range.start, 0);
    for qualified in imports {
        let h = header(&new_text);
        let imported: Vec<String> = h.imports.iter().map(|(_, q)| q.clone()).chain(h.wildcards.iter().map(|w| format!("{w}.*"))).collect();
        if is_visible(qualified, Some(&h.package), &imported, &implicit_packages(style)) {
            continue;
        }
        let (at, line) = import_edit(style, &new_text, qualified);
        if at > range.start + shift {
            continue;
        }
        new_text.insert_str(at, &line);
        start = start.min(at);
        shift += line.len();
    }
    let replacement = new_text[start..range.start + shift + with.len()].to_owned();
    (start..range.end, replacement, shift)
}

/// Every language Junction indexes, and the other files it opens, gets
/// keywords (or tags) in the editor's keyword color.
/// A Java class of the project by its simple or qualified name: its file
/// (project-relative) and text, this file's own text when it's here.
fn resolve_java_class(index: &Entity<CodeIndex>, root: &std::path::Path, own: &str, own_text: &str, class: &str, cx: &gpui_kit::App) -> Result<(String, String), String> {
    let not_found = || format!("Class {class} does not exist");
    let simple = class.rsplit('.').next().unwrap_or(class);
    let paths: Vec<String> = {
        let store = index.read(cx).index.clone();
        let store = store.read().map_err(|_| not_found())?;
        let mut paths: Vec<String> = store.project_symbols_named(simple).filter(|(p, _, s)| s.kind.is_type() && p.ends_with(".java")).map(|(p, _, _)| p.to_owned()).collect();
        paths.dedup();
        paths
    };
    // A qualified name: the class whose file's package it starts with.
    paths
        .iter()
        .filter_map(|p| if p == own { Some(own_text.to_owned()) } else { std::fs::read_to_string(root.join(p)).ok() }.map(|t| (p.clone(), t)))
        .find(|(_, t)| !class.contains('.') || class.starts_with(&format!("{}.", crate::domain::debugger::package_of(t))))
        .ok_or_else(not_found)
}

#[cfg(test)]
#[test]
fn every_language_highlights() {
    use gpui_kit::component::highlighter::SyntaxHighlighter;
    register_grammars();
    let theme = crate::theme::editor_colors(true);
    let keyword = theme.style.syntax.keyword.map(gpui_kit::HighlightStyle::from).and_then(|s| s.color);
    let tag = theme.style.syntax.tag.map(gpui_kit::HighlightStyle::from).and_then(|s| s.color);
    let samples = [
        ("a.c", "static int main(void) { return 0; }", "return"),
        ("b.c", "unsigned long x = 0;", "unsigned long"),
        ("c.c", "int main(int argc) { char c; }", "char"),
        ("d.c", "int main(int argc) { char c; }", "int"),
        ("b.cpp", "int x = 0;", "int"),
        ("B.java", "class B { int x; }", "int"),
        ("b.rs", "fn f(x: i32) {}", "i32"),
        ("a.h", "typedef struct point { int x; } point;", "struct"),
        ("a.cpp", "namespace demo { class Foo {}; }", "namespace"),
        ("a.m", "@interface Foo : NSObject\n@end\n", "@interface"),
        ("a.mm", "@implementation Foo\n@end\n", "@implementation"),
        ("a.rs", "pub fn main() { let x = 1; }", "let"),
        ("a.go", "package main\nfunc main() { return }", "func"),
        ("A.java", "public class A { }", "class"),
        ("A.kt", "class A { fun f() = 1 }", "fun"),
        ("a.swift", "func f() -> Int { return 1 }", "func"),
        ("a.dart", "class A { void f() { return; } }", "class"),
        ("a.v", "module main\nfn main() {\n\tmut x := 1\n\treturn\n}\n", "fn"),
        ("a.js", "const x = 1; function f() { return x; }", "function"),
        ("a.ts", "interface A { x: number }", "interface"),
        ("a.tsx", "const a = <div/>; export default a;", "const"),
        ("a.py", "def f():\n    return 1\n", "def"),
        ("build.gradle", "plugins { id 'java' }\nif (true) { def x = 1 }\n", "def"),
        ("a.sh", "if true; then echo hi; fi", "if"),
        ("a.sql", "SELECT a FROM b;", "SELECT"),
        ("a.lua", "local x = 1", "local"),
        ("a.rb", "def f\nend\n", "def"),
        ("a.cs", "class A { }", "class"),
        ("CMakeLists.txt", "if(WIN32)\nendif()\n", "if"),
        ("a.proto", "syntax = \"proto3\";\nmessage A { int32 x = 1; }", "message"),
        ("a.scala", "object A { val x = 1 }", "object"),
        ("a.php", "<?php function f() { return 1; }", "function"),
    ];
    for (name, text, word) in samples {
        let language = language_for(name);
        let rope = gpui_kit::component::Rope::from_str(text);
        let mut highlighter = SyntaxHighlighter::new(language);
        highlighter.update(None, &rope, None);
        let at = text.find(word).unwrap();
        let styles = highlighter.styles(&(0..text.len()), &theme);
        let color = styles.iter().find(|(r, _)| r.start <= at && at < r.end).and_then(|(_, s)| s.color);
        assert_eq!(color, keyword, "{name} ({language}): {word:?} in {styles:?}");
    }
    for (name, text, word) in [("a.xml", "<manifest package=\"a\"><app/></manifest>", "manifest"), ("a.html", "<div class=\"a\"></div>", "div")] {
        let rope = gpui_kit::component::Rope::from_str(text);
        let mut highlighter = SyntaxHighlighter::new(language_for(name));
        highlighter.update(None, &rope, None);
        let at = text.find(word).unwrap();
        let styles = highlighter.styles(&(0..text.len()), &theme);
        let color = styles.iter().find(|(r, _)| r.start <= at && at < r.end).and_then(|(_, s)| s.color);
        assert!(color.is_some() && (color == tag || color == keyword), "{name}: {styles:?}");
    }
}

/// A `.kt` and a `.kts` each get their own reading, over any part of the
/// text and after an edit.
#[cfg(test)]
#[test]
fn kotlin_and_java_are_highlighted_by_their_parsers() {
    use gpui_kit::component::highlighter::SyntaxHighlighter;
    register_grammars();
    let theme = crate::theme::editor_colors(true);
    let color = |name: &str| theme.style(name).and_then(|s| s.color);
    let colors_in = |highlighter: &SyntaxHighlighter, range: std::ops::Range<usize>, text: &str| -> Vec<(String, Option<gpui_kit::Hsla>)> {
        let styles = highlighter.styles(&range, &theme);
        styles.into_iter().filter(|(_, s)| s.color.is_some()).map(|(r, s)| (text[r].to_owned(), s.color)).collect()
    };
    for (path, property) in [("a/B.kt", "constant"), ("build.gradle.kts", "property")] {
        let mut highlighter = SyntaxHighlighter::new(&highlighted_as("kotlin".to_owned(), path));
        assert_eq!(highlighter.language().as_ref(), "kotlin");
        for text in ["val data = 1\nfoo(\n", "/* a\nb */ val data = null\n"] {
            highlighter.update(None, &gpui_kit::component::Rope::from_str(text), None);
            assert!(highlighter.tree().is_some());
            let at = text.find("val").unwrap();
            let line = colors_in(&highlighter, at..at + 8, text);
            assert_eq!(line, [("val".to_owned(), color("keyword")), ("data".to_owned(), color(property))], "{path}: {text}");
        }
        assert_eq!(colors_in(&highlighter, 3..6, "/* a\nb */ val data = null\n"), [("a\nb".to_owned(), color("comment"))]);
    }
    assert_eq!(highlighted_as("java".to_owned(), "A.kt"), "java");
    // Java's, too.
    let text = "class A {\n    int a = b.c(\n";
    let mut highlighter = SyntaxHighlighter::new("java");
    highlighter.update(None, &gpui_kit::component::Rope::from_str(text), None);
    assert_eq!(colors_in(&highlighter, 14..26, text), [("int".to_owned(), color("keyword")), ("a".to_owned(), color("property"))]);
}

/// The gutter's marks sorted by line with their slots, at most two a line:
/// up, then down, as IntelliJ orders them.
fn slotted(mut marks: Vec<crate::index::hierarchy::GutterMark>) -> Vec<(u32, usize, crate::index::hierarchy::GutterMark)> {
    marks.sort_by_key(|m| (m.line, m.kind.goes_down()));
    let mut out: Vec<(u32, usize, crate::index::hierarchy::GutterMark)> = Vec::with_capacity(marks.len());
    for m in marks {
        let slot = out.iter().rev().take_while(|(l, _, _)| *l == m.line).count();
        if slot < 2 {
            out.push((m.line, slot, m));
        }
    }
    out
}


/// A change of a function's signature and what it touches: its calls in
/// its own file and elsewhere, and its overrides.
pub(super) struct SignatureChange {
    style: crate::domain::imports::ImportStyle,
    text: String,
    signature: crate::domain::change_signature::Signature,
    own: String,
    here: Vec<crate::domain::introduce_parameter::CallSite>,
    elsewhere: Vec<crate::usecase::update_calls::CallingFile>,
    overrides: Vec<(String, String, crate::domain::change_signature::Signature)>,
    files: Option<crate::infra::project_files::DiskFiles>,
}

impl SignatureChange {
    fn calls(&self) -> usize {
        self.here.len() + self.elsewhere.iter().map(|f| f.calls.len()).sum::<usize>()
    }

    /// Applies `request`: this file in the editor (one undo), the others on disk.
    fn apply(&self, editor: &mut FileEditor, title: &str, request: &crate::domain::change_signature::SignatureRequest, window: &mut Window, cx: &mut Context<FileEditor>) {
        use crate::domain::change_signature::{call_edits, edits, override_request, Signature};
        use crate::domain::imports::ImportStyle;
        use crate::domain::introduce_parameter::{apply, Edit};
        use crate::usecase::update_calls;
        let (text, signature, own) = (&self.text, &self.signature, &self.own);
        if editor.text(cx) != *text {
            return FileEditor::hint(title, "The file changed; try again", window, cx);
        }
        let mut changes = match edits(self.style, text, signature, &self.here, request) {
            Ok(changes) => changes,
            Err(message) => return FileEditor::hint(title, message, window, cx),
        };
        // An override's declaration and its parameters' uses (no calls: they're ours).
        let override_edits = |path: &str, text: &str, other: &Signature| {
            let file_style = if path.ends_with(".java") { ImportStyle::Java } else { ImportStyle::Kotlin };
            edits(file_style, text, other, &[], &override_request(signature, other, request)).unwrap_or_default()
        };
        for (path, other_text, other) in &self.overrides {
            // This file's: from the text as it is now, at the same offsets.
            if path == own && other_text == text {
                changes.extend(override_edits(path, text, other));
            }
        }
        let caret = signature.name_range.start;
        let new = apply(text, changes);
        editor.replace_text(text, &new, caret.min(new.len()), window, cx);
        let declarations = |path: &str| -> Vec<Edit> { self.overrides.iter().filter(|(p, _, _)| p == path && p != own).flat_map(|(p, t, o)| override_edits(p, t, o)).collect() };
        let mut written = self.files.as_ref().map_or_else(Vec::new, |files| {
            update_calls::rewrite(files, &self.elsewhere, &|f| {
                let file_style = if f.path.ends_with(".java") { ImportStyle::Java } else { ImportStyle::Kotlin };
                let mut out: Vec<_> = f.calls.iter().flat_map(|c| call_edits(file_style, signature, request, c)).collect();
                // The file as read for its calls: the override's offsets hold if it's unchanged.
                if self.overrides.iter().any(|(p, t, _)| *p == f.path && *t == f.text) {
                    out.extend(declarations(&f.path));
                }
                out
            })
        });
        // Overrides in files without calls.
        if let Some(files) = self.files.as_ref() {
            use crate::domain::project_files::ProjectFiles;
            let mut seen = std::collections::HashSet::new();
            for (path, other_text, _) in self.overrides.iter().filter(|(p, _, _)| p != own && !self.elsewhere.iter().any(|f| &f.path == p)) {
                if seen.insert(path.clone()) && files.write(path, &apply(other_text, declarations(path))).is_ok() {
                    written.push(path.clone());
                }
            }
        }
        if !written.is_empty() {
            cx.emit(FileEditorEvent::FilesWritten(written));
        }
    }
}

