---
id: ux-join-lines-multicaret
title: Join Lines 多光标和选区照 IntelliJ
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-multicaret
pr:
claimed: 2026-12-17
files: [src/domain/line_edit.rs, src/ui/file_editor/editing.rs]
---

## 要做什么

Join Lines（Ctrl+Shift+J）对照 IntelliJ 的 `JoinLinesHandler`（`EditorActionHandler.ForEachCaret`）和测试数据 `platform-tests/testData/editor/multiCaret/EditorJoinLines-*`，有三处不一样：

- 选区只在一行里时，IntelliJ 不合并（`lineCount` 为 0），Junction 把这一行和下一行合了。
- 选中多行合并后，IntelliJ 保留选区（光标在选区末尾），Junction 把选区丢了，只剩一个光标。
- 多光标时 IntelliJ 从前往后每个光标各做一次，前一个光标合并后和它在同一行的光标会再合一次；Junction 同一行（或被前面光标合并过的行）上的光标直接跳过，测试数据里“选中第 4–5 行 + 第 5 行一个光标”的情况第 6 行没合上去。

## 进度
