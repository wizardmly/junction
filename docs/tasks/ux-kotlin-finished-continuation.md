---
id: ux-kotlin-finished-continuation
title: Kotlin 语句在续行上写完后 Enter 回到语句开头的缩进
features: 编辑器 › 编辑器的缩进单位
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-finished-continuation
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Java 语句以 `;` 结尾，在续行上写完（`int y = a +` / `        b;`）后按 Enter 已经回到语句开头那行的缩进。
Kotlin 语句不写 `;`：`val y = a +` / `    b`、`val x = list` / `    .filter { it > 0 }` 后按 Enter，
IntelliJ 回到 `val` 那行的缩进，Junction 还留在续行的缩进。

## 进度
