---
id: ux-branches-popup-shortcuts
title: 分支弹窗的顶部动作显示快捷键
features: [VCS 分支组件]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-branches-popup-shortcuts
pr: 412
claimed: 2026-12-07
files: [src/ui/branches_popup.rs]
---

## 要做什么

AS 的分支弹窗里，Update Project…、Commit…、Push… 右边显示快捷键（Ctrl+T、Ctrl+K、Ctrl+Shift+K），这里没有。

## 进度

- 2026-12-07：`BranchesPopup::render` 里按 `bp-update` / `bp-commit` / `bp-push` 从键位表查 `UpdateProject`、`CommitChanges`、`PushChanges` 的绑定（取最后一个，和 Find Action 一样用 `Kbd::format`），`top_action` 把标签放进 `flex_1`，快捷键灰色靠右。改了键位后跟着变。Linux 实测：显示 Ctrl+T、Ctrl+K、Ctrl+Shift+K。
