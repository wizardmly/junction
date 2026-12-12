---
id: ux-extend-selection-caret
title: Extend / Shrink Selection 时光标留在原处（照 IntelliJ）
features: 编辑器 › 基本编辑操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extend-selection-caret
pr:
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/cursor.rs, vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 的 Ctrl+W / Ctrl+Shift+W 只改选区，光标留在原处（`SelectWordHandler` 调 `caret.setSelection(start, end)`，不动光标）；现在编辑器把光标放到选区末尾，选中一大块（整个方法、整个类）时视图还会滚到末尾。选区模型加上“选区里面的光标”，Extend / Shrink Selection 都把光标留在开始扩大时的位置，视图不滚。之后按 Shift+方向键照 IntelliJ 的 `getLeadSelectionOffset`：光标在选区中间时以选区开头为锚点。

## 进度
