---
id: ux-build-window-title
title: Build 工具窗口标题栏补上 “Build” 标题
features: [Build 工具窗口的 Sync 标签页]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-build-window-title
pr: 405
claimed: 2026-12-07
files: [src/ui/run_views.rs]
---

## 要做什么

AS 新 UI 的工具窗口标题栏都是 “窗口名 + 内容标签”（Build 窗口：Build  Sync  Build Output）。我们的 Logcat、Run 都有标题，Build 窗口只有 Sync / Build Output 两个标签，没有 “Build”。

## 进度

- 2026-12-07：`BuildView::render_tabs` 在两个标签前加了 “Build”，样式和 Logcat 的标题一样（text_sm、SEMIBOLD、px_1）。Linux 实测：标题栏显示 “Build  Sync  Build Output”。
