---
id: ux-extend-selection-multicaret
title: 多光标时 Extend / Shrink Selection 也把各光标留在原处
features: 编辑器 › 基本编辑操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extend-selection-multicaret
pr: 527
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/editing.rs, docs/FEATURES.md
---

## 要做什么

接 ux-extend-selection-caret。IntelliJ 的 `SelectWordHandler` 是 `ForEachCaret`，每个光标各自只改选区、不动光标。多光标时这里每个光标还落在选区末尾；改成各自留在开始扩大时的位置（扩大后合并成一个的选区取其中第一个光标）。

## 进度
- 2026-12-12：做完。
  - vendor `InputBaseState::selections_with_carets()`（每个选区和它的光标）和 `set_selection_ranges_with_carets()`（照 `set_selection_ranges`，每个选区按给的光标设反向或 `inner_caret`，视图跟着第一个光标）。重叠的选区合并后范围变了，`inner_caret` 自动失效，光标落在合并后的末尾。
  - `editing.rs`：开始扩大时用 `selections_with_carets` 记下每个选区自己的光标；`restore_selection` 给每个范围找落在里面的记下的光标，单个选区仍走 `set_selected_range_with_caret`。
  - Linux Xvfb 实测：Find Action 里的 Clone Caret Below 加出第二个光标，Ctrl+W 三次后 Shift+→ 两处都从选区开头选到光标后一个字符。
