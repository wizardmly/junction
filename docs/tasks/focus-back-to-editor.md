---
id: focus-back-to-editor
title: 关掉工具窗口、弹窗后键盘回到编辑器
features: "窗口与布局：工具窗口"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/focus-back-to-editor
pr: 768
claimed: 2026-12-25
files: src/ui/workspace/panels.rs、src/ui/workspace/tabs.rs、src/ui/workspace/mod.rs、src/ui/workspace/search.rs、src/ui/file_editor.rs、src/ui/diff_view.rs
---

## 要做什么

用快捷键（Alt+1、Alt+7、Shift+Escape……）或“Hide”关掉工具窗口后，焦点给了整个窗口，
键盘输入进不了编辑器；这时再 Ctrl+G 跳转，跳完也还是打不了字。

IntelliJ（`ToolWindowManagerImpl.hideToolWindow` → `activateEditorComponent`）：关掉的是活动窗口时，焦点回到编辑器。
工具窗口里按 Escape（`FocusEditor`）也把焦点还给编辑器。

## 进度

### 2026-12-25

- 认领。
- `Workspace::focus_center`（tabs.rs）：把焦点给打开的文件或 diff，没有就给整个窗口（快捷键还能用）；有对话框时不给编辑器，免得打的字进了后面的文件。以前所有 `window.focus(&self.focus)` 的地方（隐藏工具窗口、Hide All、关弹窗、`on_focus_lost`）都改用它，所以“Hide”按钮、关标签页也一样。打开的是图片这种没有文字的文件时，还是给整个窗口。
- 工具窗口里按 Escape 回编辑器；正在快速搜索时先关搜索，终端里 Escape 还是给 shell。
- Search Everywhere / Find in Files 按 Escape 回到打开它之前的地方（`popup_opener`：从项目树打开就回项目树）；选中结果打开文件时焦点在那个文件里。
- Linux 窗口里试过：Alt+1、Alt+7、Alt+F12、Escape、Ctrl+Shift+F12、Ctrl+Shift+N、Ctrl+Shift+F、Ctrl+E、Settings、关标签页、终端，之后打字都进编辑器。
