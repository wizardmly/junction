---
id: branch-popup-favorite-icon
title: 分支弹窗在左侧图标上收藏分支
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/branch-popup-favorite-icon
pr:
claimed: 2026-12-31
files: [src/ui/branches_popup.rs]
---

## 要做什么

分支弹窗每行左边是图标，右边又单独放了一个星标。IntelliJ 只有左边的图标（`GitBranchesTreeIconProvider`）：当前分支、收藏各有图标，选中未收藏分支时显示空心星，点图标切换收藏。

## 进度
