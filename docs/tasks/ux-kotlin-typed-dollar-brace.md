---
id: ux-kotlin-typed-dollar-brace
title: Kotlin 字符串里刚输的 $ 后输 { 时照 IntelliJ 补 }，即使后面是名字
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-typed-dollar-brace
pr: 604
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `KotlinTypedHandler.charTyped`（`isAfterTypedDollar`、`isSimpleLongTemplateEntry`）和 KotlinTypedHandlerTest 的 testTypeStringTemplateStart*：字符串里在一个名字前面连着输 `${` 时也补 `}`（`"|something"` → `"${|}something"`），除非结果正好是 `${name}`；`$` 原来就在时仍不补。

## 进度

- 2026-12-16：`InputBaseState` 加字段 `kotlin_typed_dollar`（单光标输入时，Kotlin 字符串里输 `$` 记下位置，下一次输入覆盖），`auto_close_target` 的 `${` 规则在后面是名字时问 `kotlin_template_wraps_more_than_a_name`。测试 `test_kotlin_typed_template_start_before_a_name`（KotlinTypedHandlerTest 的 6 个用例）。
- 用 KotlinTypedHandlerTest 的 96 个输入用例（探针，测试用的简化语境）重新跑：84 过，剩下 12 个里多数是简化语境不认转义、原始字符串、`${}` 造成的，真实 tree-sitter 语境下不受影响；Smart Enter 的 4 个、`testContinueWithAnd`、`testInsertSpaceAfterRightBraceOfNestedLambda` 是没做的功能。
