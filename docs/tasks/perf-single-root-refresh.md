---
id: perf-single-root-refresh
title: 并行读取单仓库刷新所需的独立 Git 信息
features: 第 3 节
status: claimed
owner: Codex / Jake
branch: task/perf-single-root-refresh
pr:
claimed: 2026-12-13
files: src/model.rs（仅单仓库快照、根分支和对应测试）
---

## 要做什么

单仓库刷新依次读取 refs、status、web 信息，最后会重复执行 symbolic-ref。对没有从多仓库状态中得到快照的情况，并发执行相互独立的读取，同路径复用当前分支，保留其他路径单独查询和原错误处理。比较实际仓库读取，验证未提交、分离 HEAD、不同仓库和暂存状态。

## 进度
