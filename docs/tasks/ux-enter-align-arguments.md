---
id: ux-enter-align-arguments
title: Java 调用实参开了 Align when multiline 时 Enter 对齐到第一个实参
features: 编辑器 › 编辑器的缩进单位
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-align-arguments
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs, src/domain/code_style.rs
---

## 要做什么

Code Style › Java › Wrapping and Braces › Method call arguments › Align when multiline
（ALIGN_MULTILINE_PARAMETERS_IN_CALLS，默认关）打开后，IntelliJ 在 `foo(a,` 后按 Enter 把新行对齐到第一个实参 `a`。
Reformat 已经照这一项，编辑时的 Enter 还一律加续行缩进。

## 进度
