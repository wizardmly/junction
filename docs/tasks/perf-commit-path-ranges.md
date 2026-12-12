---
id: perf-commit-path-ranges
title: Commit 面板用连续区间索引目录下的文件
features: 第 3 节
status: claimed
owner: Codex / Jake
branch: task/perf-commit-path-ranges
pr:
claimed: 2026-12-13
files: src/ui/commit_view.rs（路径索引和复选框读取）
---

## 要做什么

现有目录树会向每个祖先复制路径，列表渲染时也会复制整份勾选集合和计数表。用一次深度优先遍历记录路径及各节点范围，通过范围取目录计数和复选框数据。共享只读快照并保留文件顺序、仓库节点、目录勾选和暂存/未暂存的重复路径。以实际节点对照新旧结果和耗时，并通过独立堆分配跟踪验证路径索引的内存变化。

## 进度
