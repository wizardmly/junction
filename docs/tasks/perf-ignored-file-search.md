---
id: perf-ignored-file-search
title: 限制 Search Everywhere 搜索 Git 忽略文件时的排序和复制
features: 第 12 节
status: claimed
owner: Codex / Jake
branch: task/perf-ignored-file-search
pr:
claimed: 2026-12-13
files: src/index/nav.rs（文件排序和测试）、src/ui/search_everywhere.rs（Files 查询）
---

## 要做什么

Include non-project items 会对缓存的每条忽略路径重复构造查询，复制全部命中并在 UI 排序。在后台复用 Fuzzy 和有界堆，先按可见语言过滤，再按分数、长度、输入顺序选出 All 的 7 条或 Files 的 300 条。对照混合路径、同分截断、语言过滤、空结果及通配符。测量 5 万条缓存路径和 200 条已有结果。

## 进度
