---
id: perf-log-hash-search
title: 在 Git Log 流式解析时过滤哈希与标题
features: 第 2.3 节
status: claimed
owner: Codex / Jake
branch: task/perf-log-hash-search
pr:
claimed: 2026-12-13
files: src/git/log.rs（仅 load、parse_record、LogFilter 和对应测试）、src/model.rs（仅 LoadedLog::load 的哈希查询分支）
---

## 要做什么

十六进制查询需要遍历历史，但目前会为每一条提交分配对象，过滤后仍保留整段历史的容量，短结果还会重新读完整记录。改为按原有哈希前缀及标题匹配规则先过滤再分配，哈希查询直接请求完整范围。对照十万条记录的耗时、峰值内存和普通查询，验证仅标签可见的提交、Unicode 标题和未匹配场景。

## 进度
