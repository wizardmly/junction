---
id: ux-commit-empty-selection
title: Commit 窗口没勾选文件时 Commit 按钮保持可点，点了提示 “Select files to commit”
features: [Commit 工具窗口]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-commit-empty-selection
pr: 418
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

- 2026-12-08：`CommitView::can_commit` 只看有没有未解决的冲突；新加 `has_changes()`（暂存模式看 Staged 组）和 `changes_error`，`commit()` 同时检查两项并设置 `changes_error` / `message_error`，`commit_error()` 按 IntelliJ 的三句文案返回提示，显示在原来 “Specify commit message” 的位置。勾选变化（`toggle`）、信息变化、勾 Amend 时清掉；刷新后有了要提交的文件也清掉。Ctrl+Enter / Ctrl+Alt+K 走同一条路径。Linux 实测：干净的仓库点 Commit 显示 “Select files to commit and specify commit message”，输入信息后提示消失，再点显示 “Select files to commit”。
