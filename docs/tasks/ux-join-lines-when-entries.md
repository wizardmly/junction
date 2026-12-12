---
id: ux-join-lines-when-entries
title: Kotlin Join Lines 合并 when 分支、去掉多余的尾逗号
features: 编辑器 › Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-when-entries
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

照 Kotlin 插件的 `JoinWhenEntryHandler`：`when` 里相邻两个一行写完的分支，右边表达式相同时合成一个分支
（有主语 `when (x)` 用 `, `，没有主语用 ` || `），不同或下一个是 `else` 时用 `; ` 连接。照
`JoinWithTrailingCommaHandler`：合并后括号里的内容变成一行时，去掉多余的尾逗号（`foo(a, b,` + `)` → `foo(a, b)`）。

## 进度
