---
id: ux-cut-line-end
title: Cut up to Line End、Delete to Line End / Start 照 IntelliJ
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-cut-line-end
pr:
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor/editing.rs, src/ui/keymap.rs, src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ 的 Editor Actions 里有 Cut up to Line End（`EditorCutLineEnd`，macOS keymap 默认 ⌃K）、Delete to Line End（`EditorDeleteToLineEnd`）、Delete to Line Start（`EditorDeleteToLineStart`）。Junction 的 Keymap 页和 Find Action 里都没有这三个动作，macOS 上 ⌃K 什么也不做。

照 IntelliJ 的 `CutLineEndAction` / `CutLineActionHandler` 和测试数据 `multiCaret/EditorCutLineEnd`、`EditorDeleteToLineEnd/Start`：

- Cut up to Line End：每个光标从光标剪到行尾，忽略选区；光标后只剩空白（或已在行尾）时连换行一起剪。一个光标时连续按会把剪下的文字接在一起放进剪贴板（IntelliJ 的 kill ring）；多个光标时各段用换行连起来。
- Delete to Line End / Start：有选区时删选区；否则删到行尾 / 行首，在行尾 / 行首时删掉换行；删到行尾时后面只剩空白也连换行一起删。

## 进度
