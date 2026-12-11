---
id: ux-split-line
title: Split Line（Ctrl+Enter）
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-split-line
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

Android Studio 里 Ctrl+Enter（macOS ⌘↩）是 Split Line（`EditorSplitLine`）：在光标处断行、新行照 Enter 缩进，光标留在原处（断点前面）。Junction 的编辑器里 Ctrl+Enter 现在和 Enter 一样，光标会跟到下一行。

## 进度
