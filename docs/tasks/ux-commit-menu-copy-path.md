---
id: ux-commit-menu-copy-path
title: Commit 窗口变更树右键菜单补上 Copy Path/Reference…
features: [Commit 工具窗口]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-commit-menu-copy-path
pr: 417
claimed: 2026-12-08
files: [src/ui/commit_view/menu.rs]
---

## 要做什么

IntelliJ 的 `ChangesViewPopupMenu`（platform/vcs-impl/resources/META-INF/VcsActions.xml）在 Jump to Source 后面是 `CopyReferencePopupGroup`，也就是 Copy Path/Reference…。这里 Commit 窗口变更树的右键菜单没有这一项，Project 视图和编辑器标签的右键菜单都有。

## 进度

- 2026-12-08：`commit_view/menu.rs` 在 Jump to Source 后面加 Copy Path/Reference…，调用 `copy_path::open_for`，传入当前右键作用的所有文件（选中目录或 changelist 节点时是其下的文件），面板在鼠标位置弹出。没选中文件时禁用。Linux 实测：右键 settings.gradle.kts → Copy Path/Reference… 弹出 Absolute Path、File Name、Path from Content Root、Path From Repository Root、GitHub Repository URL。
