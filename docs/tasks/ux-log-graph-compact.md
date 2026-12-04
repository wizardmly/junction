---
id: ux-log-graph-compact
title: 体验：分支很多的仓库里 Log 图不再占满整列、挡住提交标题
features: "Log / 提交图"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-log-graph-compact
pr:
claimed: 2026-12-04
files:
  - src/git/graph.rs
  - src/bench.rs
---

## 要做什么

在 git/git 这种分支多、历史长的仓库里，Log 的提交图有一百多条泳道宽，提交标题被挤到看不见。IntelliJ 按每行实际画出来的元素依次排位置，空出来的泳道（长边被折叠、分支已经结束）不占地方，所以图很窄。

## 进度

- 2026-12-04：claim。
