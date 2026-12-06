---
id: ux-editor-context-menu
title: 编辑器右键菜单按 AS 现在的排法
features: [编辑器右键菜单按 AS 现在的排法]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-editor-context-menu
pr: 394
claimed: 2026-12-06
files: [src/ui/file_editor.rs, src/ui/file_menus.rs, vendor/gpui-component/src/input/input.rs, vendor/gpui-component/src/input/editor.rs]
---

## 要做什么

编辑器右键菜单还是旧版 IntelliJ 的排法（Copy / Cut / Paste / Select All 打头，下面一长串 Go to、Hierarchy、Surround、Reformat……），和现在的 AS 对不上。按 IntelliJ 的 `EditorPopupMenu`（PlatformActions.xml、LangActions.xml）重排。

## 进度

- 2026-12-06：
  - 菜单顺序：Show Context Actions｜Cut、Copy（只在点在选区里时）、Paste（只读文件不显示）、Copy / Paste Special｜Find Usages、Go To ›｜Folding ›｜Rename…、Refactor ›、Generate…｜Open In ›｜Git ›、Local History ›｜Compare with Clipboard。依据：`EditorCopyPastProvider.isCopyVisible / isCutVisible`（光标在选区里才显示），`EditorPopupMenu1.FindRefactor`、`EditorLangPopupMenu`、`SplitRevealGroup`。
  - 右键时编辑器状态正在更新，不能在菜单回调里读它（会 double lease panic）。给 gpui-component 的 `Input` / `Editor` 加了 `context_menu_with`，回调多一个 `InputContextMenuCapabilities`（`has_selection()` 等），原来的 `context_menu` 不变。
  - Open In 新增三个动作 `RevealInFiles`、`OpenInTerminal`、`OpenInAssociatedApplication`，用 file_menus.rs 里 Project 窗口同名菜单的函数（改成 `pub(crate)`），路径用 `FileEditor::disk_path`。
  - FEATURES 里几处写着“右键菜单也有”的（Surround With、Reformat、Hierarchy、Unwrap）改成 Find Action / 快捷键。
- 没做：Column Selection Mode（还没有列选择模式开关）、Go To 的 Type Declaration / Super Method / Test、Run 组（Run 'X'）。
