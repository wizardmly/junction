---
id: ux-inspection-widget-menu
title: 体验：编辑器右上角检查小部件弹窗的 ⋮ 菜单（Next Error 走向、Auto-Import 提示、Compact View）
features: 编辑器 error stripe
status: claimed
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
