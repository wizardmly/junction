---
id: ux-commit-menu-copy-path
title: Commit 窗口变更树右键菜单补上 Copy Path/Reference…
features: [Commit 工具窗口]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-commit-menu-copy-path
pr:
claimed: 2026-12-08
files: [src/ui/commit_view/menu.rs]
---

## 要做什么

IntelliJ 的 `ChangesViewPopupMenu`（platform/vcs-impl/resources/META-INF/VcsActions.xml）在 Jump to Source 后面是 `CopyReferencePopupGroup`，也就是 Copy Path/Reference…。这里 Commit 窗口变更树的右键菜单没有这一项，Project 视图和编辑器标签的右键菜单都有。

## 进度
