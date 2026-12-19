---
id: ux-enter-blank-line-indent
title: 空行上按 Enter 时新行缩进到所在位置
features: 编辑器 / Enter 缩进
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-blank-line-indent
pr: 687
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

在类成员之间的空行上按 Enter，新行的缩进照抄空行（0 格），光标停在第 0 列；IntelliJ 的 EnterHandler 问格式化器，
新行缩进到它所在的位置（类成员之间缩进一级）。在 nowinandroid 的 ForYouViewModel.kt 第 89 行试出来的。

## 进度

### 2026-12-19

- 认领。
- `InputBaseState::indent_of_next_line_at`：Smart indent 开着、光标所在整行都是空白、在代码里时，新行用 `proper_indent(row, "")`
  （End on blank line、Start New Line Before、Unindent on Backspace 共用的“这行该在的缩进”），多光标 Enter 也走这里。
- 单测 `test_enter_on_a_blank_line_indents_where_the_line_belongs`（成员之间、`{` 后、嵌套块 `}` 后、带空格的空行、顶层）；
  `parse_cursor_spec` 会丢掉空行，这个测试自己比文本和光标。
- 测过：组件库 1368 个全过，`cargo test --release` 1138 通过，release 构建 12 个警告（和 master 一样）；Linux Xvfb：nowinandroid
  ForYouViewModel.kt 第 89 行空行回车后新行缩进 4 格（以前 0 格）。
- 同一轮在 nowinandroid 里试过 Ctrl+W、Quick Definition、补全，没发现别的问题；库类型（`Flow<UserData>`）的成员补全、库函数的
  Quick Documentation 要库索引，不在这次范围。
