---
id: ux-kotlin-typed-dollar-brace
title: Kotlin 字符串里刚输的 $ 后输 { 时照 IntelliJ 补 }，即使后面是名字
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-typed-dollar-brace
pr:
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `KotlinTypedHandler.charTyped`（`isAfterTypedDollar`、`isSimpleLongTemplateEntry`）和 KotlinTypedHandlerTest 的 testTypeStringTemplateStart*：字符串里在一个名字前面连着输 `${` 时也补 `}`（`"|something"` → `"${|}something"`），除非结果正好是 `${name}`；`$` 原来就在时仍不补。

## 进度
