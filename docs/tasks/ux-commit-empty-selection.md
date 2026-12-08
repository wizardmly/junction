---
id: ux-commit-empty-selection
title: Commit 窗口没勾选文件时 Commit 按钮保持可点，点了提示 “Select files to commit”
features: [Commit 工具窗口]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-commit-empty-selection
pr:
claimed: 2026-12-08
files: [src/ui/commit_view.rs]
---

## 要做什么

IntelliJ 的非模态提交里 Commit / Commit and Push… 按钮只在提交进行中（或 Amend 正在加载）时禁用（`NonModalCommitWorkflowHandler.isReady()`）。没勾选文件或没写提交信息时照样能点，点了之后在提交信息下方显示错误（`CommitProgressPanel.buildErrorText()`）：

- 都没有：“Select files to commit and specify commit message”
- 没勾选文件：“Select files to commit”
- 没写信息：“Specify commit message”

改提交信息或改勾选时清掉（`clearError()`）。这里没勾选文件时两个按钮是灰的，看不出为什么不能点；只做了 “Specify commit message”。

## 进度
