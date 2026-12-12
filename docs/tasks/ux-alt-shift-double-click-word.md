---
id: ux-alt-shift-double-click-word
title: Alt+Shift+双击 / 三击给新加的光标选中单词 / 整行，其他光标不动（IntelliJ 的 EditorImpl）
features: 编辑器 › 多光标
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-alt-shift-double-click-word
pr: 530
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-base/src/input/base/selection.rs
---

## 要做什么

IntelliJ 里 Alt+Shift+单击加一个光标；接着双击（Alt+Shift 不松）给这个新光标选中所在的单词，三击选中整行，
原来的其他光标都留着（`EditorImpl` 的 `myLastPressCreatedCaret`）；单击删掉了光标时，后面的双击什么也不做。
Junction 现在 Alt+Shift+双击走普通双击，把其他光标全丢了，只剩一个选中的单词。

## 进度

- 2026-12-12：做完。vendor `state.rs`：新字段 `last_press_created_caret`（单击时清掉，Alt+Shift+单击加了光标时置位）；`on_mouse_down` 在普通双击 / 三击之前先看 Alt+Shift，走新函数 `select_at_new_caret`：加了光标时只改当前（新）光标的选区为单词（`selection::word_range`，之后拖动按单词扩）/ 整行（`selection::line_range`），再 `merge_overlapping`；删了光标时什么都不做。`selection.rs` 把 `TextSelector` 的两个函数开放给 state。
- Linux Xvfb 实测（实测前 `xdotool windowfocus`）：`out` 里一个光标，Alt+Shift+双击 `beta` → `beta` 选中、`out` 的光标还在，输入 `Z` 两处都改；再 Alt+Shift+三击 `gamma` 那行 → 整行选中、前两个光标还在。
