---
id: ux-sticky-lines-settings
title: Sticky Lines 的设置和菜单（最大行数、按语言开关、右键菜单、gutter 开关）
features: 编辑器 › 显示
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-sticky-lines-settings
pr:
claimed: 2026-12-11
files: src/settings.rs, src/ui/settings_dialog.rs, src/ui/file_editor/sticky_lines.rs, src/ui/file_editor.rs, docs/FEATURES.md
---

## 要做什么

接 ux-sticky-lines 剩下的部分，照 IntelliJ 的 `StickyLinesConfigurableUI` 和 `EditorStickyLinesSettings` 动作组：

- Settings › Editor › General › Sticky Lines：Maximum number of lines（1–20，默认 5）、Languages 下每种语言一个勾选框，没勾 “Show sticky lines while scrolling” 时这些置灰。
- 固定行右键菜单：Configure Sticky Lines…、Disable for <语言>、Disable。
- 行号 gutter 右键 › Appearance 里加 Show Sticky Lines。

## 进度
