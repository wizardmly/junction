---
id: ux-indent-status-popup
title: 状态栏缩进组件的弹出菜单（Indents Detection）
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-indent-status-popup
pr:
claimed: 2026-12-11
files: src/ui/status_bar.rs, src/ui/file_editor.rs, src/domain/code_style.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `CodeStyleStatusBarWidget` / `DetectableIndentOptionsProvider.MyUIContributor`：状态栏的 “4 spaces” 点开弹出菜单。缩进是检测出来的（和设置不同）时标题 “Indents Detection”，有 “Indent New Lines with 4 Spaces”（这个文件不用检测结果）、“Reindent File with 4 Spaces”；放弃过检测结果时有 “Indent New Lines with 2 spaces  detected” 恢复；都有 “Configure Indents for Kotlin…”；检测在用时有 “Disable Indents Detection”，关着时有 “Enable Indents Detection”。没检测出不同时标题 “Kotlin Code Style”。悬停提示 “Indent: 2 spaces  Detected”。

## 进度
