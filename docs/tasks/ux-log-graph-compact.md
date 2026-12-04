---
id: ux-log-graph-compact
title: 体验：分支很多的仓库里 Log 图不再占满整列、挡住提交标题
features: "Log / 提交图"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-log-graph-compact
pr: 363
claimed: 2026-12-04
files:
  - src/git/graph.rs
  - src/bench.rs
---

## 要做什么

在 git/git 这种分支多、历史长的仓库里，Log 的提交图有一百多条泳道宽，提交标题被挤到看不见。IntelliJ 按每行实际画出来的元素依次排位置，空出来的泳道（长边被折叠、分支已经结束）不占地方，所以图很窄。

## 进度

- 2026-12-04：claim。
- 2026-12-04：完成。
  - `git::graph::compact(row)`：每行的上边、中线、下边各自把用到的泳道按顺序排成 0、1、2……，线、节点、箭头都换成排名后的位置，`width` 取三者最多的那个。`GraphLayout::rows` 画完每行就压缩，Show Long Edges 开不开都压。
  - 压缩要求“这一行下边的泳道 = 下一行上边的泳道”。原来有一处不满足：提交合并进一条在它下面被折叠的长泳道时，合并线画到下边就断在半空。现在这种情况画成指向父提交的向下箭头（`draw` 里 Parent 事件进 NO_SEGMENT 泳道的分支），参考实现 `hide_long_edges` 同步改了。`reference::assert_same` 里加了这条不变式的检查，40 组随机历史都通过。
  - 同一位置的重复箭头去重，箭头按泳道排序。
  - bench_backend 打印前 5000 行的泳道数：git/git（8.3 万提交）中位 1、p90 3、最多 5（原来 p90 181、最多 225）；nowinandroid 原来 p90 14，现在 5。
  - 在 git/git 上实测：提交标题都能看到，泳道连续，和 IntelliJ 的样子一致。
