---
id: ux-add-carets-per-line
title: Add Carets to Ends of Selected Lines（Alt+Shift+G），Find Action 列出编辑器动作
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-add-carets-per-line
pr:
claimed: 2026-12-11
files: src/ui/file_editor/editing.rs, src/domain/line_edit.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs, docs/FEATURES.md
---

## 要做什么

- Android Studio 的 Add Carets to Ends of Selected Lines（`EditorAddCaretPerSelectedLine`，Alt+Shift+G）：把选区变成选中的每一行行尾各一个光标。Junction 还没有。
- Keymap 页的编辑器动作（Split Line、Start New Line Before Current 等）在 Find Action 里搜不到，IntelliJ 的 Find Action 列出全部动作。

## 进度
