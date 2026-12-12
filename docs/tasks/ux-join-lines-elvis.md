---
id: ux-join-lines-elvis
title: Kotlin Join Lines 把初始化和紧跟的判空 if 合成 elvis
features: 编辑器 › Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-elvis
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

照 Kotlin 插件的 `JoinInitializerAndIfToElvisHandler`（`FoldInitializerAndIfUtil.prepareData` / `joinLines`）：在
`val x = foo()` 那行 Join Lines，下一条语句是 `if (x == null) return`（`null == x`、`x !is T`、带花括号的单条语句同样）
时合成 `val x = foo() ?: return`；`!is T` 时成 `foo() as? T ?: return`。`if` 里要是跳出的语句（`return`、`throw`、
`break`、`continue`），不能用到这个变量，`if` 没有 `else`。

## 进度
