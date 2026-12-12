---
id: ux-keymap-mouse-shortcuts
title: Keymap 的鼠标快捷键
features: [Keymap 页]
status: open
owner:
branch:
pr:
claimed:
files: [src/domain/keymap.rs, src/ui/keymap.rs, src/ui/keymap_page.rs]
---

## 要做什么

对照 IntelliJ 的 MouseShortcutDialog 和 keymap XML，解析、显示及编辑 <mouse-shortcut>，核对 Ctrl+Click 跳转和平台差异。

## 进度

- 2026-12-13：从 [ux-keymap-mouse-abbrev-quicklists](ux-keymap-mouse-abbrev-quicklists.md) 拆出，PR #563 完成动作缩写。
