---
id: ux-multicaret-surround-typing
title: 多光标 / 列选择时输入引号或括号把每个选区各自包起来
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-multicaret-surround-typing
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

“选中文字后输入引号或括号把它包起来”（Smart Keys 的 Surround selection on typing quote or brace）现在只在单个选区时生效，多光标或列选择模式下输入 `"`、`(` 等会把每个选区都替换掉。IntelliJ 的 `SelectionQuotingTypedHandler` 是按光标逐个执行的：每个有选区的光标各自包起来，没有选区的光标照常输入。

## 进度
