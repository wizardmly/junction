---
id: ux-kotlin-nested-lambda-brace
title: Kotlin 一行内的 lambda 里在 ) 后输 { 时照 IntelliJ 补成 {} 加空格
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-nested-lambda-brace
pr: 605
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `KotlinTypedHandler.charTyped('{')` 和 KotlinTypedHandlerTest.testInsertSpaceAfterRightBraceOfNestedLambda：光标紧挨着同一行开始的 lambda 的 `}`、前面是 `)` / `else` / `try` 时输 `{`，补成 `{|} }`（右括号后加一个空格）。

## 进度

- 2026-12-16：`kotlin_nested_lambda_brace`，在输入分派里和 `java_brace_completes_statement`、`java_text_block_edit` 一起（自带光标位置，不记成自动配对）。在光标所在行往回找 `}` 配对的 `{`（括号语境一次问完），用 `kotlin_brace_opens_lambda` 判断是不是 lambda。测试 `test_kotlin_brace_before_a_nested_lambda_end`。
- KotlinTypedHandlerTest 探针 88 / 96：剩下 Smart Enter 4 个（没做的功能）、`testContinueWithAnd`（探针里续行缩进设成了 4，IntelliJ 用例按 8）、3 个是探针用的简化语境不认转义 / 原始字符串造成的。
