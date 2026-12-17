---
id: ux-scroll-to-center
title: Scroll to Center（Ctrl+M，macOS ⌃L）照 IntelliJ
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-scroll-to-center
pr: 637
claimed: 2026-12-17
files: [src/ui/file_editor/scrolling.rs, src/ui/file_editor.rs, src/ui/keymap.rs, vendor/gpui-base/src/input/base/movement.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Scroll to Center（`EditorScrollToCenter`，默认 keymap Ctrl+M，macOS ⌃L）把视图滚到光标所在行，光标不动。Junction 没有这个动作：Ctrl+M 在编辑器里什么也不做，Keymap 页和 Find Action 里也找不到。

照 IntelliJ 的 `ScrollToCenterAction` 和 `ScrollPositionCalculatorImpl.getVerticalOffset` 的 `ScrollType.CENTER`：光标行放到视图从上往下三分之一处（IntelliJ 历史上的“中心”）；视图太矮、放不下滚动边距那几行时放到正中；不超过文本的滚动范围。

## 进度

- 2026-12-17：做完。
  - `vendor/gpui-base/src/input/base/movement.rs` `scroll_caret_to_center`（标了 `Junction:`）：主光标所在的显示行 y 减去视图高度的三分之一；要是这样光标上方留不下 `cursor_surrounding_lines`（没设时按 IntelliJ 默认的 1 行）就用 `y - (视图高 - 行高) / 2`；经 `update_scroll_offset` 夹在滚动范围里。组件库测试 `test_scroll_caret_to_center_puts_its_row_a_third_down`。
  - `src/ui/file_editor/scrolling.rs`：`file_editor::ScrollToCenter`，Ctrl+M（macOS ⌃L），`FileEditor::scroll_to_center`；`src/ui/file_editor.rs` 注册；`src/ui/keymap.rs` 加 Scroll to Center 条目（`EditorScrollToCenter`）。
  - 没改：Ctrl+G、Ctrl+B 这类跳转（`FileEditor::go_to` / `center_line`）现在是目标不在视图里时滚到正中。IntelliJ 的 `OpenFileDescriptor` 用的也是 `ScrollType.CENTER`（三分之一处），要对齐的话可以另开任务。
  - 测过：`cargo test` 1096 通过，组件库测试 1352 通过（8 个失败和 master 一样），release 构建 11 个警告（和 master 一样），Linux Xvfb 实测 Ctrl+M。macOS 的 ⌃L 没有真机验证。
