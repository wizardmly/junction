---
id: ux-status-bar-branch
title: 状态栏去掉 Git 分支组件（和新 UI 默认一致）
features: [状态栏]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-status-bar-branch
pr: 416
claimed: 2026-12-07
files: [src/ui/workspace/chrome.rs]
---

## 要做什么

AS / IntelliJ 新 UI 里当前分支显示在标题栏的分支组件上，状态栏默认没有 Git 分支组件：`GitBranchWidget.Factory.isEnabledByDefault()` 在新 UI 下只在隐藏了主工具栏时返回 true。这里状态栏最右边还有一个 “⑂ main”，和标题栏重复。

## 进度

- 2026-12-07：`render_status_bar` 去掉 `status-branch`。Junction 没有隐藏主工具栏的选项，所以不做 “隐藏主工具栏时显示” 的分支。Linux 实测：状态栏到 “4 spaces” 为止，标题栏分支组件照旧。
