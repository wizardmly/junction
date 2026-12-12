---
id: ux-join-lines-kotlin
title: Kotlin 的 Join Lines：声明加赋值、字符串拼接、单语句块、两条语句加分号
features: 编辑器 › Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-kotlin
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs
---

## 要做什么

照 IntelliJ Kotlin 插件的 Join Lines 处理（`plugins/kotlin/.../joinLines`）：
- `JoinDeclarationAndAssignmentHandler`：`val x: Int` + `x = 1` → `val x: Int = 1`，光标在声明开头。
- `JoinToStringTemplateHandler`：`"a" +` + `"b"` → `"ab"`。
- `JoinBlockIntoSingleStatementHandler`：`if (x) {` + 一条语句 + `}` → `if (x) foo()`（`else`、`for`、`while`、`when` 分支同样）。
- `JoinStatementsAddSemicolonHandler`：函数体里两条语句合成一行时加 `;`（`foo()` + `bar()` → `foo(); bar()`），属性声明后总是加。

## 进度
