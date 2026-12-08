---
id: fix-welcome-run-widget
title: 关闭工程后欢迎页标题栏不显示运行控件
features: [File › Close Project]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-welcome-run-widget
pr: 415
claimed: 2026-12-07
files: [src/ui/workspace/chrome.rs]
---

## 要做什么

打开 Gradle 工程后 File › Close Project，回到欢迎页时标题栏还留着 Make、No Devices、app、Run / Debug、Sync 这些 AS 的运行控件（工程关了，点了也没用）。AS 的欢迎窗口没有这些。

## 进度

- 2026-12-07：原因是 `SyncService` 关工程后还留着上一个工程的构建，`render_title_bar` 只看 `has_builds()`。现在还要求有打开的工程或仓库（`project_root()` / `repository()`）。Linux 实测：nowinandroid 打开时有运行控件，Close Project 后没有，从欢迎页再打开又出现。
