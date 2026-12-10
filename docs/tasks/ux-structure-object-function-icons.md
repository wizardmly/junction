---
id: ux-structure-object-function-icons
title: 体验：Kotlin `object` / companion object 里的函数用 Function 图标
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-object-function-icons
pr: 467
claimed: 2026-12-10
files: src/index/symbols.rs, src/ui/navigate.rs
---

## 要做什么

IntelliJ 的 `KotlinIconProvider.getBaseIcon`（PSI 版）里，函数的外层命名声明（`getStrictParentOfType<KtNamedDeclaration>()`）是 `KtClass`（类、接口、枚举、枚举项）时才画成方法（Method / 抽象方法 / SUSPEND_METHOD），在 `object`、`companion object` 里的画成 Function / SUSPEND_FUNCTION。Junction 现在 `object` 里的函数也画成方法（FEATURES 的 Structure 工具窗口一节记着没做）。

- 索引给 Kotlin 函数的 detail 加一个 `in-object` 标记（外层命名声明是 object / companion object）；
- `navigate::kotlin_member_icon` 照 IntelliJ 的顺序：扩展优先，然后 `in-object` 的按顶层函数画。

## 进度
