---
id: ux-inspection-widget-menu
title: 体验：编辑器右上角检查小部件弹窗的 ⋮ 菜单（Next Error 走向、Auto-Import 提示、Compact View）
features: 编辑器 error stripe
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-inspection-widget-menu
pr: 458
claimed: 2026-12-09
files: src/ui/file_editor/inspection_popup.rs, src/ui/file_editor/error_stripe.rs, src/domain/goto_error.rs, src/settings.rs
---

## 要做什么

IntelliJ 的 `TrafficLightPopup` 右上角有个 ⋮（`MenuAction`，`AllIcons.Actions.More`），菜单是
`TrafficLightRenderer.DefaultUIController.getActions()` 加 `EditorMarkupModelImpl.CompactViewAction`：

- Configure Inspections…（打开 Settings › Editor › Inspections）
- 'Next Error' Action (F2) Goes Through ›  Problems with Highest Priority / All Problems（`DaemonEditorPopup.createGotoGroup`，`DaemonCodeAnalyzerSettings.NEXT_ERROR_ACTION_GOES_TO_ERRORS_FIRST`，默认 true）
- 分隔线
- Show Auto-Import Tooltip（按文件开关，`DaemonCodeAnalyzerImpl.myDisabledHintsFiles`，只记到退出）
- Compact View（`EditorSettingsExternalizable.showInspectionWidget` 取反：小部件换成一个最严重级别的图标，点击开 Problems、悬停照样弹窗）

## 进度

- 2026-12-09：做完（Configure Inspections… 除外，Junction 没有 Inspections 设置页）。
  - `ui/file_editor/inspection_popup.rs`：标题行右边加 ⋮ 按钮，`InspectionPopup.menu` / `next_error` 两个开关，`render_menu` 在弹窗里画菜单（hoverable tooltip 里再弹真正的弹出菜单，鼠标一离开小部件就会关，所以和级别列表一样就地展开）。`NEXT_ERROR_GROUP` 是 IntelliJ 的 `popup.title.next.error.action.0.goes.through` 带上 F2。
  - `settings.rs` 的 `DiffSettings` 加 `next_error_errors_first`（默认 true）、`show_inspection_widget`（默认 true），键 `diff_next_error_errors_first`、`diff_show_inspection_widget`。
  - `domain/goto_error.rs` 的 `target` 多一个 `errors_first` 参数，测试 `all_problems_counts_warnings_too`。
  - `ui/file_editor/import_hint.rs`：`hints_enabled` / `set_hints_enabled` 按文件记关掉的路径（只记到退出），`FileEditor::import_hints_available`、`set_import_hints_enabled`。
  - `ui/file_editor/error_stripe.rs`：Compact View 时只画最严重级别的一个图标，不画数量和上下箭头。
  - Linux 实测见 FEATURES.md。
