---
id: ux-edit-sort-reverse-lines
title: Edit 菜单加 Sort Lines / Reverse Lines（照 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-edit-sort-reverse-lines
pr: 485
claimed: 2026-12-10
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs（两行）, src/ui/workspace/menu.rs（两行）, src/ui/keymap.rs（两行）
---

## 要做什么

AS 的 Edit 菜单在 Duplicate Line or Selection 后面有 Sort Lines 和 Reverse Lines（IntelliJ `PlatformActions.xml` 的 EditSmartGroup，`EditorSortLines` / `EditorReverseLines`，没有默认快捷键），Junction 没有。

照 `AbstractPermuteLinesHandler`：

- 没有选区时作用于整个文件，有选区时作用于选区从首行到末行；选区停在某行行首时那一行不算；不到两行时什么也不做。
- Sort Lines 按字符串排序（`Arrays.parallelSort`），Reverse Lines 倒过来。
- 之后有选区时选区盖住这些行（到最后一行的换行后面）；没有选区时光标跟着它所在的那一行走，列不变。

## 进度

- 2026-12-10：
  - `domain::line_edit::permute_lines(text, sel, reverse)`，单测 `sorts_and_reverses_lines_like_intellij`。排序按 Rust 的 `str` 顺序（码位），IntelliJ 按 UTF-16，只有 BMP 以外的字符和 U+E000 以上的字符之间可能排得不一样。
  - `editing.rs` 加 `SortLines` / `ReverseLines` 动作，用 `edit_with`（主光标），一次撤销；`file_editor.rs` 注册；Edit 菜单 Duplicate Line or Selection 后面两项；Keymap 页的 Editor Actions 里两项（IntelliJ id `EditorSortLines` / `EditorReverseLines`，没有默认键）。
  - `cargo test` 974 个全过。Linux 实测（Xvfb）：一个五行的文本文件，光标在 mango 那行时 Sort Lines 排成 apple…zebra、光标跟到第 4 行；Reverse Lines 倒过来、光标跟着 apple 到第 5 行。
  - 没做：多光标时每个光标各排一次（现在只按主光标）。
