---
id: ux-enter-continuation-indent
title: Java / Kotlin 里语句没写完时按 Enter 用续行缩进（Code Style 的 Continuation indent）
features: 编辑器 › 编辑器的缩进单位
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-continuation-indent
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/domain/code_style.rs, src/ui/file_editor.rs
---

## 要做什么

IntelliJ 的 Java / Kotlin 格式化器在语句没写完的行后按 Enter，新行加续行缩进（Java 8、Kotlin 4，Code Style 里可改）：
`foo(1,|`、`int x =|`、`a &&|`、`cond ?|`、`"a" +|`、`record R(|`（`JavaEnterActionTest` 的 `testInsideParameterList`、`testEnterBeforeAnnotationOfRecordComponent` 等，
`ALIGN_MULTILINE_*` 默认关）。Junction 现在这些地方新行和上一行同一缩进（`(` 结尾时多一级 4 格）。

## 进度
