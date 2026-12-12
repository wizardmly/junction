---
id: ux-join-lines-kotlin
title: Kotlin 的 Join Lines：声明加赋值、字符串拼接、单语句块、两条语句加分号
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-kotlin
pr: 543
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

- 2026-12-12：`line_edit.rs` 把 Java / Kotlin 的合并收进 `smart_join`（返回替换范围、内容和光标）；`JoinSyntax` 加 `kotlin`。新函数：`join_kotlin_property`（`val` / `var` 前只有可见性等修饰符、没有 `=` / `by` / 花括号，下一行 `名字 = 值`）、`kotlin_statements`（上一行完整：不以 `{ ( [ , = + - . ? : -> }` 等结尾、括号不多开、没有行注释；下一行以字母、数字、`_ " ' ( ! @` 开头且不是 `else catch finally get set by where as is in`；属性声明随处加，否则要在函数体或 lambda 里）、`in_function_body`（往上找最里层没关的 `{`，那行有 `class` / `object` / `interface` / `when` 且没有 `fun` 时不算）；`unwrap_block` 认 Kotlin 的 `when` 分支、语句不以 `;` 结尾、跳过里面是 `if` 的。Kotlin 字符串拼接复用 `join_literals`。单元测试加在 `joins_comments_and_declarations`（Kotlin 14 个用例）。Linux Xvfb 实测：`val x: Int` / `x = 1` → `val x: Int = 1`，`if (a) {` / `println(x)` / `}` → `if (a) println(x)`，`foo()` / `bar()` → `foo(); bar()`。
- 没做：`JoinBlockIntoSingleStatementHandler` 的单 return 函数体转表达式体和嵌套 `if` 合并、`JoinInitializerAndIfToElvisHandler`、`JoinWhenEntryHandler`、`JoinWithTrailingCommaHandler`、KDoc。
