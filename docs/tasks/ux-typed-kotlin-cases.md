---
id: ux-typed-kotlin-cases
title: Kotlin 里输入字符对照 IntelliJ 的 TypedHandlerTest 补漏：<> 自动配对、""" 自动补全、控制语句后的 { 不乱补 }、行首 . 和 { 自动缩进
features: "49. 编辑器基础操作"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-typed-kotlin-cases
pr: 593
claimed: 2026-12-16
files:
  - vendor/gpui-base/src/input/base/state.rs
  - docs/FEATURES.md
---

## 要做什么

拿 IntelliJ Kotlin 插件的 `TypedHandlerTest`（plugins/kotlin/fir/tests/.../editor/TypedHandlerTest.kt）里的用例对一遍 Junction 输入字符时的行为，补最常碰到的几种：

- 类名后面（`HashSet<`、`List<`、`class Some<`）和 `fun ` 后面输入 `<` 自动补 `>`（IntelliJ 的 `LtGtTypingUtils.shouldAutoCloseAngleBracket`，Java 同理）；`a <`、`listOf<` 这种不补；
- `""` 后面再输入 `"` 变成 `"""|"""`；
- `if (…)` / `while (…)` / `for (…)` / `else` / `try` 后面输入 `{`，后面已经有要包进去的语句时不补 `}`；
- 行首输入 `.`、`?.`、`{` 时按该在的位置重新缩进这一行。

## 进度

- 2026-12-16：做完。改动都在 vendor/gpui-base/src/input/base/state.rs：
  - `auto_close_target()` 先问新的 `kotlin_typed_pair(at, text)`：`<` 前是类名样子的标识符（大写开头，单个字母或后面有小写，照 `TypedHandlerUtil.isClassLikeIdentifier`）、Kotlin 的 `fun `、Java 的 `.` 时补 `>`，其他情况不补；Kotlin `""` 后的 `"` 补成 `"""|"""`（开头的两个引号前面要是代码、不是转义、后面不是 `"`）；Kotlin 的 `{` 走 `kotlin_brace_wraps_body(at)`：往上最多 20 行找到前一段非空文字，以 `if/for/while (…)`、`else`、`try` 结尾，而光标后（跳过空白和 `//` 注释）不是 `}`、`)`、文件结尾时不补 `}`（照 `KotlinTypedHandler.beforeCharTyped` 的 CONTROL_FLOW_EXPRESSIONS）。
  - `skip_over_target()`：Kotlin / Java 里输入 `>` 而光标后正好是 `>`，行里前面没配上的 `<` 多于 `>`（`->` 不算）或这个 `>` 是自动补的，就跳过。
  - 新 `reindent_typed_line()`：多行编辑器单光标输入后，在插入路径末尾调用。`{` 用已有的 `proper_indent()`；`}` 往回找配对的 `{`（只算代码里的，最多 64KB），用那一行的缩进；Kotlin 的 `.`、`?.` 用 `proper_indent()` 的调用链规则；`?:`、`&&`、`||`、`:`、`get(` / `set(` 用新 `kotlin_continuation_indent()`。Smart indent 关掉时不动。
  - 对照：IntelliJ Kotlin `TypedHandlerTest` 用临时 probe（没提交，抽取脚本把 doTypeTest / testValInserter / doLtGtTest 转成文件）跑 96 个用例，45 → 76。剩下的：data class 参数自动加 `val`（9 个，`KotlinTypedHandlerHelper.dataClassValParameterInsert`，可以单独做）、`${` 打在已有文字前（3 个）、用打字模拟 Enter 的 4 个、旧代码风格的 `&&`、嵌套 lambda 的空格，另有 2 个是测试用的 `CStyleComments` 不认转义引号导致的。
  - 测试 `test_typing_after_kotlin_typed_handler_cases`。Xvfb 实测：`List|` 输入 `<Int>` → `List<Int>`；`""` 后输入 `"` → 六个引号；`if (ok)` 下一行有 `foo()` 时输入 ` {` 不补 `}`；`Test()` 下一行行首输入 `.` 缩进 8 格；`foo()` 下面缩进 8 格的空行输入 `}` 退到 4 格和 `if` 对齐。
