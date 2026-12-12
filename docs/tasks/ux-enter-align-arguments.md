---
id: ux-enter-align-arguments
title: Java 调用实参开了 Align when multiline 时 Enter 对齐到第一个实参
features: 编辑器 › 编辑器的缩进单位
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-align-arguments
pr: 540
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs, src/domain/code_style.rs
---

## 要做什么

Code Style › Java › Wrapping and Braces › Method call arguments › Align when multiline
（ALIGN_MULTILINE_PARAMETERS_IN_CALLS，默认关）打开后，IntelliJ 在 `foo(a,` 后按 Enter 把新行对齐到第一个实参 `a`。
Reformat 已经照这一项，编辑时的 Enter 还一律加续行缩进。

## 进度

- 2026-12-12：`CodeStyle::align_call_arguments(path)`（只有 Java，取 `align_args`），单元测试 `java_call_arguments_follow_align_when_multiline`。vendor `state.rs` 加 `align_arguments` 和 `set_align_arguments`，`parameter_column(line, calls)` 开着时调用的实参也算，返回是不是声明；实参总是对齐（只在开着时才认）。`file_editor.rs` 的 `apply_indent` 设置。Linux Xvfb 实测：settings.conf 打开 align_args 后 `int x = foo(a,` Enter 到 20 列（`a` 下面），默认设置下到 16 列（续行缩进）；`void g(int a,` 两种设置都对齐到 15 列。
