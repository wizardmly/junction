---
id: ux-enter-parameters-code-style
title: 声明参数换行的对齐照 Code Style 的 Align when multiline，Kotlin 默认也对齐
features: 编辑器 › 编辑器的缩进单位
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-parameters-code-style
pr: 538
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

- 2026-12-12：`CodeStyle::parameter_layout(path, used)` 返回（参数对齐、记录组件对齐、不对齐时加的缩进），Java 取 `align_params` / `align_records` 和续行缩进，Kotlin 取 `align_params` 和普通缩进（`kotlin_cont[0]` 开时续行缩进）；单元测试 `declaration_parameters_follow_align_when_multiline`。vendor `state.rs` 的 `set_align_parameters` 换成 `set_parameter_layout(align, align_records, unaligned)`，`record` 声明用记录组件那一项，不对齐时加 `parameter_indent`。`file_editor.rs` 的 `apply_indent` 按文件设置。Linux Xvfb 实测（默认设置）：Kotlin `fun foo(a: Int,` Enter 到 12 列、Java `record R(int a,` 到 13 列、`void g(int a,` 到 11 列。关掉 Align when multiline 的情况只有单元测试。
