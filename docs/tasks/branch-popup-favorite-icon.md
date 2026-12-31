---
id: branch-popup-favorite-icon
title: 分支弹窗在左侧图标上收藏分支
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/branch-popup-favorite-icon
pr: 915
claimed: 2026-12-31
files: [src/ui/branches_popup.rs]
---

## 要做什么

分支弹窗每行左边是图标，右边又单独放了一个星标。IntelliJ 只有左边的图标（`GitBranchesTreeIconProvider`）：当前分支、收藏各有图标，选中未收藏分支时显示空心星，点图标切换收藏。

## 进度

### 2026-12-31

- `branches_popup::branch_icon` 取代右侧的 `favorite_star`：图标按当前 / 收藏 / 标签选（`CURRENT_BRANCH_FAVORITE_LABEL`、`CURRENT_BRANCH_LABEL`、`STAR`、`BRANCH_LABEL`、`BRANCH`）；未收藏的行在悬停（GPUI `group_hover`）或键盘选中时换成 `STAR_EMPTY`；点图标切换收藏，不展开行。
- Linux Xvfb 实测悬停、点击收藏和取消收藏。Windows / macOS 未测。
- Log 的分支面板没改。

