---
id: perf-log-refresh-key
title: 性能：减少多仓库刷新 Log 时串行读取引用的等待
features: 第 2 节
status: claimed
owner: Codex / Jake
branch: task/perf-log-refresh-key
pr:
claimed: 2026-12-13
files: src/model.rs（仅 LogKey::load 和回归检查）
---

## 要做什么

每次刷新或改筛选条件时，LogKey 对所有仓库顺序执行 for-each-ref 和 rev-parse；实测这些命令是否值得跨仓库有限并行。必须保持原始仓库顺序、分支过滤、未提交仓库和游离 HEAD 的判断。单仓库保持原路径。

## 进度
