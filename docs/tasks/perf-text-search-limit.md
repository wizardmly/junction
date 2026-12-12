---
id: perf-text-search-limit
title: 性能：全文搜索按返回上限生成命中行预览
features: 第 12 节
status: claimed
owner: Codex / Jake
branch: task/perf-text-search-limit
pr:
claimed: 2026-12-13
files: src/index/text_search.rs
---

## 要做什么

Search Everywhere 的 All 标签只需 7 行即可判断是否显示更多，Find in Files 弹窗最多显示 1000 行。目前每个工作线程仍为单个文件的所有行分配预览。让每个文件只构造所需的行，保留计数、文件顺序、截断判断和无限制查询；用高密度命中文件和边界用例核实。

## 进度
