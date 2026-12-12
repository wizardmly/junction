---
id: perf-fuzzy-ascii
title: 性能：减少模糊搜索逐个检查 ASCII 名称的开销
features: 第 12 节
status: claimed
owner: Codex / Jake
branch: task/perf-fuzzy-ascii
pr:
claimed: 2026-12-13
files: src/index/nav.rs（仅 Fuzzy、score_prepared 和对应测试）
---

## 要做什么

文件搜索在 10 万条路径里无命中仍需约 18 毫秒，耗时来自名称和路径逐个匹配。验证 ASCII 快速排除与短查询打分，保留 Unicode、驼峰、连续分数和长度扣分。用旧实现对照命中和得分；同一作者的 perf-file-search 只改排序与候选保留，两者分别验证。

## 进度
