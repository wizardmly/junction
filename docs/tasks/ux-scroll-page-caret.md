---
id: ux-scroll-page-caret
title: 编辑器 Scroll Up/Down 与 Move Caret to Page Top/Bottom
features: 编辑器 › 光标与滚动
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-scroll-page-caret
pr: 519
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/movement.rs, src/ui/file_editor/scrolling.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

补上 IntelliJ 默认键位里编辑器的两组动作：

- Scroll Up / Scroll Down（Ctrl+↑ / Ctrl+↓，IntelliJ 的 `ScrollUpAction` / `ScrollDownAction`）：视图上下滚一行，光标不动。macOS 10.5+ 键位里没有快捷键（⌃↑/⌃↓ 是 Next / Previous Method）。
- Move Caret to Page Top / Bottom（Ctrl+PgUp / Ctrl+PgDn，加 Shift 带选区；macOS ⌘PgUp / ⌘PgDn，IntelliJ 的 `PageTopAction` / `PageBottomAction`）：光标移到视口里第一行 / 最后一行完整可见的行，保持列。

## 进度

- 2026-12-11：做完。
  - 组件库 `vendor/gpui-base/src/input/base/movement.rs`：`scroll_by_lines(lines, cx)` 只改滚动偏移（有待生效的 `deferred_scroll_offset` 时在它上面加），光标不动；`move_caret_to_page_edge(bottom, select, window, cx)` 用 `fully_visible_display_rows()` 算视口里完整可见的第一 / 最后一个显示行（不到 1% 行高的切边算完整），每个光标按显示行差走 `vertical_target`，保持 `column_anchor`；光标所在行不在布局里又没有记住的 x 时（`page_edge_target`）按缓冲区列落点。`select_all_cursors_to_with_affinity` 改成 `pub(super)`。
  - Junction：`ui/file_editor/scrolling.rs`（动作 `ScrollUp` / `ScrollDown` / `PageTop` / `PageBottom` / `PageTopWithSelection` / `PageBottomWithSelection` 和键位，macOS 不绑 Scroll Up/Down），`file_editor.rs` 里注册；keymap.rs 加 6 条 Editor Actions（Find Action 自动列出）。
  - 测试：组件库 `test_scroll_lines_and_move_caret_to_page_edges`（滚半行后 Page Top 落到第 51 行而不是被切的第 50 行，列不变；Page Bottom with Selection 选到最后一个完整行）。
  - Xvfb：300 行的 Kotlin 文件，Ctrl+↓ 三次视图从第 4 行开始、光标仍在第 1 行；Ctrl+PgDn 光标到 29:24（第 30 行被下边缘切掉，跳过），Ctrl+Shift+PgUp 选到 4:24。
