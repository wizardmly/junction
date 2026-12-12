---
id: perf-ignored-file-search
title: 限制 Search Everywhere 搜索 Git 忽略文件时的排序和复制
features: 第 12 节
status: done
owner: Codex / Jake
branch: task/perf-ignored-file-search
pr: 566
claimed: 2026-12-13
files: src/index/nav.rs（文件排序和测试）、src/ui/search_everywhere.rs（Files 查询）
---

## 要做什么

Include non-project items 会对缓存的每条忽略路径重复构造查询，复制全部命中并在 UI 排序。在后台复用 Fuzzy 和有界堆，先按可见语言过滤，再按分数、长度、输入顺序选出 All 的 7 条或 Files 的 300 条。对照混合路径、同分截断、语言过滤、空结果及通配符。测量 5 万条缓存路径和 200 条已有结果。

## 进度

- 2026-12-13：提取 `best_file_matches`，`with_ignored_files` 在后台复用一个 `Fuzzy`，只对被忽略文件的文件名打分。已有索引结果在前，按可见语言过滤后再限量，保留同分同长度输入顺序、All 的第 7 条提示和 Files 的 300 条上限。原索引查询自身的 200 条上限不变。
- Windows GNU，Rust 优化构建，200 条索引结果加 5 万条模拟缓存路径，前后交替 9 次中位数。通配符取 7 条 7.67 → 0.95 ms，查询 a 取 300 条 9.24 → 1.50 ms，隐藏 Kotlin、Java 后取 7 条 8.83 → 3.88 ms。独立跟踪堆分配，通配符查询峰值增量 6549942 → 396 字节，a 取 300 条 5667163 → 30586 字节。仅测评分、合并、过滤和排序，不含缓存、目录扫描、界面绘制。
- 600 组新旧对照一致。新增跨来源并列、隐藏语言、正反斜杠、仅文件名匹配及零上限用例。本地 Windows GNU 合并回归 1033 通过、0 失败、26 忽略。
