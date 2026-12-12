---
id: perf-multi-root-log
title: 性能：Git Log 多仓库合并只更新当前仓库的候选头
features: 第 2 节
status: claimed
owner: Codex / Jake
branch: task/perf-multi-root-log
pr:
claimed: 2026-12-13
files: src/git/log.rs（仅 merge_logs 和相应用例）
---

## 要做什么

多个仓库合并提交时，每取一条记录都遍历全部仓库；共享提交还要建立第二份已见哈希集合。对比不同根数、空仓库、重复历史和非单调日期。保留根内顺序、并列日期的原仓库优先级和去重结果。

## 进度
