---
id: ux-nav-history
title: Back / Forward 照 IntelliJ 记录导航历史（切标签、点击、鼠标侧键）
features: 第 11 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-nav-history
pr:
claimed: 2026-12-26
files: src/domain/navigation_history.rs, src/ui/workspace/, src/ui/file_editor.rs
---

## 要做什么

对照 IntelliJ 的 `WorkspaceDocumentHistory`：切换文件 / 标签、编辑器里点击、各种跳转都记进 Back；相距不到 4 行的位置合并；最多 150 个；鼠标侧键 = Back / Forward。

## 进度
