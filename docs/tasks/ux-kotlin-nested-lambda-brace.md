---
id: ux-kotlin-nested-lambda-brace
title: Kotlin 一行内的 lambda 里在 ) 后输 { 时照 IntelliJ 补成 {} 加空格
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-nested-lambda-brace
pr:
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `KotlinTypedHandler.charTyped('{')` 和 KotlinTypedHandlerTest.testInsertSpaceAfterRightBraceOfNestedLambda：光标紧挨着同一行开始的 lambda 的 `}`、前面是 `)` / `else` / `try` 时输 `{`，补成 `{|} }`（右括号后加一个空格）。

## 进度
