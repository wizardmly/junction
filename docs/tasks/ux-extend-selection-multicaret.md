---
id: ux-extend-selection-multicaret
title: 多光标时 Extend / Shrink Selection 也把各光标留在原处
features: 编辑器 › 基本编辑操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extend-selection-multicaret
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, docs/FEATURES.md
---

## 要做什么

接 ux-extend-selection-caret。IntelliJ 的 `SelectWordHandler` 是 `ForEachCaret`，每个光标各自只改选区、不动光标。多光标时这里每个光标还落在选区末尾；改成各自留在开始扩大时的位置（扩大后合并成一个的选区取其中第一个光标）。

## 进度
