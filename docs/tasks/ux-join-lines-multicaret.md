---
id: ux-join-lines-multicaret
title: Join Lines 多光标和选区照 IntelliJ
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-multicaret
pr: 635
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor/editing.rs]
---

## 要做什么

Join Lines（Ctrl+Shift+J）对照 IntelliJ 的 `JoinLinesHandler`（`EditorActionHandler.ForEachCaret`）和测试数据 `platform-tests/testData/editor/multiCaret/EditorJoinLines-*`，有三处不一样：

- 选区只在一行里时，IntelliJ 不合并（`lineCount` 为 0），Junction 把这一行和下一行合了。
- 选中多行合并后，IntelliJ 保留选区（光标在选区末尾），Junction 把选区丢了，只剩一个光标。
- 多光标时 IntelliJ 从前往后每个光标各做一次，前一个光标合并后和它在同一行的光标会再合一次；Junction 同一行（或被前面光标合并过的行）上的光标直接跳过，测试数据里“选中第 4–5 行 + 第 5 行一个光标”的情况第 6 行没合上去。

## 进度

- 2026-12-17：做完。
  - `src/domain/line_edit.rs`：
    - `join_lines_in` 里选区只在一行时返回 `None`；选中多行时返回的选区是原选区经 `offset_map` 映射后的范围（光标在末尾）。
    - 新增 `each_join(text, selections, edit)`：按位置从前往后每个光标调一次 `edit`，每次改完用 `offset_map(old, new)` 把其他光标和选区挪到新文本里。
    - 新增 `offset_map(old, new)`：只有一段变化时，变化前后的位置跟着文字走，落在变化段里的位置收到段首（对齐到两边的字符边界）。
    - 测试 `joins_from_the_first_caret_as_intellij`（IntelliJ 的 EditorJoinLines 用例原样搬过来）、`keeps_offsets_around_a_change`。
  - `src/ui/file_editor/editing.rs` `join_lines`：多光标时用 `edit_carets` + `each_join`，不再用 `edit_each(per_line = true)`。
  - 和 IntelliJ 的差别：单行选区时 IntelliJ 把光标挪到选区末尾，Junction 不动；一个光标的合并动到其他光标所在的变化段里时，那些光标收到变化段开头（IntelliJ 的 RangeMarker 行为类似）。
  - 测过：`cargo test` 1095 通过，release 构建 11 个警告（和 master 一样），Linux Xvfb 实测单行选区不合、跨行选区合并后保留选区、Alt+Shift+G 两个光标连着合成 `line7 line8 line9`。
