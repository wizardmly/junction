---
id: ux-sticky-lines-settings
title: Sticky Lines 的设置和菜单（最大行数、按语言开关、右键菜单、gutter 开关）
features: 编辑器 › 显示
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-sticky-lines-settings
pr: 522
claimed: 2026-12-11
files: src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor/sticky_lines.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

接 ux-sticky-lines 剩下的部分，照 IntelliJ 的 `StickyLinesConfigurableUI` 和 `EditorStickyLinesSettings` 动作组：

- Settings › Editor › General › Sticky Lines：Maximum number of lines（1–20，默认 5）、Languages 下每种语言一个勾选框，没勾 “Show sticky lines while scrolling” 时这些置灰。
- 固定行右键菜单：Configure Sticky Lines…、Disable for <语言>、Disable。
- 行号 gutter 右键 › Appearance 里加 Show Sticky Lines。

## 进度

- 2026-12-11：做完。
  - `DiffSettings`：`sticky_lines_limit`（键 `diff_sticky_lines_limit`，夹在 1–20）、`sticky_lines_off`（键 `diff_sticky_lines_off`，逗号分隔的 `Lang::key`）。
  - 设置页：`SettingsView::sticky_lines_options`，最大行数输入框 `sticky_limit`（Apply 时解析），语言勾选框用 `Lang::ALL` 按名字排三列；总开关关掉时整块半透明、控件禁用；`Page::EditorGeneral` 的搜索词加了 Sticky Lines 相关文字（上一个 PR 漏了，搜 “sticky” 搜不到）。
  - `ui/file_editor/sticky_lines.rs`：上限读设置；所在语言被关掉时不算作用域；面板 `.context_menu` 三项；等宽字体从面板挪到每一行上，菜单才用界面字体。
  - `file_editor.rs`：`ToggleStickyLines` 动作和 gutter Appearance 菜单项；设置观察者在 `sticky_lines_off` 变化时也重算。
  - Xvfb：右键固定行出菜单，Disable for Kotlin 后固定行消失、设置里 Kotlin 变成未勾；设置里搜 “sticky” 跳到 Editor › General；重新勾上 Kotlin、最大行数改 2 后只固定两行。
