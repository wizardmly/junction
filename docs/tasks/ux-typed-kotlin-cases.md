---
id: ux-typed-kotlin-cases
title: Kotlin 里输入字符对照 IntelliJ 的 TypedHandlerTest 补漏：<> 自动配对、""" 自动补全、控制语句后的 { 不乱补 }、行首 . 和 { 自动缩进
features: "49. 编辑器基础操作"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-typed-kotlin-cases
pr:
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
