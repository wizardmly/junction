---
id: ux-start-new-line-before
title: Start New Line Before Current（Ctrl+Alt+Enter）
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-start-new-line-before
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

Android Studio 的 Start New Line Before Current（`EditorStartNewLineBefore`，Ctrl+Alt+Enter，macOS ⌥⌘↩）在当前行上面开一个空行，光标停在新行该有的缩进处。Junction 还没有这个动作。

## 进度
