---
id: ux-extend-selection-caret
title: Extend / Shrink Selection 时光标留在原处（照 IntelliJ）
features: 编辑器 › 基本编辑操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extend-selection-caret
pr: 526
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/cursor.rs, vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 的 Ctrl+W / Ctrl+Shift+W 只改选区，光标留在原处（`SelectWordHandler` 调 `caret.setSelection(start, end)`，不动光标）；现在编辑器把光标放到选区末尾，选中一大块（整个方法、整个类）时视图还会滚到末尾。选区模型加上“选区里面的光标”，Extend / Shrink Selection 都把光标留在开始扩大时的位置，视图不滚。之后按 Shift+方向键照 IntelliJ 的 `getLeadSelectionOffset`：光标在选区中间时以选区开头为锚点。

## 进度
- 2026-12-12：做完。
  - vendor `CursorSelection` 加 `inner_caret: Option<(start, end, caret)>`：`cursor_offset()` 在选区还是 `(start, end)` 且光标在中间时返回它，选区一变（编辑、移动、Shift 扩展）自动失效，`place_at` 清掉。不用改其他几十处改 `start` / `end` 的地方。
  - vendor `InputBaseState::set_selected_range_with_caret(range, caret)`：光标在开头时设成反向选区，在中间时记 `inner_caret`，然后按光标滚动视图。
  - `editing.rs` 的 `restore_selection`：单个选区、记下的光标在选区内时用它（Extend 和 Shrink 都走这里）。
  - Shift+方向键沿用 `extend_selection` 的锚点逻辑：不反向时改 `end`，所以光标在中间时锚点是选区开头，和 IntelliJ 的 `getLeadSelectionOffset` 一致。←/→ 有选区时跳到选区两端，同 IntelliJ。
  - 测试：vendor 不是 workspace 成员，`cargo test -p gpui-base` 跑不了，所以没加 vendor 单元测试；Linux Xvfb 实测 Java 文件 `println` 里按 Ctrl+W 六次、Ctrl+Shift+W 一次，光标处的用处高亮一直在 `println` 上，再按 Shift+→ 选中从语句开头到光标后一个字符。
  - 剩下：多光标时仍落在各选区末尾。
