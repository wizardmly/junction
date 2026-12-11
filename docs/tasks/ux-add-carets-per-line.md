---
id: ux-add-carets-per-line
title: Add Carets to Ends of Selected Lines（Alt+Shift+G），Find Action 列出编辑器动作
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-add-carets-per-line
pr: 518
claimed: 2026-12-11
files: src/ui/file_editor/editing.rs, src/domain/line_edit.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs, docs/FEATURES.md
---

## 要做什么

- Android Studio 的 Add Carets to Ends of Selected Lines（`EditorAddCaretPerSelectedLine`，Alt+Shift+G）：把选区变成选中的每一行行尾各一个光标。Junction 还没有。
- Keymap 页的编辑器动作（Split Line、Start New Line Before Current 等）在 Find Action 里搜不到，IntelliJ 的 Find Action 列出全部动作。

## 进度

- 2026-12-11：
  - `line_edit::line_ends_in(text, sel)`：选区盖住的每一行的行尾，选区停在后面某行行首时那一行不算（同 IntelliJ 的 `endLine--`）。
  - `FileEditor::add_caret_per_selected_line`（动作 `editing::AddCaretPerSelectedLine`，Alt+Shift+G，macOS 同，IntelliJ 的 Mac keymap 没改这个键）：用 `set_selection_ranges` 一次换成这些光标，活动光标排第一。Keymap 表 `EditorAddCaretPerSelectedLine`。
  - `workspace::menu::find_action_entries` 多收一个打开的编辑器参数，把 `keymap::ENTRIES` 里 “Editor Actions” 组的动作都加进 Find Action：先聚焦编辑器再 dispatch，快捷键用 `first_shortcut(entry.action)`。编辑器要从 `action_entries` 传进来：在 Workspace 正在 update 时读它会 double lease panic（实测 Ctrl+Shift+N 时崩过一次，已改）。
  - 测试：`line_ends_of_a_selection`；Xvfb 里四行选区 Alt+Shift+G 后输 `;`，每行行尾各加一个；Find Action 搜 “split line” / “start new line” 有结果、带快捷键，回车执行正确。
