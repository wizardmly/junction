---
id: focus-back-to-editor
title: 关掉工具窗口、弹窗后键盘回到编辑器
features: "窗口与布局：工具窗口"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/focus-back-to-editor
pr:
claimed: 2026-12-25
files: src/ui/workspace/panels.rs、src/ui/workspace/tabs.rs、src/ui/workspace/mod.rs、src/ui/workspace/search.rs
---

## 要做什么

用快捷键（Alt+1、Alt+7、Shift+Escape……）或“Hide”关掉工具窗口后，焦点给了整个窗口，
键盘输入进不了编辑器；这时再 Ctrl+G 跳转，跳完也还是打不了字。

IntelliJ（`ToolWindowManagerImpl.hideToolWindow` → `activateEditorComponent`）：关掉的是活动窗口时，焦点回到编辑器。
工具窗口里按 Escape（`FocusEditor`）也把焦点还给编辑器。

## 进度

### 2026-12-25

- 认领。
