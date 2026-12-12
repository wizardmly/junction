---
id: ux-enter-align-parameters
title: 声明的参数换行时 Java 对齐到第一个参数、Kotlin 缩一级
features: 编辑器 › 编辑器的缩进单位
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-align-parameters
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs
---

## 要做什么

`void g(int a,` 后按 Enter，IntelliJ Java 的 ALIGN_MULTILINE_PARAMETERS（默认开）让新行对齐到第一个参数 `int`；
Kotlin 官方代码风格不对齐、也不用续行缩进，新行比声明多一级。Junction 现在新行和声明同一缩进。

## 进度
