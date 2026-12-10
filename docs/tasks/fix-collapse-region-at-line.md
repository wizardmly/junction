---
id: fix-collapse-region-at-line
title: Collapse / Expand（Ctrl+- / Ctrl+=）先取光标所在行开头的折叠区，照 IntelliJ
features: 代码折叠
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-collapse-region-at-line
pr: 481
claimed: 2026-12-10
files: src/domain/fold_levels.rs（at_caret）, src/ui/file_editor/editing.rs（collapse_region / expand_region）
---

## 要做什么

IntelliJ 的 CollapseRegionAction / ExpandRegionAction 先找光标所在行开头的折叠区（`FoldingUtil.findFoldRegionStartingAtLine`），它已经是要的状态时才退回到包住光标的区域：Collapse 取开始得最晚的展开区，Expand 取开始得最早的折起区（`getFoldRegionsAtOffset` 按起点排序）。Junction 只按“包住这一行的最里层”挑，一行上一个区域结束、另一个开始时挑错：`) : NewsRepository {` 上按 Ctrl+- 折的是到这一行结束的主构造函数 `( )`，不是从这一行开始的类体；`} else {` 上可能折的是 if 块。

## 进度
