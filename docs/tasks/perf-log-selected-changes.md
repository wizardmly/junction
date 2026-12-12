---
id: perf-log-selected-changes
title: 批量读取 Git Log 多选提交的文件变更
features: 第 2.4 节
status: claimed
owner: Codex / Jake
branch: task/perf-log-selected-changes
pr:
claimed: 2026-12-13
files: src/git/log.rs（多选文件变更查询和测试）、src/ui/log_view/details.rs（多选分支）
---

## 要做什么

同一仓库选中 2 至 100 条提交时，详情面板逐条启动 git diff。验证 git log --no-walk=unsorted 能按请求顺序一次返回每条提交与第一父提交之间的变更。对照本仓库非连续提交、根提交、空提交、合并提交和重命名。命令失败或响应不匹配时回退到逐条查询，不改变大选区、多仓库分组及每个文件的比较范围。

## 进度
