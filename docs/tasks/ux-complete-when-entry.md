---
id: ux-complete-when-entry
title: Complete Current Statement：Kotlin when 分支
features: [Complete Current Statement]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-when-entry
pr: 378
claimed: 2026-12-06
files: [src/domain/complete_statement.rs]
---

## 要做什么

ux-complete-statement 没做的 Kotlin `when` 分支：IntelliJ 在 `when (i) { 1| }` 上按 Ctrl+Shift+Enter 得到 `1 -> {` 和代码块（`KotlinMissingWhenEntryBodyFixer`）。

## 进度

- 2026-12-06：`complete_statement.rs` 加 `in_when`（往上第一行缩进更浅的行是以 `{` 结尾、含 `when` 一词的行）和 `when_entry`：没有 `->` 的分支（`1`、`1, 2, 3`、`is A`、`else`）补 ` -> {` 和块，`1 ->` / `1 -> ` 补块，`1 -> {` 按已有的块处理；`1 -> foo(1` 这种有分支体的按普通语句（关括号）；以 `-` / `,` / `(` 结尾的没写完，只开新行。单元测试 `kotlin_when_entries` 照 IntelliJ `AbstractSmartEnterTest` 的 WhenEntry、WhenEntryWithSomeConditions、WhenEntryWithSpaces、WhenEntryWithArrow(AndSpaces)、When4、When5。
