---
id: perf-log-ref-labels
title: 性能：Git Log 行只获取一次引用并限制分支标签分组开销
features: 第 2 节
status: done
owner: Codex / Jake
branch: task/perf-log-ref-labels
pr: 564
claimed: 2026-12-13
files: src/git/refs.rs（仅 table_groups）、src/ui/log_view/table.rs（仅行标签）
---

## 要做什么

Log 每帧对每条可见提交取两次引用，标签密集的行还要为每个本地分支重复搜索远程分支并删除已匹配元素。比较空行、常规行与大量分支指向同一提交的开销，保留当前分支优先、上游回退和多根重复名称顺序。

## 进度

- 2026-12-13：`LogView` 每行只调用一次 `table_groups`，HEAD 和左右显示复用分组结果。`RepositoryRefs::table_groups` 没有本地或远程分支时直接返回；任一侧至多 4 条时直接查找，其余按明确上游和同名回退建立索引。按出现次序消耗远程分支，并保留当前分支、跨根同名引用和剩余标签的原有顺序。
- Windows GNU，`rustc -O`，对照旧的两次取引用和分组，7 轮中位数，每行微秒。无引用 0.030 → 0.021，单本地 0.225 → 0.150，单对 0.439 → 0.307，25 对 43.28 → 9.85，300 对反向排列 5242 → 159。初版所有行都建索引，单对慢至 0.523 微秒，已改为小列表直接匹配。只测标签数据准备，未计绘制。
- 1000 组随机本地、远程、标签、上游和跨根重复名称对照与原实现一致。新增 `table_groups_consume_each_remote_once_even_across_roots`，两个匹配路径都测。Windows 合并工作树 1031 项通过、0 失败、26 忽略。
