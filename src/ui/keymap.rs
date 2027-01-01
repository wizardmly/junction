//! Settings › Keymap's model: the actions the page lists and their
//! shortcuts in the active keymap. The keymaps are IntelliJ's (see
//! `domain::keymap`): the bundled ones for this OS, the default chosen as
//! Android Studio chooses it, and the user's copies, saved in
//! `keymaps.conf`. Switching keymaps rebinds every listed action.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{App, DummyKeyboardMapper, Global, KeyBinding, KeyBindingContextPredicate, Keystroke, Unbind};

use crate::domain::keymap::{self as km, BundledKeymaps, KeymapSettings, Os};

/// An action the Keymap page lists.
#[derive(Clone, Copy)]
pub struct Entry {
    /// Its folder in the tree, `/`-separated (`Main Menu/Navigate`).
    pub group: &'static str,
    pub name: &'static str,
    /// The registered action name (`namespace::Action`).
    pub action: &'static str,
    /// IntelliJ's action id, whose shortcuts the keymaps give; empty for an
    /// action IntelliJ's keymaps don't know (it keeps its built-in keys).
    pub ij: &'static str,
}

const fn entry(group: &'static str, name: &'static str, action: &'static str, ij: &'static str) -> Entry {
    Entry { group, name, action, ij }
}

impl Entry {
    /// The key the user's keymaps save its shortcuts under.
    pub fn key(&self) -> &'static str {
        if self.ij.is_empty() { self.action } else { self.ij }
    }

    /// Labels that differ between the Keymap tree and Find Action.
    pub fn search_name(&self) -> &'static str {
        match self.key() {
            "GotoClass" => "Go to Class…",
            "GotoFile" => "Go to File…",
            "GotoSymbol" => "Go to Symbol…",
            "GotoLine" => "Go to Line:Column…",
            "GotoImplementation" => "Go to Implementation(s)",
            "GotoTypeDeclaration" => "Go to Type Declaration",
            "GotoTest" => "Go to Test",
            "GotoRelated" => "Related Symbol…",
            "GotoSuperMethod" => "Go to Super Method",
            "SelectIn" => "Select in Project View",
            "ShowErrorDescription" => "Show Error Description",
            "Synchronize" => "Refresh",
            "LocalHistory.ShowHistory" => "Local History: Show History",
            _ => self.name,
        }
    }
}

/// The tree's top-level folders, as Android Studio's Keymap page lists them.
pub const ROOTS: &[&str] = &[
    "Editor Actions",
    "Main Menu",
    "Tool Windows",
    "External Tools",
    "External Build Systems",
    "Version Control Systems",
    "Debugger Actions",
    "Running Devices",
    "Logcat",
    "Android Design Tools",
    "Macros",
    "Intentions",
    "Quick Lists",
    "Plugins",
    "Other",
];

const E: &str = "Editor Actions";
const FILE: &str = "Main Menu/File";
const EDIT: &str = "Main Menu/Edit";
const FIND: &str = "Main Menu/Edit/Find";
const VIEW: &str = "Main Menu/View";
const NAV: &str = "Main Menu/Navigate";
const BOOKMARKS: &str = "Main Menu/Navigate/Bookmarks";
const CODE: &str = "Main Menu/Code";
const FOLDING: &str = "Main Menu/Code/Folding";
const REFACTOR: &str = "Main Menu/Refactor";
const BUILD: &str = "Main Menu/Build";
const RUN: &str = "Main Menu/Run";
const DEBUG: &str = "Main Menu/Run/Debugging Actions";
pub(crate) const GIT: &str = "Main Menu/Git";
const HISTORY: &str = "Main Menu/Git/Local History";
const WINDOW: &str = "Main Menu/Window";
const TABS: &str = "Main Menu/Window/Editor Tabs";
const HELP: &str = "Main Menu/Help";
const TW: &str = "Tool Windows";
const VCS: &str = "Version Control Systems";
const COMMIT: &str = "Version Control Systems/Commit";
const LOG: &str = "Version Control Systems/Log";

pub const ENTRIES: &[Entry] = &[
    entry(E, "Delete Line", "file_editor::DeleteLine", "EditorDeleteLine"),
    entry(E, "Duplicate Line or Selection", "editing::DuplicateLine", "EditorDuplicate"),
    entry(E, "Join Lines", "editing::JoinLines", "EditorJoinLines"),
    entry(E, "Split Line", "editing::SplitLine", "EditorSplitLine"),
    entry(E, "Start New Line", "editing::StartNewLine", "EditorStartNewLine"),
    entry(E, "Start New Line Before Current", "editing::StartNewLineBefore", "EditorStartNewLineBefore"),
    entry(E, "Toggle Case", "editing::ToggleCase", "EditorToggleCase"),
    entry(E, "Column Selection Mode", "editing::ToggleColumnMode", "EditorToggleColumnMode"),
    entry(E, "Fill Paragraph", "editing::FillParagraph", "FillParagraph"),
    entry(E, "Sort Lines", "editing::SortLines", "EditorSortLines"),
    entry(E, "Reverse Lines", "editing::ReverseLines", "EditorReverseLines"),
    entry(E, "Transpose", "editing::Transpose", "EditorTranspose"),
    entry(E, "Extend Selection", "editing::ExtendSelection", "EditorSelectWord"),
    entry(E, "Shrink Selection", "editing::ShrinkSelection", "EditorUnSelectWord"),
    entry(E, "Add Selection for Next Occurrence", "editing::SelectNextOccurrence", "SelectNextOccurrence"),
    entry(E, "Unselect Occurrence", "editing::UnselectOccurrence", "UnselectPreviousOccurrence"),
    entry(E, "Select All Occurrences", "editing::SelectAllOccurrences", "SelectAllOccurrences"),
    entry(E, "Complete Current Statement", "editing::CompleteStatement", "EditorCompleteStatement"),
    entry(E, "Show Context Actions", "context_actions::ShowContextActions", "ShowIntentionActions"),
    entry(E, "Left", "input::MoveLeft", "EditorLeft"),
    entry(E, "Right", "input::MoveRight", "EditorRight"),
    entry(E, "Up", "input::MoveUp", "EditorUp"),
    entry(E, "Down", "input::MoveDown", "EditorDown"),
    entry(E, "Move Caret to Line Start", "input::MoveHome", "EditorLineStart"),
    entry(E, "Move Caret to Line End", "input::MoveEnd", "EditorLineEnd"),
    entry(E, "Move Caret to Text Start", "input::MoveToStart", "EditorTextStart"),
    entry(E, "Move Caret to Text End", "input::MoveToEnd", "EditorTextEnd"),
    entry(E, "Move Caret to Previous Word", "input::MoveToPreviousWord", "EditorPreviousWord"),
    entry(E, "Move Caret to Next Word", "input::MoveToNextWord", "EditorNextWord"),
    entry(E, "Page Up", "input::MovePageUp", "EditorPageUp"),
    entry(E, "Page Down", "input::MovePageDown", "EditorPageDown"),
    entry(E, "Page Up with Selection", "input::SelectPageUp", "EditorPageUpWithSelection"),
    entry(E, "Page Down with Selection", "input::SelectPageDown", "EditorPageDownWithSelection"),
    entry(E, "Left with Selection", "input::SelectLeft", "EditorLeftWithSelection"),
    entry(E, "Right with Selection", "input::SelectRight", "EditorRightWithSelection"),
    entry(E, "Up with Selection", "input::SelectUp", "EditorUpWithSelection"),
    entry(E, "Down with Selection", "input::SelectDown", "EditorDownWithSelection"),
    entry(E, "Move Caret to Line Start with Selection", "input::SelectToStartOfLine", "EditorLineStartWithSelection"),
    entry(E, "Move Caret to Line End with Selection", "input::SelectToEndOfLine", "EditorLineEndWithSelection"),
    entry(E, "Move Caret to Text Start with Selection", "input::SelectToStart", "EditorTextStartWithSelection"),
    entry(E, "Move Caret to Text End with Selection", "input::SelectToEnd", "EditorTextEndWithSelection"),
    entry(E, "Move Caret to Previous Word with Selection", "input::SelectToPreviousWordStart", "EditorPreviousWordWithSelection"),
    entry(E, "Move Caret to Next Word with Selection", "input::SelectToNextWordEnd", "EditorNextWordWithSelection"),
    entry(E, "Clone Caret Above", "input::AddCursorAbove", ""),
    entry(E, "Clone Caret Below", "input::AddCursorBelow", ""),
    entry(E, "Add Carets to Ends of Selected Lines", "editing::AddCaretPerSelectedLine", "EditorAddCaretPerSelectedLine"),
    entry(E, "Backspace", "input::Backspace", "EditorBackSpace"),
    entry(E, "Delete to Word Start", "input::DeleteToPreviousWordStart", "EditorDeleteToWordStart"),
    entry(E, "Delete to Word End", "input::DeleteToNextWordEnd", "EditorDeleteToWordEnd"),
    entry(E, "Delete to Line Start", "input::DeleteToBeginningOfLine", "EditorDeleteToLineStart"),
    entry(E, "Delete to Line End", "input::DeleteToEndOfLine", "EditorDeleteToLineEnd"),
    entry(E, "Cut up to Line End", "editing::CutLineEnd", "EditorCutLineEnd"),
    entry(E, "Unindent Line or Selection", "input::OutdentInline", "EditorUnindentSelection"),
    entry(FILE, "Save All", "file_editor::SaveFile", "SaveAll"),
    entry(FILE, "Reload All from Disk", "workspace::Refresh", "Synchronize"),
    entry(FILE, "Settings…", "workspace::OpenSettings", "ShowSettings"),
    entry(FILE, "Project Structure…", "workspace::ProjectStructure", "ShowProjectStructureSettings"),
    entry(FILE, "Sync Project with Gradle Files", "workspace::SyncProjectWithGradleFiles", ""),
    entry(EDIT, "Undo", "input::Undo", "$Undo"),
    entry(EDIT, "Redo", "input::Redo", "$Redo"),
    entry(EDIT, "Cut", "input::Cut", "$Cut"),
    entry(EDIT, "Copy", "input::Copy", "$Copy"),
    entry(EDIT, "Paste", "input::Paste", "$Paste"),
    entry(EDIT, "Paste as Plain Text", "editing::PastePlain", "EditorPasteSimple"),
    entry(EDIT, "Copy Reference", "editing::CopyReference", "CopyReference"),
    entry(EDIT, "Paste from History…", "editing::PasteFromHistory", "PasteMultiple"),
    entry(E, "Toggle Insert/Overwrite", "editing::ToggleInsertState", "EditorToggleInsertState"),
    entry(E, "Cyclic Expand Word", "editing::CyclicExpandWord", "HippieCompletion"),
    entry(E, "Cyclic Expand Word (Backward)", "editing::CyclicExpandWordBackward", "HippieBackwardCompletion"),
    entry(EDIT, "Delete", "input::Delete", ""),
    entry(EDIT, "Select All", "input::SelectAll", "$SelectAll"),
    entry(EDIT, "Copy Absolute Path", "file_editor::CopyAbsolutePath", "CopyPaths"),
    entry(FIND, "Find…", "file_editor::OpenFind", "Find"),
    entry(FIND, "Replace…", "file_editor::OpenReplace", "Replace"),
    entry(FIND, "Find Next / Move to Next Occurrence", "file_editor::FindNext", "FindNext"),
    entry(FIND, "Find Previous / Move to Previous Occurrence", "file_editor::FindPrevious", "FindPrevious"),
    entry(FIND, "Next Occurrence of the Word at Caret", "editing::FindWordAtCaret", "FindWordAtCaret"),
    entry(FIND, "Previous Occurrence of the Word at Caret", "editing::FindPrevWordAtCaret", "FindPrevWordAtCaret"),
    entry(FIND, "Find in Files…", "workspace::FindInPath", "FindInPath"),
    entry(FIND, "Replace in Files…", "workspace::ReplaceInPath", "ReplaceInPath"),
    entry(FIND, "Find Usages", "file_editor::FindUsages", "FindUsages"),
    entry(FIND, "Show Usages", "file_editor::ShowUsages", "ShowUsages"),
    entry(FIND, "Find Usages in File", "file_editor::FindUsagesInFile", "FindUsagesInFile"),
    entry(FIND, "Highlight Usages in File", "file_editor::HighlightUsagesInFile", "HighlightUsagesInFile"),
    entry(FIND, "Next Occurrence", "workspace::NextOccurrence", "NextOccurence"),
    entry(FIND, "Previous Occurrence", "workspace::PreviousOccurrence", "PreviousOccurence"),
    entry(VIEW, "Quick Documentation", "file_editor::QuickDocumentation", "QuickJavaDoc"),
    entry(VIEW, "Quick Definition", "file_editor::QuickDefinition", "QuickImplementations"),
    entry(VIEW, "Parameter Info", "file_editor::ParameterInfo", "ParameterInfo"),
    entry(VIEW, "Context Info", "file_editor::ContextInfo", "EditorContextInfo"),
    entry(VIEW, "Type Info", "file_editor::ExpressionTypeInfo", "ExpressionTypeInfo"),
    entry(VIEW, "Error Description", "file_editor::ShowErrorDescription", "ShowErrorDescription"),
    entry(VIEW, "Recent Files", "workspace::RecentFiles", "RecentFiles"),
    entry(VIEW, "Recent Locations", "workspace::RecentLocations", "RecentLocations"),
    entry(VIEW, "Recent Changes", "workspace::RecentChanges", "RecentChanges"),
    entry(NAV, "Back", "workspace::NavigateBack", "Back"),
    entry(NAV, "Forward", "workspace::NavigateForward", "Forward"),
    entry(NAV, "Last Edit Location", "workspace::LastEditLocation", "JumpToLastChange"),
    entry(NAV, "Next Edit Location", "workspace::NextEditLocation", "JumpToNextChange"),
    entry(NAV, "Search Everywhere", "workspace::SearchEverywhere", ""),
    entry(NAV, "Run Anything", "workspace::RunAnything", ""),
    entry(NAV, "Class…", "workspace::GotoClass", "GotoClass"),
    entry(NAV, "File…", "workspace::GotoFile", "GotoFile"),
    entry(NAV, "Symbol…", "workspace::GotoSymbol", "GotoSymbol"),
    entry(NAV, "Line/Column…", "workspace::GotoLine", "GotoLine"),
    entry(NAV, "Declaration or Usages", "file_editor::GotoDeclaration", "GotoDeclaration"),
    entry(NAV, "Implementation(s)", "file_editor::GotoImplementation", "GotoImplementation"),
    entry(NAV, "Type Declaration", "file_editor::GotoTypeDeclaration", "GotoTypeDeclaration"),
    entry(NAV, "Super Method", "file_editor::GotoSuperMethod", "GotoSuperMethod"),
    entry(NAV, "Test", "file_editor::GotoTest", "GotoTest"),
    entry(NAV, "Related Symbol…", "file_editor::GotoRelated", "GotoRelated"),
    entry(NAV, "File Structure", "workspace::FileStructure", "FileStructurePopup"),
    entry(NAV, "Type Hierarchy", "file_editor::TypeHierarchy", "TypeHierarchy"),
    entry(NAV, "Method Hierarchy", "file_editor::MethodHierarchy", "MethodHierarchy"),
    entry(NAV, "Call Hierarchy", "file_editor::CallHierarchy", "CallHierarchy"),
    entry(NAV, "Next Highlighted Error", "file_editor::GotoNextError", "GotoNextError"),
    entry(NAV, "Previous Highlighted Error", "file_editor::GotoPreviousError", "GotoPreviousError"),
    entry(NAV, "Next Method", "file_editor::MethodDown", "MethodDown"),
    entry(NAV, "Previous Method", "file_editor::MethodUp", "MethodUp"),
    entry(NAV, "Move Caret to Matching Brace", "file_editor::MatchBrace", "EditorMatchBrace"),
    entry(NAV, "Custom Folding…", "file_editor::GotoCustomRegion", "GotoCustomRegion"),
    entry(E, "Move Caret to Code Block Start", "file_editor::CodeBlockStart", "EditorCodeBlockStart"),
    entry(E, "Move Caret to Code Block End", "file_editor::CodeBlockEnd", "EditorCodeBlockEnd"),
    entry(E, "Move Caret to Code Block Start with Selection", "file_editor::CodeBlockStartWithSelection", "EditorCodeBlockStartWithSelection"),
    entry(E, "Move Caret to Code Block End with Selection", "file_editor::CodeBlockEndWithSelection", "EditorCodeBlockEndWithSelection"),
    entry(E, "Scroll Up", "file_editor::ScrollUp", "EditorScrollUp"),
    entry(E, "Scroll Down", "file_editor::ScrollDown", "EditorScrollDown"),
    entry(E, "Scroll to Center", "file_editor::ScrollToCenter", "EditorScrollToCenter"),
    entry(E, "Increase Font Size in All Editors", "editing::IncreaseFontSizeGlobal", "EditorIncreaseFontSizeGlobal"),
    entry(E, "Decrease Font Size in All Editors", "editing::DecreaseFontSizeGlobal", "EditorDecreaseFontSizeGlobal"),
    entry(E, "Reset Font Size in All Editors", "editing::ResetFontSizeGlobal", "EditorResetFontSizeGlobal"),
    entry(E, "Move Caret to Page Top", "file_editor::PageTop", "EditorMoveToPageTop"),
    entry(E, "Move Caret to Page Bottom", "file_editor::PageBottom", "EditorMoveToPageBottom"),
    entry(E, "Move Caret to Page Top with Selection", "file_editor::PageTopWithSelection", "EditorMoveToPageTopWithSelection"),
    entry(E, "Move Caret to Page Bottom with Selection", "file_editor::PageBottomWithSelection", "EditorMoveToPageBottomWithSelection"),
    entry(NAV, "Select In…", "workspace::SelectInProject", "SelectIn"),
    entry(BOOKMARKS, "Toggle Bookmark", "file_editor::ToggleBookmark", "ToggleBookmark"),
    entry(BOOKMARKS, "Toggle Bookmark with Mnemonic", "file_editor::ToggleBookmarkWithMnemonic", "ToggleBookmarkWithMnemonic"),
    entry(BOOKMARKS, "Show All Bookmarks", "workspace::ShowBookmarks", "ShowBookmarks"),
    entry(BOOKMARKS, "Go to Bookmark 0", "workspace::GoToBookmark0", "GotoBookmark0"),
    entry(BOOKMARKS, "Go to Bookmark 1", "workspace::GoToBookmark1", "GotoBookmark1"),
    entry(BOOKMARKS, "Go to Bookmark 2", "workspace::GoToBookmark2", "GotoBookmark2"),
    entry(BOOKMARKS, "Go to Bookmark 3", "workspace::GoToBookmark3", "GotoBookmark3"),
    entry(BOOKMARKS, "Go to Bookmark 4", "workspace::GoToBookmark4", "GotoBookmark4"),
    entry(BOOKMARKS, "Go to Bookmark 5", "workspace::GoToBookmark5", "GotoBookmark5"),
    entry(BOOKMARKS, "Go to Bookmark 6", "workspace::GoToBookmark6", "GotoBookmark6"),
    entry(BOOKMARKS, "Go to Bookmark 7", "workspace::GoToBookmark7", "GotoBookmark7"),
    entry(BOOKMARKS, "Go to Bookmark 8", "workspace::GoToBookmark8", "GotoBookmark8"),
    entry(BOOKMARKS, "Go to Bookmark 9", "workspace::GoToBookmark9", "GotoBookmark9"),
    entry(CODE, "Basic Code Completion", "file_editor::TriggerCompletion", "CodeCompletion"),
    entry(CODE, "Generate…", "file_editor::Generate", "Generate"),
    entry(CODE, "Override Methods…", "overrides::OverrideMethods", "OverrideMethods"),
    entry(CODE, "Implement Methods…", "overrides::ImplementMethods", "ImplementMethods"),
    entry(CODE, "Surround With…", "file_editor::SurroundWith", "SurroundWith"),
    entry(CODE, "Surround with Live Template…", "file_editor::SurroundWithLiveTemplate", "SurroundWithLiveTemplate"),
    entry(CODE, "Unwrap/Remove…", "editing::UnwrapRemove", "Unwrap"),
    entry(CODE, "Comment with Line Comment", "editing::CommentLine", "CommentByLineComment"),
    entry(CODE, "Comment with Block Comment", "editing::CommentBlock", "CommentByBlockComment"),
    entry(CODE, "Reformat Code", "file_editor::ReformatCode", "ReformatCode"),
    entry(CODE, "Reformat File…", "file_editor::ReformatFile", "ShowReformatFileDialog"),
    entry(CODE, "Optimize Imports", "file_editor::OptimizeImports", "OptimizeImports"),
    entry(CODE, "Move Statement Up", "editing::MoveStatementUp", "MoveStatementUp"),
    entry(CODE, "Move Statement Down", "editing::MoveStatementDown", "MoveStatementDown"),
    entry(CODE, "Move Element Left", "editing::MoveElementLeft", "MoveElementLeft"),
    entry(CODE, "Move Element Right", "editing::MoveElementRight", "MoveElementRight"),
    entry(CODE, "Move Line Up", "editing::MoveLineUp", "MoveLineUp"),
    entry(CODE, "Move Line Down", "editing::MoveLineDown", "MoveLineDown"),
    entry(FOLDING, "Expand", "editing::ExpandRegion", "ExpandRegion"),
    entry(FOLDING, "Collapse", "editing::CollapseRegion", "CollapseRegion"),
    entry(FOLDING, "Expand All", "editing::ExpandAllRegions", "ExpandAllRegions"),
    entry(FOLDING, "Collapse All", "editing::CollapseAllRegions", "CollapseAllRegions"),
    entry(FOLDING, "Expand Recursively", "editing::ExpandRegionRecursively", "ExpandRegionRecursively"),
    entry(FOLDING, "Collapse Recursively", "editing::CollapseRegionRecursively", "CollapseRegionRecursively"),
    entry(FOLDING, "Expand to Level 1", "editing::ExpandToLevel1", "ExpandToLevel1"),
    entry(FOLDING, "Expand to Level 2", "editing::ExpandToLevel2", "ExpandToLevel2"),
    entry(FOLDING, "Expand to Level 3", "editing::ExpandToLevel3", "ExpandToLevel3"),
    entry(FOLDING, "Expand to Level 4", "editing::ExpandToLevel4", "ExpandToLevel4"),
    entry(FOLDING, "Expand to Level 5", "editing::ExpandToLevel5", "ExpandToLevel5"),
    entry(FOLDING, "Expand All to Level 1", "editing::ExpandAllToLevel1", "ExpandAllToLevel1"),
    entry(FOLDING, "Expand All to Level 2", "editing::ExpandAllToLevel2", "ExpandAllToLevel2"),
    entry(FOLDING, "Expand All to Level 3", "editing::ExpandAllToLevel3", "ExpandAllToLevel3"),
    entry(FOLDING, "Expand All to Level 4", "editing::ExpandAllToLevel4", "ExpandAllToLevel4"),
    entry(FOLDING, "Expand All to Level 5", "editing::ExpandAllToLevel5", "ExpandAllToLevel5"),
    entry(REFACTOR, "Refactor This…", "file_editor::RefactorThis", "Refactorings.QuickListPopupAction"),
    entry(REFACTOR, "Rename…", "file_editor::RenameElement", "RenameElement"),
    entry(REFACTOR, "Move…", "file_editor::MoveElement", "Move"),
    entry(REFACTOR, "Copy…", "file_editor::CopyElement", "CopyElement"),
    entry(REFACTOR, "Change Signature…", "file_editor::ChangeSignature", "ChangeSignature"),
    entry(REFACTOR, "Safe Delete…", "editing::SafeDelete", "SafeDelete"),
    entry(REFACTOR, "Inline…", "editing::Inline", "Inline"),
    entry(REFACTOR, "Extract Method…", "file_editor::ExtractMethod", "ExtractMethod"),
    entry(REFACTOR, "Introduce Variable…", "file_editor::IntroduceVariable", "IntroduceVariable"),
    entry(REFACTOR, "Introduce Constant…", "file_editor::IntroduceConstant", "IntroduceConstant"),
    entry(REFACTOR, "Introduce Field…", "file_editor::IntroduceField", "IntroduceField"),
    entry(REFACTOR, "Introduce Parameter…", "file_editor::IntroduceParameter", "IntroduceParameter"),
    entry(BUILD, "Make Project", "workspace::MakeProject", "CompileDirty"),
    entry(BUILD, "Download Sources", "workspace::DownloadAllSources", ""),
    entry(RUN, "Run 'app'", "workspace::RunApp", "Run"),
    entry(RUN, "Debug 'app'", "workspace::DebugApp", "Debug"),
    entry(RUN, "Run with Coverage", "workspace::RunWithCoverage", ""),
    entry(RUN, "Run Test at Caret", "test_marks::RunTestAtCaret", "RunClass"),
    entry(RUN, "Debug Test at Caret", "breakpoints::DebugTestAtCaret", "DebugClass"),
    entry(RUN, "Attach Debugger to Android Process", "workspace::AttachDebugger", ""),
    entry(RUN, "Stop", "workspace::StopApp", "Stop"),
    entry(RUN, "Apply Changes and Restart Activity", "workspace::ApplyChanges", ""),
    entry(RUN, "Apply Code Changes", "workspace::ApplyCodeChanges", ""),
    entry(RUN, "Reload Changed Classes", "workspace::ReloadChangedClasses", ""),
    entry(RUN, "Edit Configurations…", "workspace::EditConfigurations", "editRunConfigurations"),
    entry(RUN, "View Breakpoints…", "workspace::ViewBreakpoints", "ViewBreakpoints"),
    entry(RUN, "Toggle Line Breakpoint", "breakpoints::ToggleLineBreakpoint", "ToggleLineBreakpoint"),
    entry(DEBUG, "Resume Program", "workspace::DebugResume", "Resume"),
    entry(DEBUG, "Step Over", "workspace::DebugStepOver", "StepOver"),
    entry(DEBUG, "Step Out", "workspace::DebugStepOut", "StepOut"),
    entry(DEBUG, "Run to Cursor", "breakpoints::RunToCursor", "RunToCursor"),
    entry(DEBUG, "Evaluate Expression…", "breakpoints::EvaluateExpression", "EvaluateExpression"),
    entry(GIT, "Commit…", "workspace::CommitChanges", "CheckinProject"),
    entry(GIT, "Push…", "workspace::PushChanges", "Vcs.Push"),
    entry(GIT, "Update Project…", "workspace::UpdateProject", "Vcs.UpdateProject"),
    entry(GIT, "Branches…", "workspace::ShowBranches", "Git.Branches"),
    entry(GIT, "VCS Operations Popup…", "workspace::VcsOperations", "Vcs.QuickListPopupAction"),
    entry(GIT, "Stash Changes…", "workspace::StashChanges", "Git.Stash"),
    entry(GIT, "Rollback Lines", "file_editor::RollbackLines", "Vcs.RollbackChangedLines"),
    entry(GIT, "Next Change", "file_editor::NextChange", "VcsShowNextChangeMarker"),
    entry(GIT, "Previous Change", "file_editor::PreviousChange", "VcsShowPrevChangeMarker"),
    entry(HISTORY, "Show History", "workspace::ShowLocalHistory", "LocalHistory.ShowHistory"),
    entry(HISTORY, "Show Project History", "workspace::ShowProjectHistory", ""),
    entry(WINDOW, "Hide All Tool Windows", "workspace::HideAllToolWindows", "HideAllWindows"),
    entry(WINDOW, "Hide Active Tool Window", "workspace::HideActiveToolWindow", "HideActiveWindow"),
    entry(TABS, "Close Tab", "workspace::CloseTab", "CloseContent"),
    entry(TABS, "Select Next Tab", "workspace::NextTab", "NextTab"),
    entry(TABS, "Select Previous Tab", "workspace::PreviousTab", "PreviousTab"),
    entry(TABS, "Open in New Window", "workspace::OpenTabInNewWindow", "EditSourceInNewWindow"),
    entry(HELP, "Find Action…", "workspace::FindAction", "GotoAction"),
    entry(TW, "Project", "workspace::ToggleProjectWindow", "ActivateProjectToolWindow"),
    entry(TW, "Commit", "workspace::ToggleCommitWindow", "ActivateCommitToolWindow"),
    entry(TW, "Git", "workspace::ToggleGitWindow", "ActivateVersionControlToolWindow"),
    entry(TW, "Find", "workspace::ToggleFindWindow", "ActivateFindToolWindow"),
    entry(TW, "Run", "workspace::ToggleRunWindow", "ActivateRunToolWindow"),
    entry(TW, "Debug", "workspace::ToggleDebugWindow", "ActivateDebugToolWindow"),
    entry(TW, "Build", "workspace::ToggleBuildWindow", "ActivateBuildToolWindow"),
    entry(TW, "Build Variants", "workspace::ToggleBuildVariantsWindow", "ActivateBuildVariantsToolWindow"),
    entry(TW, "Logcat", "workspace::ToggleLogcatWindow", ""),
    entry(TW, "Problems", "workspace::ToggleProblemsWindow", "ActivateProblemsViewToolWindow"),
    entry(TW, "TODO", "workspace::ToggleTodoWindow", "ActivateTODOToolWindow"),
    entry(TW, "Structure", "workspace::ToggleStructureWindow", "ActivateStructureToolWindow"),
    entry(TW, "Bookmarks", "workspace::ToggleBookmarksWindow", "ActivateBookmarksToolWindow"),
    entry(TW, "Terminal", "workspace::ToggleTerminalWindow", "ActivateTerminalToolWindow"),
    entry(TW, "Device Manager", "workspace::ToggleDeviceManagerWindow", ""),
    entry(TW, "Running Devices", "workspace::ToggleRunningDevicesWindow", ""),
    entry(TW, "Device Explorer", "workspace::ToggleDeviceExplorerWindow", ""),
    entry(TW, "Layout Inspector", "workspace::ToggleLayoutInspectorWindow", ""),
    entry(TW, "Profiler", "workspace::ToggleProfilerWindow", ""),
    entry(TW, "App Inspection", "workspace::ToggleAppInspectionWindow", ""),
    entry(VCS, "Show Diff", "commit_view::ShowDiff", "Diff.ShowDiff"),
    entry(LOG, "Go to Hash / Branch / Tag…", "git_log::GoToHash", "Vcs.Log.GoToRef"),
    entry(LOG, "Copy Revision Number", "git_log::CopyRevision", ""),
    entry(LOG, "Go to Parent Commit", "git_log::GoToParent", "Vcs.Log.GoToParent"),
    entry(LOG, "Go to Child Commit", "git_log::GoToChild", "Vcs.Log.GoToChild"),
    entry(COMMIT, "Commit Message History", "commit_view::ShowMessageHistory", "Vcs.ShowMessageHistory"),
    entry(COMMIT, "Commit", "commit_view::CommitChanges", ""),
    entry(COMMIT, "Commit and Push…", "commit_view::CommitAndPush", ""),
    entry(COMMIT, "Rollback…", "commit_view::RollbackFiles", "ChangesView.Revert"),
    entry(COMMIT, "Add to VCS", "commit_view::AddToVcs", "ChangesView.AddUnversioned"),
    entry(COMMIT, "Delete Files", "commit_view::DeleteFiles", "$Delete"),
    entry(COMMIT, "Jump to Source", "commit_view::EditSource", "EditSource"),
    entry(COMMIT, "Move to Another Changelist…", "commit_view::MoveToChangelist", "ChangesView.Move"),
    entry(COMMIT, "Shelve Silently", "commit_view::ShelveSilently", "ChangesView.ShelveSilently"),
    entry(COMMIT, "Unshelve Silently", "shelf_view::UnshelveSilently", "ChangesView.UnshelveSilently"),
];

// IntelliJ exposes one Diff.ShowDiff action. Junction has separate listeners
// for the Commit tree, the Changes tool window and Log, each with its own
// binding context.
fn binding_entries() -> impl Iterator<Item = Entry> {
    ENTRIES.iter().copied().flat_map(|entry| {
        let show_diff = entry.ij == "Diff.ShowDiff";
        let others = ["git_log::ShowDiff", "changes_view::ShowDiff"].into_iter().filter(move |_| show_diff);
        std::iter::once(entry).chain(others.map(move |action| Entry { action, ..entry }))
    })
}

pub fn os() -> Os {
    if cfg!(target_os = "macos") {
        Os::MacOs
    } else if cfg!(target_os = "windows") {
        Os::Windows
    } else {
        Os::Linux
    }
}

/// The keymaps and what is bound now.
pub struct Keymap {
    bundled: BundledKeymaps,
    /// The keys each action was bound to in the code (an action IntelliJ's
    /// keymaps don't know keeps them).
    code: HashMap<&'static str, Vec<String>>,
    /// The contexts each action was bound in.
    contexts: HashMap<&'static str, Vec<Option<Rc<KeyBindingContextPredicate>>>>,
    /// The keys bound now.
    current: HashMap<&'static str, Vec<String>>,
    /// The Linux aliases bound now for Shift + symbol keys
    /// (`km::shifted_symbol_alias`).
    aliases: HashMap<&'static str, Vec<String>>,
    settings: KeymapSettings,
    default_keymap: &'static str,
}

impl Global for Keymap {}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::settings::config_dir()?.join("keymaps.conf"))
}

/// The old one-keymap file (`action=keys|keys`, changes over the defaults).
fn legacy_path() -> Option<std::path::PathBuf> {
    Some(crate::settings::config_dir()?.join("keymap.conf"))
}

fn parse_legacy(text: &str) -> BTreeMap<String, Vec<String>> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.split('|').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()))
        .collect()
}

/// A shortcut as GPUI writes it back (`Keystroke::unparse`), so the same
/// keys compare equal however they were written.
pub fn normalize(keys: &str) -> String {
    keys.split_whitespace().map(|s| Keystroke::parse(s).map(|k| k.unparse()).unwrap_or_else(|_| s.to_owned())).collect::<Vec<_>>().join(" ")
}

fn desktop() -> km::Desktop {
    km::desktop_from(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

impl Keymap {
    /// The active keymap's name (a bundled id or a user keymap).
    pub fn active(&self) -> &str {
        if self.settings.active.is_empty() { self.default_keymap } else { &self.settings.active }
    }

    pub fn settings(&self) -> &KeymapSettings {
        &self.settings
    }

    pub fn default_keymap(&self) -> &'static str {
        self.default_keymap
    }

    pub fn bundled(&self) -> &BundledKeymaps {
        &self.bundled
    }

    /// The entry's shortcuts in `keymap` under `settings`.
    pub fn resolve(&self, settings: &KeymapSettings, keymap: &str, entry: &Entry) -> Vec<String> {
        let keys = match settings.user_override(keymap, entry.key()) {
            Some(keys) => keys,
            // Keep the original settings key, including existing unbindings
            // and abbreviations from before plugin shortcuts were loaded.
            None if entry.action == "workspace::SyncProjectWithGradleFiles" => self.bundled.gradle_sync_shortcuts(settings.root(keymap)),
            // Vcs.Log.GoToRef declares use-shortcut-of="Find".
            None if entry.ij == "Vcs.Log.GoToRef" => settings.user_override(keymap, "Find").unwrap_or_else(|| self.bundled.shortcuts(settings.root(keymap), "Find")),
            None if entry.ij.is_empty() => return self.code.get(entry.action).cloned().unwrap_or_default(),
            None => self.bundled.shortcuts(settings.root(keymap), entry.ij),
        };
        let mut keys: Vec<String> = keys.iter().map(|k| normalize(k)).collect();
        keys.dedup();
        keys
    }

    /// The entry's shortcuts in `keymap`'s parent (what Reset goes back to).
    pub fn inherited(&self, settings: &KeymapSettings, keymap: &str, entry: &Entry) -> Vec<String> {
        match settings.user(keymap) {
            Some(user) => self.resolve(settings, &user.parent.clone(), entry),
            None => self.resolve(settings, keymap, entry),
        }
    }

    /// The keymaps to list: this OS's bundled ones and the user's, in
    /// IntelliJ's order.
    pub fn names(&self, settings: &KeymapSettings) -> Vec<String> {
        let mut names: Vec<(String, Option<String>)> =
            km::BUNDLED.iter().filter(|b| km::is_shown(b.id, os())).map(|b| (b.id.to_owned(), None)).collect();
        names.extend(settings.user.iter().map(|k| (k.name.clone(), Some(k.parent.clone()))));
        km::ordered(&names, self.default_keymap, |n| self.display_name(n))
    }

    /// A keymap's name as the list shows it.
    pub fn display_name(&self, name: &str) -> String {
        if self.bundled.contains(name) { km::presentable_name(name, os()) } else { name.to_owned() }
    }
}

/// Widgets whose own bindings reuse the editor's actions; the keymap
/// leaves them alone.
const WIDGET_CONTEXTS: [&str; 2] = ["DatePicker", "TimeField"];

/// Records the built-in keys, loads the keymaps and binds the active one;
/// after every module has bound its keys.
pub fn init(cx: &mut App) {
    let mut code = HashMap::new();
    let mut contexts: HashMap<&'static str, Vec<Option<Rc<KeyBindingContextPredicate>>>> = HashMap::new();
    {
        let bindings = cx.key_bindings();
        let bindings = bindings.borrow();
        for entry in binding_entries() {
            let Ok(action) = cx.build_action(entry.action, None) else { continue };
            let mut keys: Vec<String> = Vec::new();
            for binding in bindings.bindings_for_action(&*action) {
                // The date and time fields reuse input::Delete for their own
                // Backspace; those keys are theirs, not the editor's Delete.
                if binding.predicate().is_some_and(|p| WIDGET_CONTEXTS.iter().any(|c| p.to_string().contains(c))) {
                    continue;
                }
                let k = binding.keystrokes().iter().map(|k| k.inner().unparse()).collect::<Vec<_>>().join(" ");
                if !keys.contains(&k) {
                    keys.push(k);
                }
                let predicate = binding.predicate();
                let list = contexts.entry(entry.action).or_default();
                if !list.iter().any(|p| p.as_ref().map(|p| p.to_string()) == predicate.as_ref().map(|p| p.to_string())) {
                    list.push(predicate);
                }
            }
            code.insert(entry.action, keys);
        }
    }
    let default_keymap = km::default_keymap(os(), desktop());
    let mut settings = path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| KeymapSettings::parse(&t)).unwrap_or_default();
    // Changes saved by the one-keymap page: a copy of the default keymap.
    if !path().is_some_and(|p| p.exists()) {
        let legacy = legacy_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse_legacy(&t)).unwrap_or_default();
        if !legacy.is_empty() {
            let name = settings.copy_name(&km::presentable_name(default_keymap, os()));
            settings.duplicate(default_keymap, name.clone());
            let user = settings.user_mut(&name).expect("just added");
            for (action, keys) in legacy {
                if let Some(entry) = ENTRIES.iter().find(|e| e.action == action) {
                    user.overrides.insert(entry.key().to_owned(), keys);
                }
            }
            settings.active = name;
        }
    }
    let current = code.clone();
    cx.set_global(Keymap { bundled: BundledKeymaps::load(), code, contexts, current, aliases: HashMap::new(), settings: KeymapSettings::default(), default_keymap });
    // Menus and tooltips show an action's first shortcut, as IntelliJ's do.
    cx.set_global(gpui_kit::component::kbd::ShortcutOrder(Rc::new(|name, cx| cx.try_global::<Keymap>()?.current.get(name).cloned())));
    apply(settings, false, cx);
}

/// Makes `settings` the keymaps: rebinds every listed action to the active
/// keymap's shortcuts and saves.
pub fn apply(settings: KeymapSettings, save: bool, cx: &mut App) {
    if !cx.has_global::<Keymap>() {
        return;
    }
    let mut bindings = Vec::new();
    let mut changed: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut aliased: Vec<(&'static str, Vec<String>)> = Vec::new();
    // After the others: an old key unbound below (`ctrl-_`, bound in the
    // code too) would otherwise cancel its alias.
    let mut alias_bindings = Vec::new();
    {
        let keymap = cx.global::<Keymap>();
        let active = if settings.active.is_empty() { keymap.default_keymap.to_owned() } else { settings.active.clone() };
        for entry in binding_entries() {
            let Ok(built) = cx.build_action(entry.action, None) else { continue };
            let new = keymap.resolve(&settings, &active, &entry);
            let old = keymap.current.get(entry.action).cloned().unwrap_or_default();
            let contexts = keymap.contexts.get(entry.action).cloned().unwrap_or_else(|| vec![None]);
            if km::SHIFTED_SYMBOL_ALIASES {
                let want: Vec<String> = new.iter().filter_map(|k| km::shifted_symbol_alias(k)).collect();
                let have = keymap.aliases.get(entry.action).cloned().unwrap_or_default();
                if want != have {
                    for context in &contexts {
                        for keys in have.iter().filter(|k| !want.contains(k)) {
                            if let Ok(b) = KeyBinding::load(keys, Box::new(Unbind(entry.action.into())), context.clone(), false, None, &DummyKeyboardMapper) {
                                alias_bindings.push(b);
                            }
                        }
                        for keys in want.iter().filter(|k| !have.contains(k)) {
                            if let Ok(b) = KeyBinding::load(keys, built.boxed_clone(), context.clone(), false, None, &DummyKeyboardMapper) {
                                alias_bindings.push(b);
                            }
                        }
                    }
                    aliased.push((entry.action, want));
                }
            }
            if new == old {
                continue;
            }
            for context in &contexts {
                for keys in old.iter().filter(|k| !new.contains(k)) {
                    if let Ok(b) = KeyBinding::load(keys, Box::new(Unbind(entry.action.into())), context.clone(), false, None, &DummyKeyboardMapper) {
                        bindings.push(b);
                    }
                }
                for keys in &new {
                    if let Ok(b) = KeyBinding::load(keys, built.boxed_clone(), context.clone(), false, None, &DummyKeyboardMapper) {
                        bindings.push(b);
                    }
                }
            }
            changed.push((entry.action, new));
        }
    }
    bindings.extend(alias_bindings);
    cx.bind_keys(bindings);
    let keymap = cx.global_mut::<Keymap>();
    for (action, keys) in changed {
        keymap.current.insert(action, keys);
    }
    for (action, keys) in aliased {
        keymap.aliases.insert(action, keys);
    }
    keymap.settings = settings;
    if save {
        if let Some(path) = path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, keymap.settings.serialize());
        }
    }
}

/// The action's first shortcut in the active keymap, as menus and hints
/// show it; `None` for an action the Keymap page doesn't list,
/// `Some(None)` for one without a shortcut.
pub fn first_shortcut(action: &str, cx: &App) -> Option<Option<String>> {
    let keymap = cx.try_global::<Keymap>()?;
    Some(keymap.current.get(action)?.first().map(|k| display(k)))
}

/// Omit the suffix for unassigned actions, including explicit unbindings.
pub fn tooltip(title: &str, action: &str, cx: &App) -> String {
    match first_shortcut(action, cx).flatten() {
        Some(keys) => format!("{title} ({keys})"),
        None => title.to_owned(),
    }
}

/// Resolve an exact abbreviation to the same names as Find Action's
/// shortcut labels. Only actions available in the current context run.
pub(super) fn names_for_abbreviation(settings: &km::KeymapSettings, query: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    for action in settings.abbreviated_actions(query) {
        for entry in ENTRIES.iter().filter(|entry| entry.key() == action) {
            names.insert(entry.search_name().to_owned());
        }
    }
    names
}

/// Find Action's shortcuts by the names it lists ("Go to Class…" for
/// Navigate › Class…): the active keymap's first one, empty for none.
pub fn labels_by_name(cx: &App) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(keymap) = cx.try_global::<Keymap>() else { return out };
    for entry in ENTRIES {
        let label = keymap.current.get(entry.action).and_then(|k| k.first()).map(|k| display(k)).unwrap_or_default();
        if entry.search_name() != entry.name {
            out.insert(entry.search_name().to_owned(), label.clone());
        }
        out.entry(entry.name.to_owned()).or_insert(label);
    }
    out
}

/// `ctrl-shift-k` as IntelliJ writes it: Ctrl+Shift+K (⇧⌘K on macOS);
/// a two-stroke shortcut joins its parts with ", ".
pub fn display(keys: &str) -> String {
    keys.split_whitespace()
        .map(|stroke| {
            let Ok(k) = Keystroke::parse(stroke) else { return stroke.to_owned() };
            let key = match k.key.as_str() {
                "left" => "Left".to_owned(),
                "right" => "Right".to_owned(),
                "up" => "Up".to_owned(),
                "down" => "Down".to_owned(),
                "escape" => "Escape".to_owned(),
                "enter" => "Enter".to_owned(),
                "space" => "Space".to_owned(),
                "backspace" => "Backspace".to_owned(),
                "delete" => "Delete".to_owned(),
                "tab" => "Tab".to_owned(),
                "pageup" => "Page Up".to_owned(),
                "pagedown" => "Page Down".to_owned(),
                "home" => "Home".to_owned(),
                "end" => "End".to_owned(),
                "insert" => "Insert".to_owned(),
                "shift" => "Shift".to_owned(),
                "control" => "Ctrl".to_owned(),
                // The numpad keys GPUI names on Linux, as IntelliJ shows them.
                "multiply" => "NumPad *".to_owned(),
                "add" => "NumPad +".to_owned(),
                "subtract" => "NumPad -".to_owned(),
                "divide" => "NumPad /".to_owned(),
                "decimal" => "NumPad .".to_owned(),
                key => key.to_uppercase(),
            };
            let m = k.modifiers;
            if cfg!(target_os = "macos") {
                let mut text = String::new();
                for (on, sign) in [(m.control, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.platform, "⌘")] {
                    if on {
                        text.push_str(sign);
                    }
                }
                text + &key
            } else {
                let mut parts: Vec<&str> = Vec::new();
                for (on, name) in [(m.control, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.platform, "Meta")] {
                    if on {
                        parts.push(name);
                    }
                }
                parts.push(&key);
                parts.join("+")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_old_file_and_displays() {
        let parsed = super::parse_legacy("workspace::CommitChanges=ctrl-alt-k|ctrl-k\nworkspace::PushChanges=\n");
        assert_eq!(parsed["workspace::CommitChanges"], vec!["ctrl-alt-k", "ctrl-k"]);
        assert!(parsed["workspace::PushChanges"].is_empty());
        if !cfg!(target_os = "macos") {
            assert_eq!(super::display("ctrl-shift-k"), "Ctrl+Shift+K");
            assert_eq!(super::display("shift shift"), "Shift, Shift");
            assert_eq!(super::display("control control"), "Ctrl, Ctrl");
            assert_eq!(super::display("alt-f1"), "Alt+F1");
        }
        assert_eq!(super::normalize("shift-ctrl-n"), "ctrl-shift-n");
    }

    #[test]
    fn abbreviation_resolves_navigation_and_regular_names() {
        let mut settings = super::km::KeymapSettings::default();
        settings.add_abbreviation("GotoClass", "jump");
        settings.add_abbreviation("ReformatCode", "jump");
        let names = super::names_for_abbreviation(&settings, "jump");
        assert!(names.contains("Go to Class…"));
        assert!(names.contains("Reformat Code"));
        assert!(!names.contains("Go to File…"));
    }

    #[test]
    fn tool_window_and_plugin_bindings_survive_switch_reset_and_restart() {
        use super::*;
        let k = Keymap {
            bundled: BundledKeymaps::load(),
            code: HashMap::from([("workspace::ApplyChanges", vec!["ctrl-f10".into()])]),
            contexts: HashMap::new(),
            current: HashMap::new(),
            aliases: HashMap::new(),
            settings: KeymapSettings::default(),
            default_keymap: km::DEFAULT,
        };
        let action = |id: &str| binding_entries().find(|e| e.action == id).unwrap();
        let sync = action("workspace::SyncProjectWithGradleFiles");
        let logcat = action("workspace::ToggleLogcatWindow");
        let devices = action("workspace::ToggleDeviceManagerWindow");
        let apply = action("workspace::ApplyChanges");
        let goto = action("git_log::GoToHash");
        let mut settings = KeymapSettings::default();
        settings.duplicate(km::DEFAULT, "custom".to_owned());
        let changes = &mut settings.user_mut("custom").unwrap().overrides;
        changes.insert("workspace::SyncProjectWithGradleFiles".into(), vec!["ctrl-7".into()]);
        changes.insert("workspace::ToggleLogcatWindow".into(), vec!["alt-8".into()]);
        changes.insert("workspace::ApplyChanges".into(), vec![]);
        changes.insert("Diff.ShowDiff".into(), vec!["alt-d".into()]);
        changes.insert("Find".into(), vec!["ctrl-g".into()]);
        settings.duplicate("custom", "child".to_owned());
        let mut settings = KeymapSettings::parse(&settings.serialize());
        assert!(k.resolve(&settings, km::DEFAULT, &logcat).is_empty());
        assert!(k.resolve(&settings, "custom", &devices).is_empty());
        assert_eq!(k.resolve(&settings, "child", &logcat), ["alt-8"]);
        assert_eq!(k.resolve(&settings, "child", &sync), ["ctrl-7"]);
        assert_eq!(k.inherited(&settings, "custom", &sync), ["ctrl-shift-o"]);
        assert!(k.resolve(&settings, km::MAC_OS, &sync).is_empty());
        assert!(k.resolve(&settings, "child", &apply).is_empty());
        assert_eq!(k.inherited(&settings, "custom", &apply), ["ctrl-f10"]);
        for id in ["git_log::ShowDiff", "commit_view::ShowDiff", "changes_view::ShowDiff"] {
            assert_eq!(k.resolve(&settings, "child", &action(id)), ["alt-d"]);
            assert_eq!(k.resolve(&settings, km::DEFAULT, &action(id)), ["ctrl-d"]);
        }
        assert_eq!(k.resolve(&settings, "child", &goto), ["ctrl-g"]);
        settings.user_mut("child").unwrap().overrides.insert(goto.key().into(), vec![]);
        assert!(k.resolve(&settings, "child", &goto).is_empty());
        assert_eq!(k.inherited(&settings, "child", &goto), ["ctrl-g"]);
    }

    #[test]
    fn every_entry_is_unique_and_in_a_known_folder() {
        let mut seen = std::collections::HashSet::new();
        for e in super::ENTRIES {
            assert!(seen.insert(e.action), "{} listed twice", e.action);
            let root = e.group.split('/').next().unwrap();
            assert!(super::ROOTS.contains(&root), "{} in unknown folder {}", e.name, e.group);
        }
    }
}
