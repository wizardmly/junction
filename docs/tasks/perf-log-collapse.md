---
id: perf-log-collapse
title: 性能：降低 Git Log 折叠线性分支时的主线程开销
features: 第 2 节
status: claimed
owner: Codex / Jake
branch: task/perf-log-collapse
pr:
claimed: 2026-12-13
files: src/git/log.rs、src/git/refs.rs、src/model.rs（仅 apply_collapse 的引用判断）
---

## 要做什么

折叠和每次展开都同步构建子提交哈希表、重复判断内部节点并复制父列表。用按行索引的计数和隐藏标记替换冗余表，复用已知父行，只查询有无引用。以长链和分支交错样本对照可见提交、父边顺序、折叠数和耗时。

## 进度
