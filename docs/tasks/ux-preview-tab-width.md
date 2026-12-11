---
id: ux-preview-tab-width
title: 预览类编辑器的 Tab 宽度和缩进照文件 / Code Style（不再是 2 列）
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-preview-tab-width
pr:
claimed: 2026-12-11
files: src/ui/file_editor.rs, src/ui/file_editor/quick_definition.rs, src/ui/find_popup.rs, src/ui/search_everywhere.rs, src/ui/find_view.rs, src/ui/apk_analyzer.rs, docs/FEATURES.md
---

## 要做什么

Quick Definition、Find in Files 和 Search Everywhere 的预览、Find 工具窗口的预览、APK Analyzer 的文本预览都用 vendor 默认的 TabSize（2），用 Tab 缩进的文件在这些地方按 2 列显示，和编辑器（上一轮改成照文件 / Code Style）不一致，IntelliJ 都是 4。改成和编辑器一样取缩进。

## 进度
