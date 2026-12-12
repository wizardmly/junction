---
id: perf-log-ref-labels
title: 性能：Git Log 行只获取一次引用并限制分支标签分组开销
features: 第 2 节
status: claimed
owner: Codex / Jake
branch: task/perf-log-ref-labels
pr:
claimed: 2026-12-13
files: src/git/refs.rs（仅 table_groups）、src/ui/log_view/table.rs（仅行标签）
---

## 要做什么

Log 每帧对每条可见提交取两次引用，标签密集的行还要为每个本地分支重复搜索远程分支并删除已匹配元素。比较空行、常规行与大量分支指向同一提交的开销，保留当前分支优先、上游回退和多根重复名称顺序。

## 进度
