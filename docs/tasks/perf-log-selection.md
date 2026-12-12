---
id: perf-log-selection
title: 性能：Git Log 小选区直接定位提交，复制哈希不再复制整条提交
features: 第 2 节
status: claimed
owner: Codex / Jake
branch: task/perf-log-selection
pr:
claimed: 2026-12-13
files: src/ui/log_view/table.rs、src/git/log.rs（仅 CommitRows 的选区定位）、src/model.rs（仅选区查询）
---

## 要做什么

右键菜单、历史预览和复制版本号通过 selected_commits 扫描整个日志。复用 CommitRows 按哈希定位稀疏选区，保留全选时的顺序遍历，验证过期选择、重复选择、短哈希、前缀碰撞、跨仓库和复制顺序。

## 进度
