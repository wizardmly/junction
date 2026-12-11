---
id: ux-split-line
title: Split Line（Ctrl+Enter）
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-split-line
pr: 517
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

Android Studio 里 Ctrl+Enter（macOS ⌘↩）是 Split Line（`EditorSplitLine`）：在光标处断行、新行照 Enter 缩进，光标留在原处（断点前面）。Junction 的编辑器里 Ctrl+Enter 现在和 Enter 一样，光标会跟到下一行。

## 进度

- 2026-12-11：
  - vendor `InputState::split_line`：每个光标前都只有空白时，在行首插入“这段空白 + 换行”，光标停在新的上一行末尾（同 IntelliJ 的特例）；否则调 `enter()`，之后把每个光标放回它所在新行行首的前一个位置，也就是断行前面（`{|}` 拆三行时就是 `{` 后面）。
  - `editing::SplitLine` 动作，绑 `secondary-enter`（Linux / Windows Ctrl+Enter，macOS Cmd+Enter，盖过组件库把它当作 Enter 的绑定），Keymap 表 `EditorSplitLine`；只读文件给只读提示。
  - 测试：vendor `test_split_line_keeps_the_caret`；Xvfb 里在 `listOf(` 后按 Ctrl+Enter，参数挪到下一行缩进 4 格，光标留在 `(` 后面。
