---
id: ux-settings-editor-general
title: Settings › Editor › General 的子页和 IntelliJ 一致
features: [Settings 对话框结构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-settings-editor-general
pr: 411
claimed: 2026-12-07
files: [src/ui/settings_dialog.rs]
---

## 要做什么

IntelliJ / AS 的 Settings 里，Editor › General 下面还有一级：Appearance、Auto Import、Code Folding、Console、Editor Tabs、Gutter Icons 等。这里 Auto Import、Code Folding、Gutter Icons、Editor Tabs 和 General 平级；行号、空白、缩进线（IntelliJ 在 General › Appearance）和控制台缓冲区（IntelliJ 在 General › Console）都堆在 General 页里。

## 进度

- 2026-12-07：`Page` 加 `EditorAppearance`、`Console` 和 `Page::parent()`（General 的子页返回 `EditorGeneral`）；`TREE` 里 Editor 的顺序改成 General、它的子页（按字母序）、Code Editing、Font、Code Style、Live Templates、Intentions；子页缩进 32，面包屑是 “Editor › General › Console”。搜索只命中子页时 General 也显示（灰色、不能点）。`editor_general` 拆成 `editor_general`（Soft Wraps、Highlight on Caret Movement）、`editor_appearance`、`console_page`，各页的搜索关键词也跟着拆。Linux 实测：树的层级、搜 “buffer” 显示 Editor › General › Console 并高亮那一项、General 和 Appearance 页内容正确。
