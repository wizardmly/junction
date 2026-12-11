---
id: ux-scroll-page-caret
title: 编辑器 Scroll Up/Down 与 Move Caret to Page Top/Bottom
features: 编辑器 › 光标与滚动
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-scroll-page-caret
pr:
claimed: 2026-12-11
files: vendor/gpui-base/src/input/base/movement.rs, src/ui/file_editor/scrolling.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

补上 IntelliJ 默认键位里编辑器的两组动作：

- Scroll Up / Scroll Down（Ctrl+↑ / Ctrl+↓，IntelliJ 的 `ScrollUpAction` / `ScrollDownAction`）：视图上下滚一行，光标不动。macOS 10.5+ 键位里没有快捷键（⌃↑/⌃↓ 是 Next / Previous Method）。
- Move Caret to Page Top / Bottom（Ctrl+PgUp / Ctrl+PgDn，加 Shift 带选区；macOS ⌘PgUp / ⌘PgDn，IntelliJ 的 `PageTopAction` / `PageBottomAction`）：光标移到视口里第一行 / 最后一行完整可见的行，保持列。

## 进度
