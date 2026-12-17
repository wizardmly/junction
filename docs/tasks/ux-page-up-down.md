---
id: ux-page-up-down
title: Page Up / Down 照 IntelliJ：视图翻一页、光标留在屏幕原位，加 Shift+PgUp / PgDn
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-page-up-down
pr: 638
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/movement.rs, vendor/gpui-base/src/input/base/state.rs, src/ui/keymap.rs]
---

## 要做什么

对照 IntelliJ 的 `PageUpAction` / `PageDownAction` / `PageUpWithSelectionAction` / `PageDownWithSelectionAction`（`EditorActionUtil.moveCaretPageUp/Down`）：

- IntelliJ 按 PgUp / PgDn 时先把视图滚一页（可见的整行数，对齐到行顶，不超过文本末尾），再把光标移同样的行数，所以光标留在屏幕上原来的位置。Junction 只移光标，视图跟着光标滚，光标落到视图的上下边缘。
- Shift+PgUp / Shift+PgDn（`EditorPageUpWithSelection` / `EditorPageDownWithSelection`）在 IntelliJ 里按页扩展选区，列选择模式下按页扩展块。Junction 没绑这两个键，按了什么也不做，Keymap 页里也没有。

## 进度

- 2026-12-17：做完。
  - `vendor/gpui-base/src/input/base/movement.rs`：`page_up` / `page_down` 和新增的 `select_page_up` / `select_page_down` 都走 `page(down, select)`（标了 `Junction:`）。先算视图放得下的整行数，把滚动位置加减这么多行、向下对齐到行顶，经 `update_scroll_offset` 夹在滚动范围里；然后不选择时 `move_vertical(±rows)`，选择时 `vertical_selection_target(±rows)`，列选择模式下 `grow_column_block(±rows, 0)`（改成 `pub(super)`）。
  - `vendor/gpui-base/src/input/base/state.rs`：新动作 `input::SelectPageUp` / `SelectPageDown`，绑 `shift-pageup` / `shift-pagedown`，只在多行输入里注册。组件库测试 `test_page_up_and_down_scroll_a_page_and_keep_the_caret_on_screen`。
  - `src/ui/keymap.rs`：Editor Actions 加 Page Up with Selection（`EditorPageUpWithSelection`）、Page Down with Selection（`EditorPageDownWithSelection`）。
  - 和 IntelliJ 的差别：IntelliJ 的 `calcVisualLineIncrement` 按像素算行数（考虑行内嵌块的高度），Junction 行高固定，直接用整行数。
  - 测过：`cargo test` 1096 通过，组件库测试 1353 通过（8 个失败和 master 一样），release 构建 11 个警告（和 master 一样），Linux Xvfb 实测 PgDn 和 Shift+PgDn。
