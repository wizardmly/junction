---
id: completion-popup-keys
title: 补全弹窗里的 Backspace、左右键、PageUp / PageDown 照 IntelliJ
features: 编辑器代码分析
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-popup-keys
pr: 833
claimed: 2026-12-28
files: vendor/gpui-base/src/input, vendor/gpui-component/src/input/popovers/completion_menu.rs
---

## 要做什么

补全弹窗开着时，现在按 Backspace 或左右键弹窗直接关掉，PageUp / PageDown 翻的是编辑器。IntelliJ（`LookupActionHandler`、`BackspaceHandler`）里前三个缩短或延长前缀、弹窗留着，翻页键在列表里移动选中项。

## 进度

- 2026-12-28：完成。
  - `InputBaseState` 的 `backspace` / `left` / `right` 先问 `completion_passes`，移动后调 `refilter_completion`（编辑器里是 `refilter_completion_after`，按光标处的单词重新请求）。
  - `page_up` / `page_down` 先交给弹窗；`CompletionMenu::on_action_page` 照 `ScrollingUtil.movePageDown`。
