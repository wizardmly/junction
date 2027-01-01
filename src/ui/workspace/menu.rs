//! The main menu (☰).

use super::*;

/// The new UI's main menu (☰), grouped as IntelliJ's menu bar: File, Edit,
/// View, Navigate, Code, Refactor, Build, Run, Tools, Git, Window, Help. Items backed by actions show their shortcut.
pub(super) fn main_menu(
    menu: gpui_kit::component::menu::PopupMenu,
    entity: Entity<Workspace>,
    focus: gpui_kit::FocusHandle,
    window: &mut Window,
    cx: &mut Context<gpui_kit::component::menu::PopupMenu>,
) -> gpui_kit::component::menu::PopupMenu {
    let on = |entity: &Entity<Workspace>, f: fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| {
        let entity = entity.clone();
        move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| entity.update(cx, |this, cx| f(this, window, cx))
    };
    let model_op = |entity: &Entity<Workspace>, f: fn(Entity<RepoModel>, &mut Window, &mut App)| {
        let entity = entity.clone();
        move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
            let model = entity.read(cx).model.clone();
            f(model, window, cx)
        }
    };
    let e = entity.clone();
    let f = focus.clone();
    let menu = menu.action_context(focus.clone()).submenu("File", window, cx, move |menu, window, cx| {
        let e2 = e.clone();
        menu.action_context(f.clone())
            .item(PopupMenuItem::new("New Project…").on_click(model_op(&e, crate::ui::new_project_dialog::open)))
            .item(PopupMenuItem::new("New Module…").on_click(on(&e, |this, window, cx| this.new_module(window, cx))))
            .item(PopupMenuItem::new("New Vector Asset…").on_click(on(&e, |this, window, cx| this.new_vector_asset("", window, cx))))
            .item(PopupMenuItem::new("Open…").on_click(on(&e, |this, window, cx| this.open_repository(window, cx))))
            .item(PopupMenuItem::new("Get from Version Control…").on_click(model_op(&e, clone_dialog::clone)))
            .item(PopupMenuItem::new("Create Git Repository…").on_click(model_op(&e, |model, _, cx| clone_dialog::init(model, cx))))
            .submenu("Recent Projects", window, cx, move |mut menu, _, cx| {
                let current = { let m = e2.read(cx).model.read(cx); m.project_root().map(std::path::Path::to_path_buf).or_else(|| m.repository().map(|r| r.root().to_path_buf())) };
                let recent = crate::settings::recent_projects();
                if recent.is_empty() {
                    return menu.item(PopupMenuItem::new("No recent projects").disabled(true));
                }
                for path in recent.into_iter().take(15) {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let entity = e2.clone();
                    let is_current = current.as_deref() == Some(path.as_path());
                    menu = menu.item(PopupMenuItem::new(name).checked(is_current).on_click(move |_, _, cx| {
                        let path = path.clone();
                        let model = entity.read(cx).model.clone();
                        model.update(cx, |m, cx| m.open(path, cx));
                    }));
                }
                menu
            })
            .menu("Close Project", Box::new(CloseProject))
            .separator()
            .menu("Sync Project with Gradle Files", Box::new(SyncProjectWithGradleFiles))
            .separator()
            .submenu("Local History", window, cx, |menu, _, _| {
                menu.menu("Show History", Box::new(ShowLocalHistory))
                    .menu("Show Project History", Box::new(ShowProjectHistory))
                    .menu("Recent Changes", Box::new(RecentChanges))
                    .separator()
                    .menu("Put Label…", Box::new(PutLocalHistoryLabel))
            })
            .separator()
            .menu("Settings…", Box::new(OpenSettings))
            .menu("Project Structure…", Box::new(ProjectStructure))
            .separator()
            .item(PopupMenuItem::new("Exit").on_click(|_, window, cx| crate::ui::dialogs::exit(window, cx)))
    });
    // IntelliJ's EditMenu: Undo / Redo, the clipboard, Find and Find
    // Usages, selection, then the editing commands, each run in the open
    // editor.
    let (e, f) = (entity.clone(), focus.clone());
    let menu = menu.submenu("Edit", window, cx, move |menu, window, cx| {
        use crate::ui::file_editor::{self as fe, editing};
        use gpui_kit::component::input;
        let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e, label.into(), name, action, cx);
        let (e2, f2, e3) = (e.clone(), f.clone(), e.clone());
        // Sort / Reverse Lines need at least two lines, as IntelliJ.
        let lines = e.read(cx).editor().is_some_and(|editor| editor.read(cx).can_permute_lines(cx));
        menu.action_context(f.clone())
            .item(code("Undo", "input::Undo", Box::new(input::Undo), cx))
            .item(code("Redo", "input::Redo", Box::new(input::Redo), cx))
            .separator()
            .item(code("Cut", "input::Cut", Box::new(input::Cut), cx))
            .item(code("Copy", "input::Copy", Box::new(input::Copy), cx))
            .item(code("Copy Path/Reference…", "file_editor::CopyPathReference", Box::new(fe::CopyPathReference), cx))
            .item(code("Paste", "input::Paste", Box::new(input::Paste), cx))
            .item(code("Paste as Plain Text", "editing::PastePlain", Box::new(editing::PastePlain), cx))
            .item(code("Paste from History…", "editing::PasteFromHistory", Box::new(editing::PasteFromHistory), cx))
            .item(code("Delete", "input::Delete", Box::new(input::Delete), cx))
            .separator()
            .submenu("Find", window, cx, move |menu, _, cx| {
                let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e2, label.into(), name, action, cx);
                menu.action_context(f2.clone())
                    .item(code("Find…", "file_editor::OpenFind", Box::new(fe::OpenFind), cx))
                    .item(code("Replace…", "file_editor::OpenReplace", Box::new(fe::OpenReplace), cx))
                    .item(code("Find Next Occurrence", "file_editor::FindNext", Box::new(fe::FindNext), cx))
                    .item(code("Find Previous Occurrence", "file_editor::FindPrevious", Box::new(fe::FindPrevious), cx))
                    .item(code("Select All Occurrences", "editing::SelectAllOccurrences", Box::new(editing::SelectAllOccurrences), cx))
                    .item(code("Add Selection for Next Occurrence", "editing::SelectNextOccurrence", Box::new(editing::SelectNextOccurrence), cx))
                    .item(code("Unselect Occurrence", "editing::UnselectOccurrence", Box::new(editing::UnselectOccurrence), cx))
                    .separator()
                    .menu("Find in Files…", Box::new(FindInPath))
                    .menu("Replace in Files…", Box::new(ReplaceInPath))
            })
            .submenu("Find Usages", window, cx, move |menu, _, cx| {
                let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e3, label.into(), name, action, cx);
                menu.item(code("Find Usages", "file_editor::FindUsages", Box::new(fe::FindUsages), cx))
                    .item(code("Show Usages", "file_editor::ShowUsages", Box::new(fe::ShowUsages), cx))
                    .item(code("Find Usages in File", "file_editor::FindUsagesInFile", Box::new(fe::FindUsagesInFile), cx))
                    .item(code("Highlight Usages in File", "file_editor::HighlightUsagesInFile", Box::new(fe::HighlightUsagesInFile), cx))
            })
            .separator()
            .item({
                let on = e.read(cx).editor().is_some_and(|editor| editor.read(cx).column_mode(cx));
                code("Column Selection Mode", "editing::ToggleColumnMode", Box::new(editing::ToggleColumnMode), cx).checked(on)
            })
            .item(code("Select All", "input::SelectAll", Box::new(input::SelectAll), cx))
            .item(code("Extend Selection", "editing::ExtendSelection", Box::new(editing::ExtendSelection), cx))
            .item(code("Shrink Selection", "editing::ShrinkSelection", Box::new(editing::ShrinkSelection), cx))
            .separator()
            .item(code("Toggle Case", "editing::ToggleCase", Box::new(editing::ToggleCase), cx))
            .item(code("Join Lines", "editing::JoinLines", Box::new(editing::JoinLines), cx))
            .item(code("Duplicate Line or Selection", "editing::DuplicateLine", Box::new(editing::DuplicateLine), cx))
            .item({
                // Only in plain text files, as IntelliJ.
                let plain = e.read(cx).editor().is_some_and(|editor| editor.read(cx).can_fill_paragraph());
                code("Fill Paragraph", "editing::FillParagraph", Box::new(editing::FillParagraph), cx).disabled(!plain)
            })
            .item(code("Sort Lines", "editing::SortLines", Box::new(editing::SortLines), cx).disabled(!lines))
            .item(code("Reverse Lines", "editing::ReverseLines", Box::new(editing::ReverseLines), cx).disabled(!lines))
            .item(code("Transpose", "editing::Transpose", Box::new(editing::Transpose), cx))
            .separator()
            .item(code("Unindent Line or Selection", "input::OutdentInline", Box::new(input::OutdentInline), cx))
    });
    let (e, f) = (entity.clone(), focus.clone());
    let menu = menu.submenu("View", window, cx, move |menu, window, cx| {
        let f2 = f.clone();
        let e2 = e.clone();
        let prs_title = e.read(cx).prs.read(cx).title();
        menu.action_context(f.clone())
            .submenu("Tool Windows", window, cx, move |menu, _, _| {
                let e3 = e2.clone();
                menu.action_context(f2.clone())
                    .menu("Project", Box::new(ToggleProjectWindow))
                    .menu("Commit", Box::new(ToggleCommitWindow))
                    .menu("Git", Box::new(ToggleGitWindow))
                    .menu("Find", Box::new(ToggleFindWindow))
                    .menu("Terminal", Box::new(ToggleTerminalWindow))
                    .menu("Device Manager", Box::new(ToggleDeviceManagerWindow))
                    .menu("Running Devices", Box::new(ToggleRunningDevicesWindow))
                    .menu("Device Explorer", Box::new(ToggleDeviceExplorerWindow))
                    .menu("Layout Inspector", Box::new(ToggleLayoutInspectorWindow))
                    .menu("Profiler", Box::new(ToggleProfilerWindow))
                    .menu("App Inspection", Box::new(ToggleAppInspectionWindow))
                    .menu("Build", Box::new(ToggleBuildWindow))
                    .menu("Run", Box::new(ToggleRunWindow))
                    .menu("Logcat", Box::new(ToggleLogcatWindow))
                    .menu("Problems", Box::new(ToggleProblemsWindow))
                    .menu("TODO", Box::new(ToggleTodoWindow))
                    .menu("Build Variants", Box::new(ToggleBuildVariantsWindow))
                    .item(PopupMenuItem::new(prs_title).on_click(move |_, window, cx| {
                        e3.update(cx, |this, cx| this.toggle_tool(ToolWindow::PullRequests, window, cx))
                    }))
            })
            .menu("Hide All Tool Windows", Box::new(HideAllToolWindows))
            .separator()
            .submenu("Appearance", window, cx, |menu, _, cx| {
                let settings = Settings::get(cx).clone();
                let theme = |label: &'static str, dark: bool, system: bool, checked: bool| {
                    PopupMenuItem::new(label).checked(checked).on_click(move |_, window, cx| {
                        Settings::update(cx, |s| {
                            s.theme_follows_system = system;
                            if !system {
                                s.dark = dark;
                            }
                        });
                        theme::refresh(cx);
                        window.refresh();
                    })
                };
                menu.label("Theme")
                    .item(theme("Dark", true, false, !settings.theme_follows_system && settings.dark))
                    .item(theme("Light", false, false, !settings.theme_follows_system && !settings.dark))
                    .item(theme("Sync with OS", settings.dark, true, settings.theme_follows_system))
                    .separator()
                    .item(PopupMenuItem::new("Compact Mode").checked(settings.compact).on_click(|_, window, cx| {
                        Settings::update(cx, |s| s.compact = !s.compact);
                        window.refresh();
                    }))
            })
            // IntelliJ's View menu: Recent Files, Recent Locations, Recent Changes.
            .separator()
            .menu("Recent Files", Box::new(RecentFiles))
            .menu("Recent Locations", Box::new(RecentLocations))
            .menu("Recent Changes", Box::new(RecentChanges))
    });
    let (e, f) = (entity.clone(), focus.clone());
    // IntelliJ's GoToMenu with LangActions' GoToCodeGroup: history, the
    // Go to popups, errors and edits, Select In, the editor's Go To
    // commands, then structure and hierarchies.
    let menu = menu.submenu("Navigate", window, cx, move |menu, window, cx| {
        let e2 = e.clone();
        let code = |label: SharedString, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e, label, name, action, cx);
        let super_text: SharedString = e
            .read(cx)
            .editor()
            .and_then(|editor| {
                let editor = editor.read(cx);
                let kotlin = editor.path().ends_with(".kt") || editor.path().ends_with(".kts");
                e.read(cx).code_index.read(cx).super_of(editor.path(), editor.caret_line(cx) as u32).map(|of| of.menu_text(kotlin))
            })
            .unwrap_or("Super Method")
            .into();
        menu.action_context(f.clone())
            .menu("Back", Box::new(NavigateBack))
            .menu("Forward", Box::new(NavigateForward))
            .separator()
            .item(crate::ui::file_menus::entry("Search Everywhere", "Double Shift").on_click(on(&e, |this, window, cx| this.open_search_everywhere(SeTab::All, window, cx))))
            .separator()
            .menu("Class…", Box::new(GotoClass))
            .menu("File…", Box::new(GotoFile))
            .menu("Symbol…", Box::new(GotoSymbol))
            .menu("Line/Column…", Box::new(GotoLine))
            .separator()
            .item(code("Next Highlighted Error".into(), "file_editor::GotoNextError", Box::new(crate::ui::file_editor::goto_error::GotoNextError), cx))
            .item(code("Previous Highlighted Error".into(), "file_editor::GotoPreviousError", Box::new(crate::ui::file_editor::goto_error::GotoPreviousError), cx))
            .menu("Last Edit Location", Box::new(LastEditLocation))
            .menu("Next Edit Location", Box::new(NextEditLocation))
            .separator()
            .submenu("Navigate in File", window, cx, move |menu, _, cx| {
                menu.item(editor_command(&e2, "Next Method".into(), "file_editor::MethodDown", Box::new(crate::ui::file_editor::method_nav::MethodDown), cx))
                    .item(editor_command(&e2, "Previous Method".into(), "file_editor::MethodUp", Box::new(crate::ui::file_editor::method_nav::MethodUp), cx))
                    .item(editor_command(&e2, "Move Caret to Matching Brace".into(), "file_editor::MatchBrace", Box::new(crate::ui::file_editor::brace_match::MatchBrace), cx))
                    .item(editor_command(&e2, "Custom Folding…".into(), "file_editor::GotoCustomRegion", Box::new(crate::ui::file_editor::custom_folding::GotoCustomRegion), cx))
            })
            .menu("Previous Occurrence", Box::new(PreviousOccurrence))
            .menu("Next Occurrence", Box::new(NextOccurrence))
            .separator()
            .menu("Select in Project View", Box::new(SelectInProject))
            .separator()
            .item(code("Declaration or Usages".into(), "file_editor::GotoDeclaration", Box::new(crate::ui::file_editor::GotoDeclaration), cx))
            .item(code("Implementation(s)".into(), "file_editor::GotoImplementation", Box::new(crate::ui::file_editor::GotoImplementation), cx))
            .item(code("Type Declaration".into(), "file_editor::GotoTypeDeclaration", Box::new(crate::ui::file_editor::GotoTypeDeclaration), cx))
            .item(code(super_text, "file_editor::GotoSuperMethod", Box::new(crate::ui::file_editor::GotoSuperMethod), cx))
            .item(code("Test".into(), "file_editor::GotoTest", Box::new(crate::ui::file_editor::GotoTest), cx))
            .item(code("Related Symbol…".into(), "file_editor::GotoRelated", Box::new(crate::ui::file_editor::GotoRelated), cx))
            .separator()
            .menu("File Structure", Box::new(FileStructure))
            .item(code("Type Hierarchy".into(), "file_editor::TypeHierarchy", Box::new(crate::ui::file_editor::TypeHierarchy), cx))
            .item(code("Method Hierarchy".into(), "file_editor::MethodHierarchy", Box::new(crate::ui::file_editor::MethodHierarchy), cx))
            .item(code("Call Hierarchy".into(), "file_editor::CallHierarchy", Box::new(crate::ui::file_editor::CallHierarchy), cx))
    });
    // IntelliJ's CodeMenu: generating, completion, surround, folding,
    // comments and formatting, then moving code; each run in the open
    // editor.
    let (e, f) = (entity.clone(), focus.clone());
    let menu = menu.submenu("Code", window, cx, move |menu, window, cx| {
        use crate::ui::file_editor::{self as fe, editing, overrides};
        let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e, label.into(), name, action, cx);
        let (e2, e3) = (e.clone(), e.clone());
        menu.action_context(f.clone())
            .item(code("Override Methods…", "overrides::OverrideMethods", Box::new(overrides::OverrideMethods), cx))
            .item(code("Implement Methods…", "overrides::ImplementMethods", Box::new(overrides::ImplementMethods), cx))
            .item(code("Generate…", "file_editor::Generate", Box::new(fe::Generate), cx))
            .separator()
            .submenu("Code Completion", window, cx, move |menu, _, cx| {
                menu.item(editor_command(&e2, "Basic".into(), "file_editor::TriggerCompletion", Box::new(fe::TriggerCompletion), cx))
            })
            .separator()
            .item(code("Surround With…", "file_editor::SurroundWith", Box::new(fe::SurroundWith), cx))
            .item(code("Unwrap/Remove…", "editing::UnwrapRemove", Box::new(editing::UnwrapRemove), cx))
            .separator()
            .submenu("Folding", window, cx, move |menu, window, cx| {
                let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e3, label.into(), name, action, cx);
                let (e4, e5) = (e3.clone(), e3.clone());
                menu.item(code("Expand", "editing::ExpandRegion", Box::new(editing::ExpandRegion), cx))
                    .item(code("Expand Recursively", "editing::ExpandRegionRecursively", Box::new(editing::ExpandRegionRecursively), cx))
                    .item(code("Expand All", "editing::ExpandAllRegions", Box::new(editing::ExpandAllRegions), cx))
                    .separator()
                    .item(code("Collapse", "editing::CollapseRegion", Box::new(editing::CollapseRegion), cx))
                    .item(code("Collapse Recursively", "editing::CollapseRegionRecursively", Box::new(editing::CollapseRegionRecursively), cx))
                    .item(code("Collapse All", "editing::CollapseAllRegions", Box::new(editing::CollapseAllRegions), cx))
                    .separator()
                    .submenu("Expand to Level", window, cx, move |menu, _, cx| {
                        let levels: [(&'static str, &'static str, Box<dyn gpui_kit::Action>); 5] = [
                            ("1", "editing::ExpandToLevel1", Box::new(editing::ExpandToLevel1)),
                            ("2", "editing::ExpandToLevel2", Box::new(editing::ExpandToLevel2)),
                            ("3", "editing::ExpandToLevel3", Box::new(editing::ExpandToLevel3)),
                            ("4", "editing::ExpandToLevel4", Box::new(editing::ExpandToLevel4)),
                            ("5", "editing::ExpandToLevel5", Box::new(editing::ExpandToLevel5)),
                        ];
                        levels.into_iter().fold(menu, |menu, (label, name, action)| menu.item(editor_command(&e4, label.into(), name, action, cx)))
                    })
                    .submenu("Expand All to Level", window, cx, move |menu, _, cx| {
                        let levels: [(&'static str, &'static str, Box<dyn gpui_kit::Action>); 5] = [
                            ("1", "editing::ExpandAllToLevel1", Box::new(editing::ExpandAllToLevel1)),
                            ("2", "editing::ExpandAllToLevel2", Box::new(editing::ExpandAllToLevel2)),
                            ("3", "editing::ExpandAllToLevel3", Box::new(editing::ExpandAllToLevel3)),
                            ("4", "editing::ExpandAllToLevel4", Box::new(editing::ExpandAllToLevel4)),
                            ("5", "editing::ExpandAllToLevel5", Box::new(editing::ExpandAllToLevel5)),
                        ];
                        levels.into_iter().fold(menu, |menu, (label, name, action)| menu.item(editor_command(&e5, label.into(), name, action, cx)))
                    })
            })
            .separator()
            .item(code("Comment with Line Comment", "editing::CommentLine", Box::new(editing::CommentLine), cx))
            .item(code("Comment with Block Comment", "editing::CommentBlock", Box::new(editing::CommentBlock), cx))
            .item(code("Reformat Code", "file_editor::ReformatCode", Box::new(fe::ReformatCode), cx))
            .item(code("Reformat File…", "file_editor::ReformatFile", Box::new(fe::ReformatFile), cx))
            .item(code("Optimize Imports", "file_editor::OptimizeImports", Box::new(fe::OptimizeImports), cx))
            .item(code("Rearrange Code", "file_editor::RearrangeCode", Box::new(fe::RearrangeCode), cx))
            .separator()
            .item(code("Move Statement Down", "editing::MoveStatementDown", Box::new(editing::MoveStatementDown), cx))
            .item(code("Move Statement Up", "editing::MoveStatementUp", Box::new(editing::MoveStatementUp), cx))
            .item(code("Move Element Left", "editing::MoveElementLeft", Box::new(editing::MoveElementLeft), cx))
            .item(code("Move Element Right", "editing::MoveElementRight", Box::new(editing::MoveElementRight), cx))
            .item(code("Move Line Down", "editing::MoveLineDown", Box::new(editing::MoveLineDown), cx))
            .item(code("Move Line Up", "editing::MoveLineUp", Box::new(editing::MoveLineUp), cx))
    });
    // IntelliJ's RefactoringMenu, with the refactorings Junction has.
    let (e, f) = (entity.clone(), focus.clone());
    let menu = menu.submenu("Refactor", window, cx, move |menu, window, cx| {
        use crate::ui::file_editor::{self as fe, editing};
        let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e, label.into(), name, action, cx);
        let e2 = e.clone();
        menu.action_context(f.clone())
            .item(code("Refactor This…", "file_editor::RefactorThis", Box::new(fe::RefactorThis), cx))
            .item(code("Rename…", "file_editor::RenameElement", Box::new(fe::RenameElement), cx))
            .item(code("Change Signature…", "file_editor::ChangeSignature", Box::new(fe::ChangeSignature), cx))
            .separator()
            .submenu("Extract/Introduce", window, cx, move |menu, _, cx| {
                let code = |label: &'static str, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App| editor_command(&e2, label.into(), name, action, cx);
                menu.item(code("Variable…", "file_editor::IntroduceVariable", Box::new(fe::IntroduceVariable), cx))
                    .item(code("Constant…", "file_editor::IntroduceConstant", Box::new(fe::IntroduceConstant), cx))
                    .item(code("Field…", "file_editor::IntroduceField", Box::new(fe::IntroduceField), cx))
                    .item(code("Parameter…", "file_editor::IntroduceParameter", Box::new(fe::IntroduceParameter), cx))
                    .separator()
                    .item(code("Method…", "file_editor::ExtractMethod", Box::new(fe::ExtractMethod), cx))
            })
            .item(code("Inline…", "editing::Inline", Box::new(editing::Inline), cx))
            .separator()
            .item(code("Move…", "file_editor::MoveElement", Box::new(fe::MoveElement), cx))
            .item(code("Copy…", "file_editor::CopyElement", Box::new(fe::CopyElement), cx))
            .item(code("Safe Delete…", "editing::SafeDelete", Box::new(editing::SafeDelete), cx))
            .separator()
            .menu("Remove Unused Resources…", Box::new(RemoveUnusedResources))
    });
    // Android Studio's Build and Run menus.
    let f = focus.clone();
    let menu = menu.submenu("Build", window, cx, move |menu, _, _| {
        menu.action_context(f.clone())
            .menu("Make Project", Box::new(MakeProject))
            .separator()
            .menu("Sync Project with Gradle Files", Box::new(SyncProjectWithGradleFiles))
            .menu("Download Sources", Box::new(DownloadAllSources))
            .menu("Select Build Variant…", Box::new(ToggleBuildVariantsWindow))
            .separator()
            .menu("Generate Signed Bundle / APK…", Box::new(GenerateSignedApk))
            .menu("Analyze APK…", Box::new(AnalyzeApk))
    });
    let (e, f) = (entity.clone(), focus.clone());
    let menu = menu.submenu("Run", window, cx, move |menu, window, cx| {
        let run = e.read(cx).run.clone();
        let name = run.read(cx).selected_name(cx).unwrap_or_else(|| "app".into());
        let can_stop = run.read(cx).can_stop_any(cx);
        let muted = crate::ui::debug_service::DebugService::global(cx).read(cx).is_muted();
        let debugging = crate::ui::debug_service::DebugService::global(cx).read(cx).is_active();
        menu.action_context(f.clone())
            .menu(format!("Run '{name}'"), Box::new(RunApp))
            .menu(format!("Run '{name}' with Coverage"), Box::new(RunWithCoverage))
            .menu("Attach Debugger to Android Process", Box::new(AttachDebugger))
            .menu_with_disabled("Stop", Box::new(StopApp), !can_stop)
            .menu("Apply Changes and Restart Activity", Box::new(ApplyChanges))
            .menu("Apply Code Changes", Box::new(ApplyCodeChanges))
            .menu("Edit Configurations…", Box::new(EditConfigurations))
            .separator()
            .submenu("Debugging Actions", window, cx, move |menu, _, _| menu.menu_with_disabled("Reload Changed Classes", Box::new(ReloadChangedClasses), !debugging))
            .menu("View Breakpoints…", Box::new(ViewBreakpoints))
            .menu_with_check("Mute Breakpoints", muted, Box::new(MuteBreakpoints))
    });
    let f = focus.clone();
    let menu = menu.submenu("Tools", window, cx, move |menu, _, _| {
        menu.action_context(f.clone()).menu("SDK Manager", Box::new(OpenSdkManager)).menu("Device Manager", Box::new(ToggleDeviceManagerWindow)).menu("Layout Inspector", Box::new(ToggleLayoutInspectorWindow)).menu("Profiler", Box::new(ToggleProfilerWindow)).menu("App Inspection", Box::new(ToggleAppInspectionWindow))
    });
    let (e, f) = (entity.clone(), focus.clone());
    // Without version control the menu only offers to set it up.
    let unversioned = entity.read(cx).model.read(cx).unversioned();
    let menu = menu.submenu(if unversioned { "VCS" } else { "Git" }, window, cx, move |menu, window, cx| {
        if unversioned {
            return menu.item(PopupMenuItem::new("Create Git Repository…").on_click(model_op(&e, |model, _, cx| clone_dialog::init(model, cx))));
        }
        let e2 = e.clone();
        let e3 = e.clone();
        let f2 = f.clone();
        menu.action_context(f.clone())
            .menu("Commit…", Box::new(CommitChanges))
            .menu("Push…", Box::new(PushChanges))
            .menu("Update Project…", Box::new(UpdateProject))
            .item(PopupMenuItem::new("Pull…").on_click(model_op(&e, remote_dialogs::pull)))
            .item(PopupMenuItem::new("Fetch").on_click(model_op(&e, |model, _, cx| {
                model.update(cx, |model, cx| model.fetch_all(cx))
            })))
            .separator()
            .item(PopupMenuItem::new("Merge…").on_click(model_op(&e, dialogs::merge)))
            .item(PopupMenuItem::new("Rebase…").on_click(model_op(&e, dialogs::rebase)))
            .menu("Branches…", Box::new(ShowBranches))
            .item(PopupMenuItem::new("New Branch…").on_click(model_op(&e, |model, window, cx| dialogs::new_branch(model, "HEAD".into(), window, cx))))
            .item(PopupMenuItem::new("New Tag…").on_click(model_op(&e, |model, window, cx| dialogs::new_tag(model, "HEAD".into(), window, cx))))
            .item(PopupMenuItem::new("Reset HEAD…").on_click(model_op(&e, |model, window, cx| dialogs::reset_to(model, "HEAD".into(), window, cx))))
            .separator()
            // IntelliJ's Git › Current File, for the file in the editor.
            .submenu("Current File", window, cx, move |menu, _, cx| {
                let no_file = e3.read(cx).editor().is_none();
                menu.item(PopupMenuItem::new("Annotate with Git Blame").disabled(no_file).on_click(on(&e3, |this, _, cx| {
                    if let Some(editor) = this.editor().cloned() {
                        editor.update(cx, |editor, cx| editor.show_annotations(cx));
                    }
                })))
                .item(PopupMenuItem::new("Show History").disabled(no_file).on_click(on(&e3, |this, _, cx| {
                    if let Some(path) = this.editor().map(|e| e.read(cx).path().to_owned()) {
                        this.show_history(path, cx);
                    }
                })))
                .item(PopupMenuItem::new("Show Diff").disabled(no_file).on_click(on(&e3, |this, _, cx| {
                    if let Some(path) = this.editor().map(|e| e.read(cx).path().to_owned()) {
                        this.open_diff(crate::ui::diff_view::DiffSource::WorkingTree { path, unversioned: false }, cx);
                    }
                })))
            })
            .separator()
            .menu("Stash Changes…", Box::new(StashChanges))
            .item(PopupMenuItem::new("Unstash Changes…").on_click(on(&e, |this, window, cx| {
                this.show_left_tab(LeftTab::Stash, window, cx);
            })))
            .separator()
            .item(PopupMenuItem::new("Create Patch…").on_click(on(&e, |this, window, cx| {
                let commit = this.commit.clone();
                commit.update(cx, |c, cx| c.create_patch(window, cx))
            })))
            .item(PopupMenuItem::new("Apply Patch…").on_click(model_op(&e, |model, window, cx| patch_dialogs::apply_patch(model, false, window, cx))))
            .item(PopupMenuItem::new("Apply Patch from Clipboard…").on_click(model_op(&e, |model, window, cx| patch_dialogs::apply_patch(model, true, window, cx))))
            .separator()
            .item(PopupMenuItem::new("Manage Remotes…").on_click(model_op(&e, remote_dialogs::manage_remotes)))
            .item(PopupMenuItem::new("New Worktree…").on_click(model_op(&e, crate::ui::worktree_view::new_worktree)))
            .item(PopupMenuItem::new("Update Submodules").disabled(e.read(cx).model.read(cx).submodule_paths().is_empty()).on_click(model_op(&e, |model, _, cx| {
                model.update(cx, |m, cx| {
                    m.run_operation("Update Submodules", |repo| {
                        crate::git::submodule::update(repo, &[])?;
                        Ok("Submodules updated".into())
                    }, cx)
                })
            })))
            .item(PopupMenuItem::new("Directory Mappings…").on_click(model_op(&e, crate::ui::mappings_dialog::directory_mappings)))
            .separator()
            // IntelliJ's Git › GitHub group.
            .submenu("GitHub / GitLab", window, cx, move |menu, _, cx| {
                let e3 = e2.clone();
                let (e4, e5, e6, e7) = (e2.clone(), e2.clone(), e2.clone(), e2.clone());
                let web = e2.read(cx).model.read(cx).web_repo().map(|w| w.base.clone());
                let has_file = e2.read(cx).editor().is_some();
                menu.item(PopupMenuItem::new("Share Project on GitHub…").on_click(model_op(&e2, crate::ui::github_dialogs::share_project)))
                    .item(PopupMenuItem::new("Create Pull Request…").on_click(move |_, window, cx| {
                        let prs = e4.read(cx).prs.clone();
                        prs.update(cx, |prs, cx| prs.create_pull_request(window, cx))
                    }))
                    .item(PopupMenuItem::new("View Pull Requests").on_click(move |_, window, cx| {
                        e5.update(cx, |this, cx| {
                            if !this.tools.is_open(ToolWindow::PullRequests) {
                                this.toggle_tool(ToolWindow::PullRequests, window, cx)
                            }
                        })
                    }))
                    .separator()
                    .item(PopupMenuItem::new("Open on GitHub / GitLab").disabled(web.is_none()).on_click(move |_, window, cx| {
                        // The file in the editor at its lines, else the repository's page.
                        match e6.read(cx).editor().cloned() {
                            Some(editor) => editor.update(cx, |editor, cx| editor.open_on_hosting(&crate::ui::file_editor::OpenOnHosting, window, cx)),
                            None => {
                                if let Some(web) = &web {
                                    cx.open_url(web)
                                }
                            }
                        }
                    }))
                    .item(PopupMenuItem::new("Create Gist…").disabled(!has_file).on_click(move |_, window, cx| {
                        if let Some(editor) = e7.read(cx).editor().cloned() {
                            editor.update(cx, |editor, cx| editor.create_gist(&crate::ui::file_editor::CreateGist, window, cx))
                        }
                    }))
                    .separator()
                    .item(PopupMenuItem::new("Manage Accounts…").on_click(move |_, window, cx| {
                        let prs = e3.read(cx).prs.clone();
                        crate::ui::accounts_dialog::accounts(
                            Some(Rc::new(move |cx: &mut App| prs.update(cx, |prs, cx| prs.refresh(cx)))),
                            window,
                            cx,
                        )
                    }))
            })
            .separator()
            .item(PopupMenuItem::new("VCS Operations…").action(Box::new(VcsOperations)))
            .action_context(f2)
    });
    let f = focus.clone();
    let menu = menu.submenu("Window", window, cx, move |menu, _, _| {
        menu.action_context(f.clone())
            .menu("Select Next Tab", Box::new(NextTab))
            .menu("Select Previous Tab", Box::new(PreviousTab))
            .menu("Close Tab", Box::new(CloseTab))
            .menu("Reopen Closed Tab", Box::new(ReopenClosedTab))
    });
    let f = focus.clone();
    menu.submenu("Help", window, cx, move |menu, _, _| {
        // IntelliJ's Help › Find Action….
        menu.action_context(f.clone())
            .menu("Find Action…", Box::new(FindAction))
            .separator()
            .item(PopupMenuItem::new("Keyboard Shortcuts").on_click(|_, window, cx| dialogs::keymap_reference(window, cx)))
            .item(PopupMenuItem::new(format!("About {APP_NAME}")).on_click(|_, window, cx| dialogs::about(window, cx)))
    })
}

/// Main menu commands Find Action lists besides the ones `action_entries`
/// already has, so that, as in IntelliJ, anything in the menu can be found
/// by name. Entries are skipped when an entry of the same name exists.
pub(super) fn find_action_entries(
    existing: &[crate::ui::search_everywhere::ActionEntry],
    entity: gpui_kit::WeakEntity<Workspace>,
    editor: Option<Entity<crate::ui::file_editor::FileEditor>>,
    unversioned: bool,
    cx: &App,
) -> Vec<crate::ui::search_everywhere::ActionEntry> {
    type Run = Rc<dyn Fn(&mut Window, &mut App)>;
    // Dispatches from the workspace, whose handlers serve the menu too.
    let dispatch = |action: Box<dyn gpui_kit::Action>| -> Run {
        let entity = entity.clone();
        Rc::new(move |window, cx| {
            if let Some(focus) = entity.upgrade().map(|w| w.read(cx).focus.clone()) {
                if !focus.contains_focused(window, cx) {
                    window.focus(&focus, cx);
                }
            }
            window.dispatch_action(action.boxed_clone(), cx);
        })
    };
    let model_op = |f: fn(Entity<RepoModel>, &mut Window, &mut App)| -> Run {
        let entity = entity.clone();
        Rc::new(move |window, cx| {
            if let Some(model) = entity.upgrade().map(|w| w.read(cx).model.clone()) {
                f(model, window, cx);
            }
        })
    };
    let open: Run = {
        let entity = entity.clone();
        Rc::new(move |window, cx| {
            entity.update(cx, |this, cx| this.open_repository(window, cx)).ok();
        })
    };
    let new_module: Run = {
        let entity = entity.clone();
        Rc::new(move |window, cx| {
            entity.update(cx, |this, cx| this.new_module(window, cx)).ok();
        })
    };
    let vector_asset: Run = {
        let entity = entity.clone();
        Rc::new(move |window, cx| {
            entity.update(cx, |this, cx| this.new_vector_asset("", window, cx)).ok();
        })
    };
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let shortcut = |action: &dyn gpui_kit::Action| {
        keymap
            .bindings_for_action(action)
            .last()
            .map(|b| b.keystrokes().iter().map(|k| gpui_kit::component::kbd::Kbd::format(k.inner())).collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };
    let about = format!("About {APP_NAME}");
    let mut entries: Vec<(&str, &str, &[&str], String, Run)> = vec![
        ("New Project…", "File", &["Create"], String::new(), model_op(crate::ui::new_project_dialog::open)),
        ("New Module…", "File", &["Create", "Library"], String::new(), new_module),
        ("New Vector Asset…", "File", &["Create", "SVG", "Drawable", "Icon"], String::new(), vector_asset),
        ("Open…", "File", &[], String::new(), open),
        ("Get from Version Control…", "File", &["Clone", "Checkout"], String::new(), model_op(clone_dialog::clone)),
        ("Create Git Repository…", "File", &[], String::new(), model_op(|model, _, cx| clone_dialog::init(model, cx))),
        ("Exit", "File", &[], String::new(), Rc::new(|window, cx| crate::ui::dialogs::exit(window, cx))),
        ("Keyboard Shortcuts", "Help", &[], String::new(), Rc::new(|window, cx| dialogs::keymap_reference(window, cx))),
        (&about, "Help", &[], String::new(), Rc::new(|window, cx| dialogs::about(window, cx))),
    ];
    let actions: Vec<(&str, &str, Box<dyn gpui_kit::Action>)> = vec![
        ("Close Project", "File", Box::new(CloseProject)),
        ("Show Project History", "File | Local History", Box::new(ShowProjectHistory)),
        ("Recent Changes", "File | Local History", Box::new(RecentChanges)),
        ("Settings…", "File", Box::new(OpenSettings)),
        ("Project Structure…", "File", Box::new(ProjectStructure)),
        ("Hide All Tool Windows", "View", Box::new(HideAllToolWindows)),
        ("Recent Locations", "View", Box::new(RecentLocations)),
        ("Last Edit Location", "Navigate", Box::new(LastEditLocation)),
        ("Next Edit Location", "Navigate", Box::new(NextEditLocation)),
        ("Download Sources", "Build", Box::new(DownloadAllSources)),
        ("Generate Signed Bundle / APK…", "Build", Box::new(GenerateSignedApk)),
        ("Analyze APK…", "Build", Box::new(AnalyzeApk)),
        ("Remove Unused Resources…", "Refactor", Box::new(RemoveUnusedResources)),
        ("Apply Changes and Restart Activity", "Run", Box::new(ApplyChanges)),
        ("Apply Code Changes", "Run", Box::new(ApplyCodeChanges)),
        ("Edit Configurations…", "Run", Box::new(EditConfigurations)),
        ("View Breakpoints…", "Run | Debugging Actions", Box::new(ViewBreakpoints)),
        ("SDK Manager", "Tools", Box::new(OpenSdkManager)),
    ];
    for (name, group, action) in actions {
        let keys = shortcut(action.as_ref());
        entries.push((name, group, &[], keys, dispatch(action)));
    }
    let mut entries: Vec<(&str, String, &[&str], String, Run)> = entries.into_iter().map(|(n, g, s, k, r)| (n, g.to_owned(), s, k, r)).collect();
    let mut disabled: Vec<(&str, String, String)> = Vec::new();
    // Every action of the Keymap page, as IntelliJ's Find Action lists
    // them all: the workspace's run from it, the rest in the open editor;
    // the Commit and Log views' own actions only work there.
    for entry in crate::ui::keymap::ENTRIES {
        let Ok(action) = cx.build_action(entry.action, None) else { continue };
        let keys = crate::ui::keymap::first_shortcut(entry.action, cx).flatten().unwrap_or_default();
        // Without version control IntelliJ greys what needs it; the VCS
        // popup still offers to set it up.
        let no_vcs = unversioned && entry.group == crate::ui::keymap::GIT && entry.action != "workspace::VcsOperations";
        let run: Run = if no_vcs {
            disabled.push((entry.search_name(), "Git".to_owned(), keys));
            continue;
        } else if entry.action.starts_with("workspace::") {
            dispatch(action)
        } else if entry.action.starts_with("commit_view::") || entry.action.starts_with("git_log::") {
            continue;
        } else {
            // Without an editor: listed, disabled (IntelliJ greys it).
            let Some(editor) = editor.clone() else {
                let group = entry.group.strip_prefix("Main Menu/").unwrap_or(entry.group).replace('/', " | ");
                disabled.push((entry.search_name(), group, keys));
                continue;
            };
            Rc::new(move |window, cx| {
                editor.update(cx, |editor, cx| editor.focus(window, cx));
                window.dispatch_action(action.boxed_clone(), cx);
            })
        };
        let group = entry.group.strip_prefix("Main Menu/").unwrap_or(entry.group).replace('/', " | ");
        entries.push((entry.search_name(), group, &[], keys, run));
    }
    let disabled_names: std::collections::HashSet<&str> = disabled.iter().map(|(name, ..)| *name).collect();
    for (name, group, keys) in disabled {
        entries.push((name, group, &[], keys, Rc::new(|_, _| {})));
    }
    let mut seen = std::collections::HashSet::new();
    entries
        .into_iter()
        .filter(|(name, ..)| !existing.iter().any(|e| e.name == *name) && seen.insert(*name))
        .map(|(name, group, synonyms, shortcut, run)| crate::ui::search_everywhere::ActionEntry {
            name: name.to_owned(),
            shortcut,
            group,
            synonyms: synonyms.iter().map(|s| (*s).to_owned()).collect(),
            run,
            enabled: !disabled_names.contains(name),
        })
        .collect()
}

/// An editor command in the main menu, as IntelliJ's: its shortcut in the
/// active keymap; it runs in the open editor, and is disabled without one.
fn editor_command(entity: &Entity<Workspace>, label: SharedString, name: &'static str, action: Box<dyn gpui_kit::Action>, cx: &App) -> PopupMenuItem {
    let shortcut = crate::ui::keymap::first_shortcut(name, cx).flatten().unwrap_or_default();
    let editor = entity.read(cx).editor().cloned();
    let disabled = editor.is_none();
    PopupMenuItem::element(move |_, cx| {
        let palette = cx.palette().clone();
        h_flex()
            .w_full()
            .min_w(px(220.))
            .gap_6()
            .child(div().flex_1().child(label.clone()))
            .when(!shortcut.is_empty(), |el| el.child(div().text_color(palette.text_secondary).child(shortcut.clone())))
    })
    .disabled(disabled)
    .on_click(move |_, window, cx| {
        if let Some(editor) = &editor {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
            window.dispatch_action(action.boxed_clone(), cx);
        }
    })
}
