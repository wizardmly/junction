---
id: ux-structure-object-function-icons
title: 体验：Kotlin `object` / companion object 里的函数用 Function 图标
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）
status: done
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

- 2026-12-10：做完。`index/symbols.rs`：`in_kotlin_object` 往上找最近的命名声明（`object_declaration` / `companion_object` 为真，`class_declaration`、`enum_entry`、函数、属性、对象表达式为假），Kotlin 函数的 detail 多一个 `in-object`；测试 `kotlin_functions_in_objects_are_marked`。`navigate::kotlin_member_icon`：扩展函数之后、抽象 / suspend 方法之前，`in-object` 的 Method 画成 FUNCTION / SUSPEND_FUNCTION。detail 变了，项目索引和库索引的 `CACHE_VERSION` 各加一，旧缓存会重建。图标共用 `match_icon`，Structure 工具窗口、File Structure、Search Everywhere 的 Symbols 一起变。Linux 实测（Xvfb，nowinandroid 的 DaosModule.kt：`internal object DaosModule` 里的 providesTopicsDao 等都是 Function 图标）。
