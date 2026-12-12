---
id: ux-duplicate-folded-line
title: Duplicate Line 在折叠的代码上复制整个折叠区
features: 编辑器 › Duplicate Line or Selection
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-duplicate-folded-line
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `DuplicateAction.duplicateLinesRange` / `EditorUtil.calcSurroundingRange`：没有选区时 Ctrl+D 复制的“行”是
屏幕上的那一行，折叠起来的代码（`void f() {...}`）算在这一行里，整段一起复制，光标跟到副本上。现在只复制折叠起点那一行，
复制出来的代码不完整。

## 进度
