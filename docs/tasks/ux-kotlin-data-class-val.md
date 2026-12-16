---
id: ux-kotlin-data-class-val
title: Kotlin data / inline / value class 的构造参数输入 , 或 ) 时自动加 val
features: "49. 编辑器基础操作"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-data-class-val
pr:
claimed: 2026-12-16
files:
  - vendor/gpui-base/src/input/base/state.rs
  - src/settings.rs
  - src/ui/settings_dialog.rs
  - src/ui/file_editor.rs
  - docs/FEATURES.md
---

## 要做什么

照 IntelliJ Kotlin 插件的 `KotlinTypedHandlerHelper.dataClassValParameterInsert`：在 data class / inline class / value class 的主构造函数参数列表里，写完一个带类型的参数（`x: Int`、`x: A<B>`、`x: Int = 2`）后输入 `,` 或 `)`，参数前面自动加上 `val`（已经有 `val` / `var`、没写类型、类型没写完时不加）。

Settings › Editor › General › Smart Keys 里加 Kotlin 的 “Auto-add val keyword to data/inline class constructor parameters”（默认开，和 IntelliJ 一样）。

## 进度
