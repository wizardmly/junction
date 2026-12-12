---
id: perf-change-file-tree
title: 减少变更文件树构建时的路径复制
features: 第 2.4 节
status: claimed
owner: Codex / Jake
branch: task/perf-change-file-tree
pr:
claimed: 2026-12-13
files: src/ui/common.rs（DirNode、grouped_file_tree、file_tree_with、build_items 及测试）
---

## 要做什么

Commit、Git Log 和历史文件树按目录分组时，为每个路径创建临时分段数组，每次查找都复制目录名。改为在构建树期间借用路径切片并复用分组逻辑，保持已有分组、目录压缩、稳定 ID、文件顺序和展开状态。对照 500 组随机路径和 3 万条深层路径并验证实际 TreeItem 构建。

## 进度
