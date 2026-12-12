---
id: ux-duplicate-folded-line
title: Duplicate Line 在折叠的代码上复制整个折叠区
features: 编辑器 › Duplicate Line or Selection
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-duplicate-folded-line
pr: 548
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `DuplicateAction.duplicateLinesRange` / `EditorUtil.calcSurroundingRange`：没有选区时 Ctrl+D 复制的“行”是
屏幕上的那一行，折叠起来的代码（`void f() {...}`）算在这一行里，整段一起复制，光标跟到副本上。现在只复制折叠起点那一行，
复制出来的代码不完整。

## 进度

- 2026-12-12：做完。vendor `InputState::visual_line_range(offset)`：从光标所在行开始，合进起止落在这几行上的收成占位符的折叠
  （`collapsed_fold_at`）的全部行，以及起点在这几行上、只藏中间几行的折叠藏起来的行，反复直到不再变；返回首行行首到末行行尾。
  `line_edit::duplicate_lines(text, sel, lines)`（`duplicate` 现在调用它）；`editing.rs` 的 `duplicate_line` 先给每个空选区算好
  屏幕行，再交给 `edit_each`（从后往前改，前面的偏移不变）。
  单元测试在 `duplicates`；Linux Xvfb 实测：Ctrl+- 折叠方法后 Ctrl+D，整个方法复制到下面。
  没做：Copy / Cut 没有选区时复制屏幕行（IntelliJ 同样按折叠整段复制）、自动换行时的屏幕行。
