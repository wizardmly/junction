---
id: ux-java-typed-braces
title: Java 方法体里输入 { 照 IntelliJ 不自动补 }（Enter 时再补），switch 的 case -> 规则加 { 时把后面的语句包进去
features: "49. 编辑器基础操作"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-java-typed-braces
pr: 595
claimed: 2026-12-16
files:
  - vendor/gpui-base/src/input/base/state.rs
  - docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `JavaTypedHandlerBase.beforeCharTyped`（`c == '{'` 分支）和 `JavaTypingTest`：

- 方法体等代码块里输入 `{` 只插入 `{`，不补 `}`（IntelliJ 的注释：“manually wrapping part of method's code in 'if', 'while', etc”），按 Enter 时再由 “Insert pair '}'” 补上；lambda 的 `-> {`、匿名类 `new X() {`、局部类 / record、数组初始化 `= {`、类体里照常补 `}`；
- `case X -> ` 后面已经有语句时输入 `{`，把这条规则后面的表达式 / throw 语句包进 `{ … }`（`processOpenBraceInOneLineCaseRule`）；
- `if (x|)` / `while (x|)` 里输入 `{` 补全成代码块（`processWhileAndIfStatementBody`，IntelliJ 走 Complete Current Statement）。

## 进度

- 2026-12-16：做完。改动在 vendor/gpui-base/src/input/base/state.rs：
  - `kotlin_typed_pair()` 的 Java `{` 走新 `java_brace_pair(at)`：光标前（去掉注释）以 `=`、`]`、`,` 结尾时照常补；往回找还没关上的 `{`（只算代码里的，最多 64KB），没有（文件顶层）、它前面的声明（新 `java_brace_header()`：去掉注释后到上一个 `;`/`{`/`}`）是类体（新 `java_header_opens_class_body()`：有 class / interface / enum / record，或 `new X(…)` 匿名类）或数组初始化时照常补；否则在代码块里：后面跟着 switch 规则的语句时不补，新 `{` 前是 `->`、类声明、匿名类时照常补，其余不补。
  - 新 `java_case_rule_body_end(at, body)`：`case …->` / `default ->`（也可以在上一行）后面的语句一直到下一个 `case` / `default` / `}`、块语句或 `return` 等为止，返回最后一个 `;` 之后的位置；新 `wrap_java_case_rule()` 在输入后插入 `\n` + case 行缩进 + `}`，语句在同一行时挪到下一行多缩一级。两处编辑分开做（一次传两个范围会在每处留一个光标）。包了以后不再按行首 `{` 重新缩进（IntelliJ 也不缩）。
  - 新 `java_brace_completes_statement()`：`if` / `while` 条件的 `)` 前输入 `{`，`)` 后面这行是空的、下面下一行非空行是 `}` 或没有时，把 `)` 到行尾换成 `) {` + 缩进一级的空行 + `}`，在单光标输入路径里排在 app 的 typed hook 之前。
  - 对照：IntelliJ `JavaTypingTest` / `AbstractBasicJavaTypingTest` 的数据（临时 probe，没提交）37 个单光标用例 17 → 23；testFixIfByBrace / testFixWhileByBrace 因为 IntelliJ 还会把整段按 4 格重排，逐字比较仍算不一致。Kotlin `TypedHandlerTest` 85、Kotlin Backspace 22 不变。
  - 测试 `test_typing_braces_after_java_typing_test_cases`。Xvfb 实测：`if (a) ` 后输入 `{` 不补 `}`；`run(() -> |);` 输入 `{` 得到 `{}`；`while (ok(|))` 输入 `{` 补成三行的代码块。
  - 没做：`(` 在 `{` 前的自动配对（testInsertPairParenBeforeTryBlock）、输入 `}` 时把块里的代码重新缩进（testIndentRBrace）、Java 字符串模板。
