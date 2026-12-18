---
id: find-action-disabled
title: Find Action 的 Include disabled actions
features: [M8]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-action-disabled
pr:
claimed: 2026-12-18
files: [src/ui/search_everywhere.rs, src/ui/workspace/search.rs, src/ui/workspace/menu.rs]
---

## 要做什么

照 IntelliJ 的 `ActionSearchEverywhereContributor`：Actions 页 / Find Action 右上角有 “Include disabled actions” 勾选框，
默认只列可用的动作；勾上（或再按一次 Ctrl+Shift+A）后不可用的也列出、置灰；输入了内容却什么都没找到时自动勾上再搜一次
（`SearchEverywhereUI.searchFinished` 的 `autoSetEverywhere`）。现在没有打开的编辑器时编辑器动作直接不列，Code 组的动作
列出但点了没反应。

## 进度
