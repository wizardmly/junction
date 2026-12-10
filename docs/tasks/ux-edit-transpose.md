---
id: ux-edit-transpose
title: Edit 菜单加 Transpose（照 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-edit-transpose
pr: 486
claimed: 2026-12-10
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs（一行）, src/ui/workspace/menu.rs（一行）, src/ui/keymap.rs（一行）
---

## 要做什么

AS 的 Edit 菜单在 Reverse Lines 后面有 Transpose（IntelliJ `EditorTranspose`，`TransposeAction`；macOS 默认 ⌃T，Windows / Linux 没有默认键），Junction 没有。

照 `TransposeAction`：

- 所有光标都没有选区时，每个光标交换它前后两个字符，光标移到两个字符后面；光标在行尾时交换它前面两个字符，光标不动。按文档里的前一个字符算，所以行首会和上一行的换行交换。
- 有多个光标、每个都有选区时，选中的文字轮换：每个选区换成前一个选区的文字，第一个换成最后一个的。
- 其他情况（一个选区、有的有选区有的没有）什么也不做。

## 进度

- 2026-12-10：
  - `domain::line_edit::transpose(text, selections)`，按码位交换（IntelliJ 按 code point），单测 `transposes_like_intellij`。
  - `editing.rs` 加 `Transpose` 动作，经 `edit_carets` 处理多光标，一次撤销；macOS 绑 `ctrl-t`；`file_editor.rs` 注册；Edit 菜单 Reverse Lines 后面；Keymap 页 Editor Actions 里（`EditorTranspose`）。
  - `cargo test` 975 个全过。Linux 实测（Xvfb）：`abcd` 光标在 a 后面，Edit › Transpose 变成 `bacd`，光标在 `ba` 后面。轮换选区只在单测里测过。
