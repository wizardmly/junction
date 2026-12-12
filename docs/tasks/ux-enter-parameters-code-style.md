---
id: ux-enter-parameters-code-style
title: 声明参数换行的对齐照 Code Style 的 Align when multiline，Kotlin 默认也对齐
features: 编辑器 › 编辑器的缩进单位
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-parameters-code-style
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs, src/domain/code_style.rs
---

## 要做什么

#536 让 Enter 后的声明参数 Java 对齐、Kotlin 缩一级，是写死的。查 IntelliJ 源码：Kotlin 官方风格
（`KotlinOfficialStyleGuide`）没改 ALIGN_MULTILINE_PARAMETERS，`CommonCodeStyleSettings` 默认开，
`KotlinCommonBlock` 对 VALUE_PARAMETER_LIST 照它对齐，所以 Kotlin 默认也对齐到第一个参数。
改成照 Code Style › Wrapping and Braces 的设置：Java 的 Method declaration parameters / Record components
› Align when multiline，Kotlin 的 Function declaration parameters › Align when multiline；关掉时 Java 用续行缩进，
Kotlin 用普通缩进（开了 Use continuation indent 时用续行缩进）。

## 进度
