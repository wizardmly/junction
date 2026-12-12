---
id: ux-enter-after-continuation
title: 续行写完后按 Enter 退回语句开头的缩进（Java / Kotlin）
features: 编辑器 › 编辑器的缩进单位
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-after-continuation
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

上一轮（ux-enter-continuation-indent）让没写完的语句换行时加续行缩进，但语句在续行上写完后（`foo(a,` / `        b);`、
`int x = a +` / `        b;`、`if (a &&` / `        b) {`）按 Enter，新行还留在续行那一列（或在它上面再缩一级）。
IntelliJ 的格式化器让下一条语句回到语句开头那行的缩进，`{` 后的块体比语句开头多一级。空行按 End / Unindent on Backspace 同理。

## 进度
