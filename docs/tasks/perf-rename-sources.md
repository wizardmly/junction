---
id: perf-rename-sources
title: 减少批量重命名提交时的重复路径扫描
features: 第 3 节
status: claimed
owner: Codex / Jake
branch: task/perf-rename-sources
pr:
claimed: 2026-12-13
files: src/git/status.rs
---

## 要做什么

提交、回滚、取消暂存和搁置都会补全旧路径。原实现对每项重命名线性查找选择及输出，整批更名时比较次数呈平方增长。以借用路径的集合分别记录原选择和新增旧路径，保留输入顺序、重复项和单层展开。对照大量选择、单选以及稀疏重命名，覆盖旧路径已选、共享、链式和重复输入，再跑全量回归。

## 进度
