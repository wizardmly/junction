---
id: ux-tool-window-tabs
title: 工具窗口标题栏的内容标签统一样式
features: [Build 工具窗口的 Sync 标签页]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-tool-window-tabs
pr: 408
claimed: 2026-12-07
files: [src/ui/run_views.rs, src/ui/problems_view.rs]
---

## 要做什么

新 UI 的工具窗口标题栏是 “窗口名 + 内容标签”，选中的内容标签是圆角高亮（Terminal 的 Local、Problems 的 File / Project Errors 都是这样）。Build 窗口的 Sync / Build Output 用的是编辑器标签那样的蓝色下划线；Problems 的标题是 “Problems:”，带冒号（旧 UI 的写法），别的窗口都不带。

## 进度

- 2026-12-07：`BuildView::render_tabs` 的标签改成和 Problems 一样（高 24、圆角 4、选中 `palette.selection` 背景、悬停 `palette.hover`）；`ProblemsView` 标题去掉冒号。Linux 实测：Problems 和 Build 的标题栏样式一致。
