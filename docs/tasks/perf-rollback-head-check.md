---
id: perf-rollback-head-check
title: 批量查找回滚文件在 HEAD 中的记录
features: 第 3 节
status: claimed
owner: Codex / Jake
branch: task/perf-rollback-head-check
pr:
claimed: 2026-12-13
files: src/git/patch.rs（rollback_with 及测试）
---

## 要做什么

回滚前逐项执行 cat-file -e，每百个文件就要启动百次 Git。对多选以 ls-tree 仅确认 HEAD 中完整路径匹配的 blob，未确认的文件和命令异常仍逐项查询。保留删除开关、重命名、首次提交前和单选行为。用临时仓库对照 Git 子进程查询时间和完整回滚结果。

## 进度
