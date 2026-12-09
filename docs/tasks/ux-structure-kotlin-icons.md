---
id: ux-structure-kotlin-icons
title: 体验：Structure 窗口、Go to Symbol 里的类型和 Kotlin 成员用 Android Studio 的图标
features: "Structure 窗口；Go to Symbol"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-kotlin-icons
pr: 445
claimed: 2026-12-09
files:
  - src/index/nav.rs
  - src/ui/navigate.rs
  - src/ui/project_view.rs
  - src/ui/structure_view.rs
  - src/ui/search_everywhere.rs
  - src/ui/workspace/navigation.rs
---

## 要做什么

Android Studio 的 Structure 窗口和 Go to Symbol / File Structure 弹窗里，图标来自元素自己的 `getIcon`（Kotlin 是 `KotlinIconProvider` 的 PSI 版）：Kotlin 类带 Kotlin 角标，`object`、抽象类、注解各有图标；属性按 `val` / `var` 分 FIELD_VAL / FIELD_VAR；函数分扩展、抽象、`suspend`。Junction 这几处只按符号种类画，类都是普通类图标、Kotlin 属性是 Java 的 Property 图标。索引里已经记了这些（`Symbol.detail`），只差画出来。

## 进度
