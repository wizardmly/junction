---
id: perf-file-search
title: 性能：文件搜索只复制和排序需显示的匹配路径
features: 第 12 节
status: claimed
owner: Codex / Jake
branch: task/perf-file-search
pr:
claimed: 2026-12-13
files: src/index/nav.rs, src/bench.rs
---

## 要做什么

减少 Search Everywhere 的 Files 搜索在大项目、短查询下的路径复制和排序开销。保留原有分数、同分顺序、路径匹配和外部库回退规则，验证前 200 条结果与原实现一致。

## 进度
