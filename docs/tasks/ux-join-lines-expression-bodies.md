---
id: ux-join-lines-expression-bodies
title: Join Lines 把 Kotlin 单 return 函数体转成表达式体、Java lambda 块转成表达式
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-expression-bodies
pr: 544
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

接着 #543：
- Kotlin `JoinBlockIntoSingleStatementHandler` 的 `isConvertableToExpressionBody`：`fun f(): Int {` + `return 1` + `}` → `fun f(): Int = 1`。
- Java `BlockJoinLinesHandler` 的 lambda 分支（`LambdaUtil.extractSingleExpressionFromBody`）：
  `x -> {` + `return y;` + `}` → `x -> y`，`() -> {` + `foo();` + `});` → `() -> foo());`。

## 进度

- 2026-12-12：`line_edit.rs` 加 `expression_body`，在 `smart_join` 里排在 `unwrap_block` 前：Kotlin 认 `fun` 声明（`)` 或 `): 类型` 结尾）以 `{` 结尾、下一行 `return 值`、再下一行只有 `}`，换成 `= 值`，光标在值开头；Java 认以 `-> {` 结尾的 lambda、下一行 `return 值;` 或单独的调用 `foo(x);`、再下一行以 `}` 开头（后面的 `);` `, b)` 保留），换成表达式，光标在表达式开头。单元测试加在 `joins_comments_and_declarations`（7 个用例）。Linux Xvfb 实测：`fun twice(a: Int): Int {` / `return a * 2` / `}` → `fun twice(a: Int): Int = a * 2`；`list.forEach(x -> {` / `System.out.println(x);` / `});` → `list.forEach(x -> System.out.println(x));`。
- 没做：Kotlin 没写返回类型的 Unit 函数（IntelliJ 也会转，但要看推断的类型）、赋值等其他表达式语句的 lambda。
