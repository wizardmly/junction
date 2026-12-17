---
id: ux-cut-line-end
title: Cut up to Line End、Delete to Line End / Start 照 IntelliJ
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-cut-line-end
pr: 636
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor/editing.rs, src/ui/keymap.rs, src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ 的 Editor Actions 里有 Cut up to Line End（`EditorCutLineEnd`，macOS keymap 默认 ⌃K）、Delete to Line End（`EditorDeleteToLineEnd`）、Delete to Line Start（`EditorDeleteToLineStart`）。Junction 的 Keymap 页和 Find Action 里都没有这三个动作，macOS 上 ⌃K 什么也不做。

照 IntelliJ 的 `CutLineEndAction` / `CutLineActionHandler` 和测试数据 `multiCaret/EditorCutLineEnd`、`EditorDeleteToLineEnd/Start`：

- Cut up to Line End：每个光标从光标剪到行尾，忽略选区；光标后只剩空白（或已在行尾）时连换行一起剪。一个光标时连续按会把剪下的文字接在一起放进剪贴板（IntelliJ 的 kill ring）；多个光标时各段用换行连起来。
- Delete to Line End / Start：有选区时删选区；否则删到行尾 / 行首，在行尾 / 行首时删掉换行；删到行尾时后面只剩空白也连换行一起删。

## 进度

- 2026-12-17：做完。
  - `src/domain/line_edit.rs` `cut_line_ends(text, carets)`：每个光标的剪切范围（到行尾，只剩空格 / Tab 且不在文末时连换行），同一行上的多个范围取并集一起删，返回剪贴板文字（按光标顺序用换行连）、新文本和光标位置。测试 `cuts_to_line_ends`（含 IntelliJ 的 EditorCutLineEnd 用例）。
  - `src/ui/file_editor/editing.rs`：`editing::CutLineEnd` 动作和 `cut_line_end`；macOS 绑 `ctrl-k`（和 Transpose 一样只在 macOS）。kill ring 用全局 `LastKill(Option<Kill>)` 记上一次单光标剪切的文件、位置、剪贴板文字和剪完后的文本哈希；下一次剪切同一文件同一位置、文本没变、剪贴板还是那段文字时把新剪的接在后面。多光标剪切清掉它。
  - `vendor/gpui-base/src/input/base/state.rs` `delete_to_end_of_line`：多行输入里光标后只剩空白时连换行一起删（标了 `Junction:`），测试 `test_delete_to_line_end_takes_the_break_after_blanks`。
  - `src/ui/keymap.rs`：Editor Actions 加 Delete to Line Start（`input::DeleteToBeginningOfLine`）、Delete to Line End（`input::DeleteToEndOfLine`）、Cut up to Line End（`editing::CutLineEnd`）。macOS 上组件库原来给前两个绑的 ⌘⌫ / ⌘⌦ 现在由 IntelliJ keymap 决定（IntelliJ 里 ⌘⌫ 是 Delete Line）。
  - 和 IntelliJ 的差别：IntelliJ 的 kill ring 不检查中间有没有别的编辑，Junction 改过文件就重新开始；Delete to Line End / Start 开了软换行时按显示行。
  - 测过：`cargo test` 1096 通过，组件库测试 1351 通过（8 个失败和 master 一样），release 构建 11 个警告（和 master 一样），Linux Xvfb 用 Find Action 实测三个动作。macOS 的 ⌃K 没有真机验证。
