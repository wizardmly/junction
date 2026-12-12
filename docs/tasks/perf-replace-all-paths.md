---
id: perf-replace-all-paths
title: 性能：Replace All 只定位需要替换的文件
features: 第 12 节
status: claimed
owner: Codex / Jake
branch: task/perf-replace-all-paths
pr:
claimed: 2026-12-13
files: src/index/text_search.rs（搜索调度）、src/ui/find_popup.rs（replace_everywhere）
---

## 要做什么

Replace All 先构建不限行数的搜索结果，仅为了按文件去重。验证只判断每个文件有无合格命中，复用并行扫描与掩码过滤，保持文件顺序、注释过滤、空匹配处理与写入前重新读取。对比稀疏和密集命中，避免搜索性能回退。

## 进度
