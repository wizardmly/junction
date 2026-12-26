---
id: kotlin-smart-cast-color
title: "Kotlin 智能转换的背景色"
features: 编辑器
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/kotlin-smart-cast-color
pr:
claimed: 2026-12-26
files: [src/index/kotlin_reference_colors.rs, src/index/smart_cast.rs, src/theme.rs]
---

## 要做什么

IntelliJ 在被智能转换的变量下面画浅绿背景（`KotlinHighlightInfoTypeSemanticNames.SMART_CAST_VALUE`，深色 `#1A3B2D`，浅色 `#DBFFDB`；隐式接收者是 `SMART_CAST_RECEIVER`），悬停提示 “Smart cast to Foo”。

- 只在用到的地方确实需要转换后的类型时画（`x is String` 之后的 `x.length` 画，`println(x)` 不画）。
- 在 docs/tasks/kotlin-reference-colors.md 的后台计算里一起算，用 `nav::smart_cast` / `smart_cast::at` 认出的转换。
- 宁可漏画也不要画错；和编译器核对（K2 的 `KaSmartCastedReceiver` / `smartCastInfo`）。

## 进度
