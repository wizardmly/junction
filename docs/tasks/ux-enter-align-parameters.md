---
id: ux-enter-align-parameters
title: 声明的参数换行时 Java 对齐到第一个参数、Kotlin 缩一级
features: 编辑器 › 编辑器的缩进单位
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-align-parameters
pr: 536
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor.rs
---

## 要做什么

`void g(int a,` 后按 Enter，IntelliJ Java 的 ALIGN_MULTILINE_PARAMETERS（默认开）让新行对齐到第一个参数 `int`；
Kotlin 官方代码风格不对齐、也不用续行缩进，新行比声明多一级。Junction 现在新行和声明同一缩进。

## 进度

- 2026-12-12：vendor `state.rs` 加 `parameter_column`（行尾 `,`、`declares` 认出是声明、最后一个没闭合的 `(` 后第一个非空字符的位置）和 `align_parameters` 开关；`indent_of_next_line_at` 在续行判断前先看它：开着时新行补到那一列（前导缩进保留，后面用空格），关着时多一级。`file_editor.rs` 的 `apply_indent` 对 `.java` 打开。顺带修了多行方法头 / 条件后的 `{`：`brace_on_enter` 补 `}` 和 `{|}` 拆开时，缩进按 `finished_statement_indent` 找到的语句开头那行，以前按 `{` 所在的续行，方法体缩到 15 列。Linux Xvfb 实测：`void g(int a,` Enter 到 11 列，`int b) {` Enter 方法体 8、`}` 4；`if (a &&` / `b) {` 块体 12、`}` 8；Kotlin `fun foo(a: Int,` Enter 到 8。
- 没做：调用实参的对齐（ALIGN_MULTILINE_PARAMETERS_IN_CALLS 默认关，不用做）；设置页上的 Align when multiline 勾选框。
