---
id: ux-kotlin-data-class-val
title: Kotlin data / inline / value class 的构造参数输入 , 或 ) 时自动加 val
features: "49. 编辑器基础操作"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-data-class-val
pr: 594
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

- 2026-12-16：做完。
  - vendor/gpui-base/src/input/base/state.rs：模块级 `kotlin_val_insert_offset(光标前的文字)`：找最后一个 `data|inline|value class 名字<…> [修饰符] [constructor](`，从 `(` 往后扫（跳过注释和字符串，`->` 里的 `>` 不算），列表在光标前已经关上就不管；取最后一个顶层逗号之后的参数，跳过注解和修饰符，有 `val`/`var`、没有 `:`、`:` 后面是空的、尖括号不配对时返回 `None`，否则返回参数名的位置。
  - `kotlin_val_target(typed)` 在输入前算好位置（`)` 可能只是跳过已有的 `)`），输入后（跳过的分支和普通插入的分支都有）用 `insert_kotlin_val()` 插入 `val ` 并把光标右移 4。开关 `set_kotlin_data_class_val()`，字段 `kotlin_data_class_val` 默认开。
  - 设置：`DiffSettings::kotlin_data_class_val`（键 `diff_kotlin_data_class_val`，默认 true），Smart Keys 页末尾加 Kotlin 一节和复选框，`apply_smart_keys()` 里传给编辑器。
  - 测试 `test_kotlin_data_class_parameter_gets_val`；IntelliJ `TypedHandlerTest` probe 76 → 85（15 个 testValInserter 全一致）。Xvfb 实测见 FEATURES。
