---
id: ux-permute-lines-disabled
title: 没有两行可排时 Edit › Sort Lines / Reverse Lines 置灰（同 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-permute-lines-disabled
pr:
claimed: 2026-12-10
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs, src/ui/workspace/menu.rs（几行）
---

## 要做什么

Sort Lines / Reverse Lines 只在至少有两行可排时起作用（任务 ux-edit-sort-reverse-lines），但只有一行的文件、或选区只在一行里时，Edit 菜单项仍然可点，点了什么也不发生。IntelliJ 的 `AbstractPermuteLinesHandler.isEnabledForCaret` 在 `getTargetLineRange` 为空时让它不可用，菜单里显示成灰色。

## 进度
