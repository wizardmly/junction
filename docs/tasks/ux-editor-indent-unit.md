---
id: ux-editor-indent-unit
title: 编辑器的缩进单位照 Code Style / 文件已有的缩进（不再固定 2 格）
features: docs/FEATURES.md 第 9 节 Code Style、第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-editor-indent-unit
pr:
claimed: 2026-12-11
files: src/ui/file_editor.rs, src/domain/code_style.rs, src/ui/status_bar.rs, docs/FEATURES.md
---

## 要做什么

编辑器从没调过 `set_tab_size`，Enter、Tab、Unindent on Backspace、补 `}` 都按 vendor 默认的 2 格缩进，而状态栏显示 “4 spaces”，AS 默认 4 格。照 IntelliJ 的 `CodeStyle.getIndentOptions(file)`：`.editorconfig` 的缩进优先；开着 “Detect and use existing file indents for editing” 时用文件已有的缩进（`IndentOptionsDetectorImpl`）；否则用 Code Style 里该语言的 Use tab character / Indent，其他语言用 IntelliJ 的默认。状态栏的缩进显示和实际用的一致；改了 Code Style 设置后已开的编辑器跟着变。

## 进度
