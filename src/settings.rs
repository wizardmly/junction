//! User settings (Settings › Version Control › Git), saved as `key=value`
//! lines in the platform config directory.

use std::path::PathBuf;

use gpui_kit::{App, Global};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateMethod {
    #[default]
    Merge,
    Rebase,
}

/// What happens to a file the IDE creates in a repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddNewFiles {
    Ask,
    Add,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Version Control › Confirmation › "When files are created".
    pub add_new_files: AddNewFiles,
    pub dark: bool,
    /// Editor › Code Style.
    pub code_style: crate::domain::code_style::CodeStyle,
    /// Appearance › Theme: "Sync with OS" (then `dark` follows the system).
    pub theme_follows_system: bool,
    /// Appearance › "Compact mode": smaller toolbars, stripes and rows.
    pub compact: bool,
    /// System Settings › "Reopen projects on startup".
    pub reopen_projects: bool,
    /// System Settings › "Confirm before exiting the IDE".
    pub confirm_exit: bool,
    /// System Settings › Sync external changes: "When switching to the IDE
    /// window or opening an editor tab".
    pub sync_on_activation: bool,
    /// … "Periodically when the IDE is inactive".
    pub sync_in_background: bool,
    /// Tool window layout, `name:side` in stripe order (see ui::tool_windows).
    pub tool_windows: String,
    /// Left, right and bottom tool window sizes.
    pub tool_window_sizes: [u32; 3],
    /// "Enable staging area": the Commit tool window shows Staged and
    /// Unstaged trees instead of changelists with checkboxes.
    pub staging_area: bool,
    pub update_method: UpdateMethod,
    /// "Clean working tree using": stash (default) or shelve.
    pub update_shelve: bool,
    /// Multi-root projects: "Execute branch operations on all roots".
    pub sync_branches: bool,
    /// Ctrl+T shows the Update Project dialog; its "Don't show again"
    /// turns this off and the remembered options are used directly.
    pub update_dialog: bool,
    /// "Auto-update if push of the current branch was rejected".
    pub auto_update_on_push_rejected: bool,
    /// "Warn if CRLF line separators are about to be committed".
    pub warn_crlf: bool,
    /// Commit message right margin, also used for the first-line hint.
    pub commit_subject_limit: usize,
    /// "Warn when committing in detached HEAD or during rebase".
    pub warn_detached_head: bool,
    /// Commit › "Warn about files larger than N MB" (most Git hosts reject
    /// big files); 0 turns the check off.
    pub large_file_mb: u32,
    /// Editor › General › Console: "Override console cycle buffer size",
    /// in KB; 0 keeps IntelliJ's default of 1024 KB.
    pub console_buffer_kb: u32,
    /// Commit › "Use non-modal commit interface": Commit (Ctrl+K) works in
    /// the Commit tool window; off, it opens the modal Commit Changes dialog.
    pub non_modal_commit: bool,
    /// "Add the 'cherry picked from <hash>' suffix when picking commits
    /// pushed to protected branches".
    pub cherry_pick_suffix: bool,
    /// "Show Push dialog for Commit and Push", optionally "only for commits
    /// to protected branches"; otherwise Commit and Push pushes directly.
    pub commit_push_dialog: bool,
    pub commit_push_dialog_protected_only: bool,
    /// Editor › Font › Size, in tenths of a point (the editor, diff and merge viewers).
    pub editor_font_tenths: u32,
    /// The size Reset Font Size in All Editors goes back to, once Increase /
    /// Decrease Font Size in All Editors changed it (IntelliJ's
    /// `fontSizeToResetEditor`); `None` while it is the size above.
    pub editor_font_reset_tenths: Option<u32>,
    /// "Protected branches": force push is refused for these (comma-separated).
    pub protected_branches: String,
    /// Commit options remembered between commits.
    pub sign_off: bool,
    pub run_hooks: bool,
    pub cleanup_message: bool,
    /// "Update branch info": fetch every N minutes so the branches popup and
    /// the Log show incoming commits; 0 turns it off.
    pub fetch_interval_minutes: u32,
    /// "Path to Git executable"; empty means `git` on PATH.
    pub git_executable: String,
    /// "Use credential helper".
    pub use_credential_helper: bool,
    /// The Log's View Options, remembered between sessions.
    pub log: LogSettings,
    /// The diff and merge viewers' gear menu.
    pub diff: DiffSettings,
    /// The Project tool window's ⋮ options.
    pub project: ProjectSettings,
    /// Commit tool window › View Options.
    pub commit_group_by_directory: bool,
    pub commit_group_by_module: bool,
    pub commit_group_by_repository: bool,
    pub commit_show_ignored: bool,
    /// Breakpoints dialog › Group by File.
    pub breakpoints_group_by_file: bool,
    /// Languages & Frameworks: ask language servers first for navigation.
    pub use_language_servers: bool,
    /// Build, Execution, Deployment › Compiler › "Compile on save": saving
    /// a Kotlin or Java file compiles its Gradle module in the background
    /// and marks the compiler's errors in the editor.
    pub compile_on_save: bool,
    /// Build Variants: the variant of each module, keyed `build root|:module`.
    pub build_variants: std::collections::BTreeMap<String, String>,
    /// Build Tools › Gradle › Gradle JDK, keyed by build root: a
    /// `domain::jdk::GradleJdk` key; none picks one as Android Studio would.
    pub gradle_jdk: std::collections::BTreeMap<String, String>,
    /// Build Tools › Gradle › Distribution, keyed by build root: a Gradle
    /// installation folder ("Specified location"); none runs the wrapper.
    pub gradle_distribution: std::collections::BTreeMap<String, String>,
    /// Build Tools › Gradle › Gradle user home; empty is Gradle's own
    /// (`GRADLE_USER_HOME`, else ~/.gradle).
    pub gradle_user_home: String,
    /// Offline work: Gradle runs with `--offline`.
    pub gradle_offline: bool,
    /// The device the last run used (its Device Manager id).
    pub run_device: String,
    /// The Project window's view last picked between Android and Project
    /// (its label); empty lets an Android project open in Android.
    pub project_view: String,
    /// The Settings page last shown; it opens there again, as IntelliJ's
    /// `settings.editor.selected.configurable`.
    pub settings_page: String,
    /// Select Multiple Devices…: the devices a run targets together (their
    /// Device Manager ids); empty runs on `run_device`.
    pub run_devices: Vec<String>,
    /// Settings › Editor › Intentions: the families turned off
    /// (`Kotlin/Convert to block body`).
    pub disabled_intentions: Vec<String>,
    /// Per-language server command overrides (`rust` → `rust-analyzer`);
    /// "off" disables that language's server.
    pub language_servers: std::collections::BTreeMap<String, String>,
    /// Run Anything's recent commands by project directory, oldest first.
    pub run_anything_history: std::collections::BTreeMap<String, Vec<String>>,
}

/// The Log's View Options: columns, references, highlighting and sorting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogSettings {
    pub show_author: bool,
    pub show_date: bool,
    pub show_hash: bool,
    /// "5 minutes ago" instead of "Today 10:15".
    pub relative_dates: bool,
    /// One reference label per row plus a count.
    pub compact_refs: bool,
    /// Reference labels before the subject (else after it, right-aligned).
    pub refs_on_left: bool,
    /// Draw long edges whole instead of cutting them into arrows.
    pub show_long_edges: bool,
    pub highlight_mine: bool,
    pub highlight_merges: bool,
    pub highlight_current_branch: bool,
    pub highlight_not_merged: bool,
    /// `--date-order` instead of IntelliSort's topological order.
    pub sort_by_date: bool,
    /// The changed files of the selected commit: Group By › Directory / Module.
    pub changes_by_directory: bool,
    pub changes_by_module: bool,
    /// Author, date and hash column widths (dragged at their left edge).
    pub columns: [u32; 3],
    /// A file's History tab, as IntelliJ keeps its own UI properties for it:
    /// the details under the table, the diff preview (below, or to the
    /// right, IntelliJ's default), the Author / Date / Hash columns and the committer's time.
    pub history_details: bool,
    pub history_diff: bool,
    pub history_diff_right: bool,
    pub history_author: bool,
    pub history_date: bool,
    pub history_hash: bool,
    pub history_commit_time: bool,
}

pub const TOOL_WINDOW_SIZES: [u32; 3] = [340, 340, 380];

pub const LOG_COLUMNS: [u32; 3] = [150, 140, 76];

impl Default for LogSettings {
    fn default() -> Self {
        Self {
            show_author: true,
            show_date: true,
            show_hash: false,
            relative_dates: false,
            compact_refs: false,
            refs_on_left: false,
            show_long_edges: false,
            highlight_mine: true,
            highlight_merges: true,
            highlight_current_branch: false,
            highlight_not_merged: false,
            columns: LOG_COLUMNS,
            sort_by_date: false,
            changes_by_directory: true,
            changes_by_module: false,
            history_details: false,
            history_diff: true,
            history_diff_right: true,
            history_author: true,
            history_date: true,
            history_hash: false,
            history_commit_time: false,
        }
    }
}

/// How the Project tool window orders siblings (⋮ › Sort By).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ProjectSort {
    #[default]
    Name,
    Type,
    Modified,
}

/// The Project tool window's ⋮ menu: Behavior, Appearance and Sort By.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectSettings {
    /// Behavior › Always Select Opened File.
    pub autoscroll_from_source: bool,
    /// Behavior › Open Files with Single Click.
    pub single_click: bool,
    /// Behavior › Enable Preview Tab: a single click shows the file in one
    /// reused, italic tab until it is edited or opened for real.
    pub preview_tab: bool,
    /// Appearance › Compact Middle Packages.
    pub compact_middle: bool,
    /// Appearance › Show Excluded Files.
    pub show_excluded: bool,
    /// Sort By › Folders Always on Top.
    pub folders_on_top: bool,
    pub sort: ProjectSort,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self { autoscroll_from_source: false, single_click: false, preview_tab: false, compact_middle: true, show_excluded: true, folders_on_top: true, sort: ProjectSort::Name }
    }
}

impl ProjectSettings {
    fn fields(&mut self) -> [(&'static str, &mut bool); 6] {
        [
            ("project_autoscroll_from_source", &mut self.autoscroll_from_source),
            ("project_single_click", &mut self.single_click),
            ("project_preview_tab", &mut self.preview_tab),
            ("project_compact_middle", &mut self.compact_middle),
            ("project_show_excluded", &mut self.show_excluded),
            ("project_folders_on_top", &mut self.folders_on_top),
        ]
    }
}

/// The diff and merge viewers' gear menu, shared by both as in IntelliJ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffSettings {
    pub show_line_numbers: bool,
    pub show_whitespaces: bool,
    pub show_indent_guides: bool,
    /// Side-by-side: pad change blocks so both sides stay level.
    pub align_changes: bool,
    /// Long lines wrap at the pane's edge instead of scrolling sideways.
    pub soft_wrap: bool,
    /// Lines kept around changes when unchanged fragments are collapsed.
    pub context_lines: usize,
    /// The editor's gutter icons (implementation markers, bookmarks).
    pub show_gutter_icons: bool,
    /// The gutter menu's Highlighting Level.
    pub highlighting: HighlightingLevel,
    /// The gutter menu's Breadcrumbs: where each pane shows them.
    pub breadcrumbs: Breadcrumbs,
    /// Settings › Editor › Editor Tabs: the close button on each tab.
    pub tab_close_button: bool,
    /// Editor Tabs: modified files' tabs get a "*".
    pub tab_mark_modified: bool,
    /// Editor Tabs › Multiple rows: tabs wrap instead of scrolling in one row.
    pub tab_multiple_rows: bool,
    /// Editor Tabs: the least recently used tab closes past this many.
    pub tab_limit: usize,
    /// Editor › General › Auto Import › Java: Optimize imports on the fly.
    pub optimize_imports_java: bool,
    /// The same for Kotlin.
    pub optimize_imports_kotlin: bool,
    /// Editor › Code Editing › Refactorings: "Specify refactoring options"
    /// in the editor (true, IntelliJ's default) or in modal dialogs.
    pub refactor_in_editor: bool,
    /// The Rename dialog's options, kept as IntelliJ keeps them: Rename
    /// variables / inheritors / tests (`renameVariables`, `renameInheritors`,
    /// `RENAME_TESTS`, on by default), which a rename in the editor follows
    /// too; and "Search in comments and strings" for classes, methods and
    /// fields (`RENAME_SEARCH_IN_COMMENTS_FOR_*`, off by default).
    pub rename_variables: bool,
    pub rename_inheritors: bool,
    pub rename_tests: bool,
    /// The Delete dialog's "Safe delete (with usage search)", remembered
    /// (`SAFE_DELETE_WHEN_DELETE`).
    pub safe_delete_when_delete: bool,
    /// The Copy dialog's "Open copy in editor", remembered
    /// (`Copy.OpenInEditor`).
    pub open_copy_in_editor: bool,
    pub rename_comments_class: bool,
    pub rename_comments_method: bool,
    pub rename_comments_field: bool,
    /// Editor › General › Code Folding › Android: String References
    /// (shown as their values, on by default like AS).
    pub fold_android_strings: bool,
    /// Editor › General › Code Folding › Fold by default: File header
    /// (on by default, like IntelliJ).
    pub fold_file_header: bool,
    /// The same for Imports.
    pub fold_imports: bool,
    /// The same for Custom folding regions (off by default, like IntelliJ;
    /// `<editor-fold defaultstate="collapsed">` folds either way).
    pub fold_custom_regions: bool,
    /// Editor › General › Highlight on Caret Movement: Highlight usages of
    /// element at caret (on by default, like IntelliJ).
    pub highlight_usages_at_caret: bool,
    /// Editor › General › Appearance › Code Assistance: Show code lens on
    /// scrollbar hover (IntelliJ's `showEditorToolTip`, on by default).
    pub show_code_lens: bool,
    /// The inspection widget's ⋮ › 'Next Error' Action Goes Through:
    /// Problems with Highest Priority (true, IntelliJ's default) or All
    /// Problems (`NEXT_ERROR_ACTION_GOES_TO_ERRORS_FIRST`).
    pub next_error_errors_first: bool,
    /// Editor › Code Editing › "Show quick documentation on hover".
    pub quick_doc_on_hover: bool,
    /// Editor › Code Editing › "Tooltip delay", in milliseconds.
    pub tooltip_delay_ms: u32,
    /// The editor's inspection widget shows its counts; off is the ⋮ menu's
    /// Compact View (IntelliJ's `showInspectionWidget`).
    pub show_inspection_widget: bool,
    /// File Structure's gear: By Visibility, Alphabetically and Narrow
    /// down on typing (on by default, like IntelliJ's).
    pub structure_by_visibility: bool,
    pub structure_alphabetically: bool,
    pub structure_narrow_down: bool,
    /// File Structure's Inherited members checkbox (Ctrl+F12 again).
    pub structure_inherited: bool,
    /// The Structure tool window's View Options (IntelliJ's
    /// `StructureViewFactoryImpl` ACTIVE_ACTIONS): the Sort section's
    /// sorters and the Show section's Inherited, Non-public and Properties /
    /// Fields (the last two shown by default, like IntelliJ's reverted
    /// filters).
    pub view_alphabetically: bool,
    pub view_by_visibility: bool,
    pub view_inherited: bool,
    pub view_non_public: bool,
    pub view_properties: bool,
    /// The Structure tool window's ⋮: Navigate with Single Click (on by
    /// default, `AUTOSCROLL_MODE`) and Always Select Opened Element (off,
    /// `AUTOSCROLL_FROM_SOURCE`).
    pub view_single_click: bool,
    pub view_autoscroll_from_source: bool,
    /// Editor › General › Smart Keys (IntelliJ's defaults, all on): Home
    /// moves caret to first non-whitespace character, Insert paired
    /// brackets, Insert pair quote, and Enter's Smart indent.
    pub smart_home: bool,
    pub pair_brackets: bool,
    pub pair_quotes: bool,
    pub smart_indent: bool,
    /// Smart Keys: Surround selection on typing quote or brace.
    pub surround_selection: bool,
    /// Smart Keys: Jump outside closing bracket/quote with Tab when typing.
    pub tab_out: bool,
    /// Smart Keys › Enter: Insert pair '}'.
    pub insert_pair_brace: bool,
    /// Smart Keys › Kotlin: Auto-add val keyword to data/inline class
    /// constructor parameters.
    pub kotlin_data_class_val: bool,
    /// Editor › General › Code Completion: Match case (on), and whether
    /// it is "All letters" rather than "First letter only".
    pub completion_match_case: bool,
    pub completion_match_all_letters: bool,
    /// Smart Keys: End on blank line moves caret to indent position.
    pub smart_end: bool,
    /// Smart Keys: Unindent on Backspace.
    pub unindent_on_backspace: BackspaceUnindent,
    /// Smart Keys: Reformat on paste.
    pub reformat_on_paste: crate::domain::reformat::PasteReformat,
    /// Smart Keys › HTML/CSS: Insert closing tag on tag completion (`>`)
    /// and Auto-close tag on typing '</'.
    pub xml_closing_tag: bool,
    pub xml_auto_close_tag: bool,
    /// Smart Keys › HTML/CSS: Add quotes for attribute value on typing '='
    /// and attribute completion.
    pub xml_attribute_quotes: bool,
    /// Smart Keys › HTML/CSS: Simultaneous '<tag></tag>' editing.
    pub xml_sync_tags: bool,
    /// Editor › General › Sticky Lines: Show sticky lines while scrolling
    /// (on by default, as in IntelliJ 2024.1+ and Android Studio).
    pub sticky_lines: bool,
    /// Sticky Lines: Maximum number of lines (1–20, IntelliJ's 5).
    pub sticky_lines_limit: usize,
    /// Sticky Lines › Languages: the languages turned off, by `Lang::key`.
    pub sticky_lines_off: Vec<String>,
}

impl Default for DiffSettings {
    fn default() -> Self {
        Self {
            show_line_numbers: true,
            show_whitespaces: false,
            show_indent_guides: true,
            align_changes: false,
            soft_wrap: false,
            context_lines: 4,
            show_gutter_icons: true,
            highlighting: HighlightingLevel::AllProblems,
            breadcrumbs: Breadcrumbs::Hidden,
            tab_close_button: true,
            tab_mark_modified: false,
            tab_multiple_rows: false,
            tab_limit: 10,
            optimize_imports_java: false,
            optimize_imports_kotlin: false,
            refactor_in_editor: true,
            rename_variables: true,
            rename_inheritors: true,
            rename_tests: true,
            safe_delete_when_delete: true,
            open_copy_in_editor: true,
            rename_comments_class: false,
            rename_comments_method: false,
            rename_comments_field: false,
            fold_android_strings: true,
            fold_file_header: true,
            fold_imports: true,
            fold_custom_regions: false,
            highlight_usages_at_caret: true,
            show_code_lens: true,
            next_error_errors_first: true,
            quick_doc_on_hover: true,
            tooltip_delay_ms: 500,
            show_inspection_widget: true,
            structure_by_visibility: false,
            structure_alphabetically: false,
            structure_narrow_down: true,
            structure_inherited: false,
            view_alphabetically: false,
            view_by_visibility: false,
            view_inherited: false,
            view_non_public: true,
            view_properties: true,
            view_single_click: true,
            view_autoscroll_from_source: false,
            smart_home: true,
            pair_brackets: true,
            pair_quotes: true,
            smart_indent: true,
            surround_selection: true,
            tab_out: true,
            insert_pair_brace: true,
            kotlin_data_class_val: true,
            completion_match_case: true,
            completion_match_all_letters: false,
            smart_end: true,
            unindent_on_backspace: BackspaceUnindent::default(),
            reformat_on_paste: crate::domain::reformat::PasteReformat::default(),
            xml_closing_tag: true,
            xml_auto_close_tag: true,
            xml_attribute_quotes: true,
            xml_sync_tags: true,
            sticky_lines: true,
            sticky_lines_limit: 5,
            sticky_lines_off: Vec::new(),
        }
    }
}

/// IntelliJ's Highlighting Level: syntax colors stay on unless it is None
/// (the diff runs no inspections).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighlightingLevel {
    #[default]
    AllProblems,
    Syntax,
    None,
}

impl HighlightingLevel {
    pub const ALL: [HighlightingLevel; 3] = [HighlightingLevel::AllProblems, HighlightingLevel::Syntax, HighlightingLevel::None];

    pub fn label(self) -> &'static str {
        match self {
            HighlightingLevel::AllProblems => "All Problems",
            HighlightingLevel::Syntax => "Syntax",
            HighlightingLevel::None => "None",
        }
    }

    fn key(self) -> &'static str {
        match self {
            HighlightingLevel::AllProblems => "all",
            HighlightingLevel::Syntax => "syntax",
            HighlightingLevel::None => "none",
        }
    }
}

/// Smart Keys' "Unindent on Backspace" (IntelliJ's `SmartBackspaceMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackspaceUnindent {
    Off,
    /// To nearest indent position.
    Indent,
    /// To proper indent position (IntelliJ's default).
    #[default]
    Proper,
}

impl BackspaceUnindent {
    pub const ALL: [BackspaceUnindent; 3] = [BackspaceUnindent::Off, BackspaceUnindent::Indent, BackspaceUnindent::Proper];

    pub fn label(self) -> &'static str {
        match self {
            BackspaceUnindent::Off => "Disabled",
            BackspaceUnindent::Indent => "To nearest indent position",
            BackspaceUnindent::Proper => "To proper indent position",
        }
    }

    fn key(self) -> &'static str {
        match self {
            BackspaceUnindent::Off => "off",
            BackspaceUnindent::Indent => "indent",
            BackspaceUnindent::Proper => "proper",
        }
    }
}

/// Where the diff's breadcrumbs go (IntelliJ's Top / Bottom / Don't Show).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Breadcrumbs {
    Top,
    Bottom,
    #[default]
    Hidden,
}

impl Breadcrumbs {
    pub const ALL: [Breadcrumbs; 3] = [Breadcrumbs::Top, Breadcrumbs::Bottom, Breadcrumbs::Hidden];

    pub fn label(self) -> &'static str {
        match self {
            Breadcrumbs::Top => "Top",
            Breadcrumbs::Bottom => "Bottom",
            Breadcrumbs::Hidden => "Don't Show",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Breadcrumbs::Top => "top",
            Breadcrumbs::Bottom => "bottom",
            Breadcrumbs::Hidden => "hide",
        }
    }
}

impl DiffSettings {
    /// What completion lists match by.
    pub fn match_case(&self) -> crate::domain::completion::MatchCase {
        use crate::domain::completion::MatchCase;
        match (self.completion_match_case, self.completion_match_all_letters) {
            (false, _) => MatchCase::Off,
            (true, false) => MatchCase::FirstLetter,
            (true, true) => MatchCase::AllLetters,
        }
    }

    fn fields(&mut self) -> [(&'static str, &mut bool); 56] {
        [
            ("diff_completion_match_case", &mut self.completion_match_case),
            ("diff_completion_match_all_letters", &mut self.completion_match_all_letters),
            ("diff_smart_end", &mut self.smart_end),
            ("diff_insert_pair_brace", &mut self.insert_pair_brace),
            ("diff_kotlin_data_class_val", &mut self.kotlin_data_class_val),
            ("diff_tab_out", &mut self.tab_out),
            ("diff_surround_selection", &mut self.surround_selection),
            ("diff_smart_home", &mut self.smart_home),
            ("diff_pair_brackets", &mut self.pair_brackets),
            ("diff_pair_quotes", &mut self.pair_quotes),
            ("diff_smart_indent", &mut self.smart_indent),
            ("diff_xml_closing_tag", &mut self.xml_closing_tag),
            ("diff_xml_auto_close_tag", &mut self.xml_auto_close_tag),
            ("diff_xml_attribute_quotes", &mut self.xml_attribute_quotes),
            ("diff_xml_sync_tags", &mut self.xml_sync_tags),
            ("diff_sticky_lines", &mut self.sticky_lines),
            ("diff_structure_view_single_click", &mut self.view_single_click),
            ("diff_structure_view_autoscroll_from_source", &mut self.view_autoscroll_from_source),
            ("diff_structure_view_alphabetically", &mut self.view_alphabetically),
            ("diff_structure_view_by_visibility", &mut self.view_by_visibility),
            ("diff_structure_view_inherited", &mut self.view_inherited),
            ("diff_structure_view_non_public", &mut self.view_non_public),
            ("diff_structure_view_properties", &mut self.view_properties),
            ("diff_structure_inherited", &mut self.structure_inherited),
            ("diff_structure_by_visibility", &mut self.structure_by_visibility),
            ("diff_structure_alphabetically", &mut self.structure_alphabetically),
            ("diff_structure_narrow_down", &mut self.structure_narrow_down),
            ("diff_next_error_errors_first", &mut self.next_error_errors_first),
            ("diff_quick_doc_on_hover", &mut self.quick_doc_on_hover),
            ("diff_show_inspection_widget", &mut self.show_inspection_widget),
            ("diff_show_code_lens", &mut self.show_code_lens),
            ("diff_highlight_usages_at_caret", &mut self.highlight_usages_at_caret),
            ("diff_fold_android_strings", &mut self.fold_android_strings),
            ("diff_fold_file_header", &mut self.fold_file_header),
            ("diff_fold_imports", &mut self.fold_imports),
            ("diff_fold_custom_regions", &mut self.fold_custom_regions),
            ("diff_refactor_in_editor", &mut self.refactor_in_editor),
            ("diff_rename_variables", &mut self.rename_variables),
            ("diff_rename_inheritors", &mut self.rename_inheritors),
            ("diff_rename_tests", &mut self.rename_tests),
            ("diff_safe_delete_when_delete", &mut self.safe_delete_when_delete),
            ("diff_open_copy_in_editor", &mut self.open_copy_in_editor),
            ("diff_rename_comments_class", &mut self.rename_comments_class),
            ("diff_rename_comments_method", &mut self.rename_comments_method),
            ("diff_rename_comments_field", &mut self.rename_comments_field),
            ("diff_optimize_imports_java", &mut self.optimize_imports_java),
            ("diff_optimize_imports_kotlin", &mut self.optimize_imports_kotlin),
            ("diff_tab_close_button", &mut self.tab_close_button),
            ("diff_tab_multiple_rows", &mut self.tab_multiple_rows),
            ("diff_tab_mark_modified", &mut self.tab_mark_modified),
            ("diff_show_gutter_icons", &mut self.show_gutter_icons),
            ("diff_soft_wrap", &mut self.soft_wrap),
            ("diff_show_line_numbers", &mut self.show_line_numbers),
            ("diff_show_whitespaces", &mut self.show_whitespaces),
            ("diff_show_indent_guides", &mut self.show_indent_guides),
            ("diff_align_changes", &mut self.align_changes),
        ]
    }
}

impl LogSettings {
    fn fields(&mut self) -> [(&'static str, &mut bool); 21] {
        [
            ("log_changes_by_directory", &mut self.changes_by_directory),
            ("log_changes_by_module", &mut self.changes_by_module),
            ("log_show_author", &mut self.show_author),
            ("log_show_date", &mut self.show_date),
            ("log_show_hash", &mut self.show_hash),
            ("log_relative_dates", &mut self.relative_dates),
            ("log_compact_refs", &mut self.compact_refs),
            ("log_refs_on_left", &mut self.refs_on_left),
            ("log_show_long_edges", &mut self.show_long_edges),
            ("log_highlight_mine", &mut self.highlight_mine),
            ("log_highlight_merges", &mut self.highlight_merges),
            ("log_highlight_current_branch", &mut self.highlight_current_branch),
            ("log_highlight_not_merged", &mut self.highlight_not_merged),
            ("log_sort_by_date", &mut self.sort_by_date),
            ("history_show_details", &mut self.history_details),
            ("history_show_diff_preview", &mut self.history_diff),
            ("history_diff_preview_right", &mut self.history_diff_right),
            ("history_show_author", &mut self.history_author),
            ("history_show_date", &mut self.history_date),
            ("history_show_hash", &mut self.history_hash),
            ("history_commit_time", &mut self.history_commit_time),
        ]
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            code_style: Default::default(),
            dark: true,
            theme_follows_system: false,
            compact: false,
            reopen_projects: true,
            confirm_exit: true,
            add_new_files: AddNewFiles::Ask,
            sync_on_activation: true,
            sync_in_background: true,
            tool_windows: String::new(),
            tool_window_sizes: TOOL_WINDOW_SIZES,
            staging_area: false,
            update_method: UpdateMethod::Merge,
            update_shelve: false,
            sync_branches: true,
            update_dialog: true,
            use_language_servers: true,
            compile_on_save: true,
            build_variants: Default::default(),
            gradle_jdk: Default::default(),
            gradle_distribution: Default::default(),
            gradle_user_home: String::new(),
            gradle_offline: false,
            run_device: String::new(),
            project_view: String::new(),
            settings_page: String::new(),
            run_devices: Vec::new(),
            disabled_intentions: Vec::new(),
            run_anything_history: Default::default(),
            language_servers: Default::default(),
            auto_update_on_push_rejected: false,
            warn_crlf: true,
            commit_subject_limit: 72,
            warn_detached_head: true,
            non_modal_commit: true,
            large_file_mb: 50,
            console_buffer_kb: 0,
            cherry_pick_suffix: true,
            commit_push_dialog: true,
            commit_push_dialog_protected_only: false,
            editor_font_tenths: 125,
            editor_font_reset_tenths: None,
            protected_branches: "master, main".into(),
            sign_off: false,
            run_hooks: true,
            cleanup_message: false,
            fetch_interval_minutes: 10,
            git_executable: String::new(),
            use_credential_helper: true,
            log: LogSettings::default(),
            diff: DiffSettings::default(),
            project: ProjectSettings::default(),
            commit_group_by_directory: true,
            commit_group_by_module: false,
            commit_group_by_repository: true,
            commit_show_ignored: false,
            breakpoints_group_by_file: false,
        }
    }
}

impl Global for Settings {}

pub fn config_dir() -> Option<PathBuf> {
    let dir = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    let current = dir.join("Junction");
    // The app was called GitGlass before: carry its settings and accounts over once.
    let legacy = dir.join("GitGlass");
    if !current.exists() && legacy.is_dir() {
        let _ = std::fs::rename(&legacy, &current);
    }
    Some(current)
}

fn config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("settings.conf"))
}

const HISTORY_SEPARATOR: &str = "\n\u{1e}\n";
const HISTORY_LIMIT: usize = 20;

/// Recent commit messages, newest first (Commit Message History, Ctrl+M).
pub fn message_history() -> Vec<String> {
    let Some(path) = config_dir().map(|d| d.join("commit-messages.txt")) else { return Vec::new() };
    std::fs::read_to_string(path)
        .map(|text| text.split(HISTORY_SEPARATOR).filter(|m| !m.trim().is_empty()).map(str::to_owned).collect())
        .unwrap_or_default()
}

pub fn remember_message(message: &str) {
    let Some(dir) = config_dir() else { return };
    let message = message.trim();
    if message.is_empty() {
        return;
    }
    let mut history = message_history();
    history.retain(|m| m != message);
    history.insert(0, message.to_owned());
    history.truncate(HISTORY_LIMIT);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("commit-messages.txt"), history.join(HISTORY_SEPARATOR));
}

/// Recently opened repositories, newest first (the Welcome screen and project widget).
pub fn recent_projects() -> Vec<PathBuf> {
    let Some(path) = config_dir().map(|d| d.join("recent-projects.txt")) else { return Vec::new() };
    std::fs::read_to_string(path)
        .map(|text| text.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).collect())
        .unwrap_or_default()
}

/// Where Junction keeps the data of a folder that has no git folder to hold
/// it, keyed by its path.
pub fn folder_data_dir(folder: &std::path::Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    folder.hash(&mut hasher);
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    config_dir().unwrap_or_else(std::env::temp_dir).join("folders").join(format!("{name}-{:016x}", hasher.finish()))
}

pub fn remember_project(path: &std::path::Path) {
    let Some(dir) = config_dir() else { return };
    let mut recent = recent_projects();
    recent.retain(|p| p != path);
    recent.insert(0, path.to_path_buf());
    recent.truncate(HISTORY_LIMIT);
    let text: Vec<String> = recent.iter().map(|p| p.display().to_string()).collect();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("recent-projects.txt"), text.join("\n"));
}

pub fn forget_project(path: &std::path::Path) {
    let Some(dir) = config_dir() else { return };
    let mut recent = recent_projects();
    recent.retain(|p| p != path);
    let text: Vec<String> = recent.iter().map(|p| p.display().to_string()).collect();
    let _ = std::fs::write(dir.join("recent-projects.txt"), text.join("\n"));
}

impl Settings {
    pub fn editor_font_size(&self) -> f32 {
        self.editor_font_tenths as f32 / 10.
    }

    /// What Reset Font Size in All Editors goes back to.
    pub fn editor_font_reset(&self) -> u32 {
        self.editor_font_reset_tenths.unwrap_or(self.editor_font_tenths)
    }

    pub fn is_protected(&self, branch: &str) -> bool {
        self.protected_branches.split(',').map(str::trim).any(|p| !p.is_empty() && (p == branch || glob(p, branch)))
    }
}

/// `*` wildcards, as IntelliJ's protected-branch patterns allow.
fn glob(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((prefix, rest)) => {
            text.starts_with(prefix) && (0..=text.len() - prefix.len()).any(|i| glob(rest, &text[prefix.len() + i..]))
        }
    }
}

impl Settings {
    /// Whether an intention (by its title) is on in Settings › Editor › Intentions.
    pub fn intention_on(&self, kotlin: bool, title: &str) -> bool {
        let key = crate::domain::intentions::family_key(kotlin, crate::domain::intentions::family(title));
        !self.disabled_intentions.contains(&key)
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            let flag = value == "true";
            if settings.code_style.read(key, value) {
                continue;
            }
            match key {
                "theme" => {
                    settings.dark = value != "light";
                    settings.theme_follows_system = value == "system";
                }
                "theme_dark" => settings.dark = flag,
                "compact_mode" => settings.compact = flag,
                "reopen_projects" => settings.reopen_projects = flag,
                "confirm_exit" => settings.confirm_exit = flag,
                "add_new_files" => {
                    settings.add_new_files = match value {
                        "add" => AddNewFiles::Add,
                        "never" => AddNewFiles::Never,
                        _ => AddNewFiles::Ask,
                    }
                }
                "sync_on_activation" => settings.sync_on_activation = flag,
                "sync_in_background" => settings.sync_in_background = flag,
                "tool_windows" => settings.tool_windows = value.to_owned(),
                "tool_window_sizes" => {
                    let sizes: Vec<u32> = value.split(',').filter_map(|w| w.trim().parse().ok()).collect();
                    if let [l, r, b] = sizes[..] {
                        settings.tool_window_sizes = [l, r, b].map(|w| w.clamp(120, 2000));
                    }
                }
                "staging_area" => settings.staging_area = flag,
                "update_method" => {
                    settings.update_method = if value == "rebase" { UpdateMethod::Rebase } else { UpdateMethod::Merge }
                }
                "auto_update_on_push_rejected" => settings.auto_update_on_push_rejected = flag,
                "warn_crlf" => settings.warn_crlf = flag,
                "warn_detached_head" => settings.warn_detached_head = flag,
                "non_modal_commit" => settings.non_modal_commit = flag,
                "console_buffer_kb" => {
                    if let Ok(n) = value.parse() {
                        settings.console_buffer_kb = n;
                    }
                }
                "large_file_mb" => {
                    if let Ok(n) = value.parse() {
                        settings.large_file_mb = n;
                    }
                }
                "cherry_pick_suffix" => settings.cherry_pick_suffix = flag,
                "commit_push_dialog" => settings.commit_push_dialog = flag,
                "commit_push_dialog_protected_only" => settings.commit_push_dialog_protected_only = flag,
                "editor_font_size" => {
                    if let Ok(size) = value.parse::<f32>() {
                        settings.editor_font_tenths = (size.clamp(8., 32.) * 10.).round() as u32;
                    }
                }
                "editor_font_size_to_reset" => {
                    if let Ok(size) = value.parse::<f32>() {
                        settings.editor_font_reset_tenths = Some((size.clamp(8., 32.) * 10.).round() as u32);
                    }
                }
                "protected_branches" => settings.protected_branches = value.to_owned(),
                "sign_off" => settings.sign_off = flag,
                "run_hooks" => settings.run_hooks = flag,
                "cleanup_message" => settings.cleanup_message = flag,
                "log_columns" => {
                    let widths: Vec<u32> = value.split(',').filter_map(|w| w.trim().parse().ok()).collect();
                    if let [a, d, h] = widths[..] {
                        settings.log.columns = [a, d, h].map(|w| w.clamp(30, 800));
                    }
                }
                key if key.starts_with("log_") => {
                    if let Some((_, field)) = settings.log.fields().into_iter().find(|(k, _)| *k == key) {
                        *field = flag;
                    }
                }
                "diff_context_lines" => {
                    if let Ok(n) = value.parse() {
                        settings.diff.context_lines = n;
                    }
                }
                "diff_tooltip_delay_ms" => {
                    if let Ok(n) = value.parse::<u32>() {
                        settings.diff.tooltip_delay_ms = n.clamp(1, 5000);
                    }
                }
                "diff_sticky_lines_limit" => {
                    if let Ok(n) = value.parse::<usize>() {
                        settings.diff.sticky_lines_limit = n.clamp(1, 20);
                    }
                }
                "diff_sticky_lines_off" => {
                    settings.diff.sticky_lines_off = value.split(',').map(str::trim).filter(|k| !k.is_empty()).map(str::to_owned).collect();
                }
                "diff_tab_limit" => {
                    if let Ok(n) = value.parse::<usize>() {
                        settings.diff.tab_limit = n.clamp(1, 100);
                    }
                }
                "diff_highlighting_level" => {
                    if let Some(level) = HighlightingLevel::ALL.into_iter().find(|l| l.key() == value) {
                        settings.diff.highlighting = level;
                    }
                }
                "diff_reformat_on_paste" => {
                    if let Some(mode) = crate::domain::reformat::PasteReformat::ALL.into_iter().find(|m| m.key() == value) {
                        settings.diff.reformat_on_paste = mode;
                    }
                }
                "diff_unindent_on_backspace" => {
                    if let Some(mode) = BackspaceUnindent::ALL.into_iter().find(|m| m.key() == value) {
                        settings.diff.unindent_on_backspace = mode;
                    }
                }
                "diff_breadcrumbs" => {
                    if let Some(place) = Breadcrumbs::ALL.into_iter().find(|b| b.key() == value) {
                        settings.diff.breadcrumbs = place;
                    }
                }
                key if key.starts_with("diff_") => {
                    if let Some((_, field)) = settings.diff.fields().into_iter().find(|(k, _)| *k == key) {
                        *field = flag;
                    }
                }
                "project_view" => settings.project_view = value.to_owned(),
                "settings_page" => settings.settings_page = value.to_owned(),
                "project_sort" => {
                    settings.project.sort = match value {
                        "type" => ProjectSort::Type,
                        "modified" => ProjectSort::Modified,
                        _ => ProjectSort::Name,
                    }
                }
                key if key.starts_with("project_") => {
                    if let Some((_, field)) = settings.project.fields().into_iter().find(|(k, _)| *k == key) {
                        *field = flag;
                    }
                }
                "commit_group_by_directory" => settings.commit_group_by_directory = flag,
                "commit_group_by_module" => settings.commit_group_by_module = flag,
                "commit_group_by_root" => settings.commit_group_by_repository = flag,
                "commit_show_ignored" => settings.commit_show_ignored = flag,
                "breakpoints_group_by_file" => settings.breakpoints_group_by_file = flag,
                "update_clean" => settings.update_shelve = value == "shelve",
                "sync_branches" => settings.sync_branches = flag,
                "update_dialog" => settings.update_dialog = flag,
                "use_language_servers" => settings.use_language_servers = flag,
                "compile_on_save" => settings.compile_on_save = flag,
                "run_device" => settings.run_device = value.to_owned(),
                "run_devices" => settings.run_devices = value.split('\t').filter(|v| !v.is_empty()).map(str::to_owned).collect(),
                "disabled_intentions" => settings.disabled_intentions = value.split('\t').filter(|v| !v.is_empty()).map(str::to_owned).collect(),
                key if key.starts_with("variant_") => {
                    settings.build_variants.insert(key["variant_".len()..].to_owned(), value.to_owned());
                }
                key if key.starts_with("gradle_dist_") => {
                    if !value.is_empty() {
                        settings.gradle_distribution.insert(key["gradle_dist_".len()..].to_owned(), value.to_owned());
                    }
                }
                "gradle_user_home" => settings.gradle_user_home = value.to_owned(),
                "gradle_offline" => settings.gradle_offline = flag,
                key if key.starts_with("gradle_jdk_") => {
                    if !value.is_empty() {
                        settings.gradle_jdk.insert(key["gradle_jdk_".len()..].to_owned(), value.to_owned());
                    }
                }
                key if key.starts_with("run_anything_") => {
                    settings.run_anything_history.insert(key["run_anything_".len()..].to_owned(), value.split('\t').map(str::to_owned).collect());
                }
                key if key.starts_with("lsp_") => {
                    if !value.is_empty() {
                        settings.language_servers.insert(key["lsp_".len()..].to_owned(), value.to_owned());
                    }
                }
                "git_executable" => settings.git_executable = value.to_owned(),
                "use_credential_helper" => settings.use_credential_helper = flag,
                "fetch_interval_minutes" => {
                    if let Ok(n) = value.parse() {
                        settings.fetch_interval_minutes = n;
                    }
                }
                "commit_subject_limit" => {
                    if let Ok(n) = value.parse() {
                        settings.commit_subject_limit = n;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn serialize(&self) -> String {
        let mut log = self.log.clone();
        let log_lines: String = log.fields().into_iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let mut text = format!(
            "theme={}\nstaging_area={}\nupdate_method={}\nauto_update_on_push_rejected={}\nwarn_crlf={}\ncommit_subject_limit={}\n\
             warn_detached_head={}\nprotected_branches={}\nsign_off={}\nrun_hooks={}\ncleanup_message={}\nfetch_interval_minutes={}\ngit_executable={}\nuse_credential_helper={}\n",
            if self.theme_follows_system { "system" } else if self.dark { "dark" } else { "light" },
            self.staging_area,
            match self.update_method {
                UpdateMethod::Merge => "merge",
                UpdateMethod::Rebase => "rebase",
            },
            self.auto_update_on_push_rejected,
            self.warn_crlf,
            self.commit_subject_limit,
            self.warn_detached_head,
            self.protected_branches,
            self.sign_off,
            self.run_hooks,
            self.cleanup_message,
            self.fetch_interval_minutes,
            self.git_executable,
            self.use_credential_helper,
        );
        text.push_str(&log_lines);
        let mut diff = self.diff.clone();
        for (k, v) in diff.fields() {
            text.push_str(&format!("{k}={v}\n"));
        }
        text.push_str(&format!("diff_context_lines={}\n", self.diff.context_lines));
        text.push_str(&format!("diff_tab_limit={}\n", self.diff.tab_limit));
        text.push_str(&format!("diff_tooltip_delay_ms={}\n", self.diff.tooltip_delay_ms));
        text.push_str(&format!("diff_sticky_lines_limit={}\n", self.diff.sticky_lines_limit));
        text.push_str(&format!("diff_sticky_lines_off={}\n", self.diff.sticky_lines_off.join(",")));
        text.push_str(&self.code_style.lines());
        text.push_str(&format!("diff_highlighting_level={}\n", self.diff.highlighting.key()));
        text.push_str(&format!("diff_breadcrumbs={}\n", self.diff.breadcrumbs.key()));
        text.push_str(&format!("diff_unindent_on_backspace={}\n", self.diff.unindent_on_backspace.key()));
        text.push_str(&format!("diff_reformat_on_paste={}\n", self.diff.reformat_on_paste.key()));
        let [a, d, h] = self.log.columns;
        text.push_str(&format!("log_columns={a},{d},{h}\n"));
        let mut project = self.project.clone();
        for (k, v) in project.fields() {
            text.push_str(&format!("{k}={v}\n"));
        }
        text.push_str(&format!(
            "project_sort={}\n",
            match self.project.sort {
                ProjectSort::Name => "name",
                ProjectSort::Type => "type",
                ProjectSort::Modified => "modified",
            }
        ));
        text.push_str(&format!(
            "commit_group_by_directory={}\ncommit_show_ignored={}\nbreakpoints_group_by_file={}\nupdate_clean={}\nsync_branches={}\nupdate_dialog={}\n",
            self.commit_group_by_directory,
            self.commit_show_ignored,
            self.breakpoints_group_by_file,
            if self.update_shelve { "shelve" } else { "stash" },
            self.sync_branches,
            self.update_dialog
        ));
        text.push_str(&format!("use_language_servers={}\nlarge_file_mb={}\nconsole_buffer_kb={}\n", self.use_language_servers, self.large_file_mb, self.console_buffer_kb));
        text.push_str(&format!("compile_on_save={}\nrun_device={}\n", self.compile_on_save, self.run_device));
        if !self.disabled_intentions.is_empty() {
            text.push_str(&format!("disabled_intentions={}\n", self.disabled_intentions.join("\t")));
        }
        if !self.project_view.is_empty() {
            text.push_str(&format!("project_view={}\n", self.project_view));
        }
        if !self.settings_page.is_empty() {
            text.push_str(&format!("settings_page={}\n", self.settings_page));
        }
        if !self.run_devices.is_empty() {
            text.push_str(&format!("run_devices={}\n", self.run_devices.join("\t")));
        }
        for (module, variant) in &self.build_variants {
            text.push_str(&format!("variant_{module}={variant}\n"));
        }
        for (build, jdk) in &self.gradle_jdk {
            text.push_str(&format!("gradle_jdk_{build}={jdk}\n"));
        }
        for (build, home) in &self.gradle_distribution {
            text.push_str(&format!("gradle_dist_{build}={home}\n"));
        }
        text.push_str(&format!("gradle_user_home={}\ngradle_offline={}\n", self.gradle_user_home, self.gradle_offline));
        text.push_str(&format!(
            "non_modal_commit={}\ncherry_pick_suffix={}\ncommit_push_dialog={}\ncommit_push_dialog_protected_only={}\neditor_font_size={}\n",
            self.non_modal_commit,
            self.cherry_pick_suffix,
            self.commit_push_dialog,
            self.commit_push_dialog_protected_only,
            self.editor_font_size()
        ));
        if let Some(tenths) = self.editor_font_reset_tenths {
            text.push_str(&format!("editor_font_size_to_reset={}\n", tenths as f32 / 10.));
        }
        let [l, r, b] = self.tool_window_sizes;
        text.push_str(&format!(
            "theme_dark={}\ncompact_mode={}\nreopen_projects={}\nconfirm_exit={}\nsync_on_activation={}\nsync_in_background={}\ntool_windows={}\ntool_window_sizes={l},{r},{b}\ncommit_group_by_module={}\ncommit_group_by_root={}\n",
            self.dark, self.compact, self.reopen_projects, self.confirm_exit, self.sync_on_activation, self.sync_in_background, self.tool_windows, self.commit_group_by_module, self.commit_group_by_repository
        ));
        let add_new_files = match self.add_new_files {
            AddNewFiles::Ask => "ask",
            AddNewFiles::Add => "add",
            AddNewFiles::Never => "never",
        };
        text.push_str(&format!("add_new_files={add_new_files}\n"));
        for (lang, command) in &self.language_servers {
            text.push_str(&format!("lsp_{lang}={command}\n"));
        }
        for (project, commands) in &self.run_anything_history {
            text.push_str(&format!("run_anything_{project}={}\n", commands.join("\t")));
        }
        text
    }

    pub fn load() -> Self {
        config_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    fn save(&self) {
        let Some(path) = config_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, self.serialize());
    }

    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Changes settings, saves them, and re-renders every window.
    /// Hands the Git settings to the command runner.
    pub fn apply_git(&self) {
        crate::git::set_executable(&self.git_executable);
        crate::git::set_use_credential_helper(self.use_credential_helper);
        crate::index::lsp::configure(self.use_language_servers, self.language_servers.clone());
        crate::ui::diff_panes::set_font_size(self.editor_font_size());
        crate::infra::gradle::set_options(crate::infra::gradle::GradleOptions {
            jdk: self.gradle_jdk.clone(),
            distribution: self.gradle_distribution.clone(),
            user_home: self.gradle_user_home.clone(),
            offline: self.gradle_offline,
        });
    }

    pub fn update(cx: &mut App, f: impl FnOnce(&mut Self)) {
        let mut settings = cx.global::<Self>().clone();
        f(&mut settings);
        settings.save();
        settings.apply_git();
        crate::ui::common::set_compact(settings.compact);
        crate::domain::completion::set_match_case(settings.diff.match_case());
        cx.set_global(settings);
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let settings = Settings { dark: false, staging_area: true, update_method: UpdateMethod::Rebase, ..Default::default() };
        assert_eq!(Settings::parse(&settings.serialize()), settings);
        let mut diff = Settings::default();
        diff.diff.show_whitespaces = true;
        diff.diff.context_lines = 8;
        diff.diff.highlighting = HighlightingLevel::None;
        diff.diff.breadcrumbs = Breadcrumbs::Top;
        diff.project.single_click = true;
        diff.project.sort = ProjectSort::Modified;
        diff.project_view = "Project".into();
        diff.settings_page = "EditorTabs".into();
        assert_eq!(Settings::parse(&diff.serialize()), diff);
        let custom = Settings {
            protected_branches: "release/*, main".into(),
            sign_off: true,
            run_hooks: false,
            non_modal_commit: false,
            large_file_mb: 0,
            console_buffer_kb: 4096,
            cherry_pick_suffix: false,
            commit_push_dialog_protected_only: true,
            editor_font_tenths: 140,
            editor_font_reset_tenths: Some(125),
            gradle_distribution: [("/p".to_owned(), "/opt/gradle".to_owned())].into(),
            gradle_user_home: "/data/gradle".into(),
            gradle_offline: true,
            disabled_intentions: vec!["Kotlin/Convert to block body".into(), "Java/Add braces to statement".into()],
            ..Default::default()
        };
        assert_eq!(Settings::parse(&custom.serialize()), custom);
        assert!(!custom.intention_on(false, "Add braces to 'if' statement") && custom.intention_on(true, "Add braces to 'if' statement"));
    }

    #[test]
    fn protected_branch_patterns() {
        let settings = Settings { protected_branches: "main, release/*".into(), ..Default::default() };
        assert!(settings.is_protected("main"));
        assert!(settings.is_protected("release/1.2"));
        assert!(!settings.is_protected("feature/x"));
    }
}
