---
id: fix-collapse-region-at-line
title: Collapse / Expand（Ctrl+- / Ctrl+=）先取光标所在行开头的折叠区，照 IntelliJ
features: 代码折叠
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-collapse-region-at-line
pr: 481
claimed: 2026-12-10
files: src/domain/fold_levels.rs（at_caret）, src/ui/file_editor/editing.rs（collapse_region / expand_region）
---

## 要做什么

IntelliJ 的 CollapseRegionAction / ExpandRegionAction 先找光标所在行开头的折叠区（`FoldingUtil.findFoldRegionStartingAtLine`），它已经是要的状态时才退回到包住光标的区域：Collapse 取开始得最晚的展开区，Expand 取开始得最早的折起区（`getFoldRegionsAtOffset` 按起点排序）。Junction 只按“包住这一行的最里层”挑，一行上一个区域结束、另一个开始时挑错：`) : NewsRepository {` 上按 Ctrl+- 折的是到这一行结束的主构造函数 `( )`，不是从这一行开始的类体；`} else {` 上可能折的是 if 块。

## 进度

- 2026-12-10：做完。`fold_levels::at_caret(regions, line, collapse) -> Option<起行>`，`editing.rs` 的 `collapse_region` / `expand_region` 改用它加 `state.set_folds`，不再调 vendor 的 `fold_at_line`（留着没删，没人用了）。单元测试 `collapse_and_expand_at_the_caret` 覆盖主构造函数和类体同一行、`} else {`、已折起时往外一层、Expand 取最外层。
  - 先读 IntelliJ 确认过：光标在 `return call(` 的 `(` 前面时，IntelliJ 也先折这一行开头的参数表（行首区域优先），和 Junction 一致，不用改。
  - Linux 实测（Xvfb，nowinandroid 的 OfflineFirstNewsRepository.kt）：54 行 `) : NewsRepository {` 按 Ctrl+- 折成 `{...}`（以前折的是 48–54 行的构造函数），再按一次折起构造函数、光标到 48 行（`internal class OfflineFirstNewsRepository @Inject constructor(...) : NewsRepository {...}`），Ctrl+= 展开构造函数。

