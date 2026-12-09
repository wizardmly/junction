---
id: ux-completion-kotlin-property-icons
title: 体验：补全里 Kotlin 的 val / var 属性和局部变量用 Android Studio 的图标
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-kotlin-property-icons
pr: 442
claimed: 2026-12-09
files:
  - src/index/symbols.rs
  - src/index/locals.rs
  - src/domain/completion.rs
  - src/infra/index_code_model.rs
  - src/ui/completion.rs
  - assets/as-icons/src/
---

## 要做什么

Android Studio 补全列表里 Kotlin 属性按 `val` / `var` 画不同图标（IntelliJ `KotlinIconProvider`：属性 `val` 用紫色圆圈 v 的 `FIELD_VAL`，`var` 用紫色方块 v 的 `FIELD_VAR`；局部 `val` 用橙色方块 v 的 `VAL`，局部 `var` 用平台的 Variable 图标）。Junction 把 Kotlin 属性都画成 Java 的 Property（圆圈 p），局部变量都画成 Variable，和 AS 对不上。

## 进度
