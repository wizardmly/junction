---
id: perf-log-hash-search
title: 在 Git Log 流式解析时过滤哈希与标题
features: 第 2.3 节
status: done
owner: Codex / Jake
branch: task/perf-log-hash-search
pr: 571
claimed: 2026-12-13
files: src/git/log.rs（仅 load、parse_record、LogFilter 和对应测试）、src/model.rs（仅 LoadedLog::load 的哈希查询分支）
---

## 要做什么

十六进制查询需要遍历历史，但目前会为每一条提交分配对象，过滤后仍保留整段历史的容量，短结果还会重新读完整记录。改为按原有哈希前缀及标题匹配规则先过滤再分配，哈希查询直接请求完整范围。对照十万条记录的耗时、峰值内存和普通查询，验证仅标签可见的提交、Unicode 标题和未匹配场景。

## 进度

- 2026-12-13：`LogFilter::is_hash_search` 识别至少 4 位十六进制查询。`parse_record` 只对哈希前缀或标题命中的记录分配提交对象并保存作者。`LoadedLog::load` 对哈希查询直接读取完整范围，仍含标签，不重复跑省略标签的首屏查询。非哈希查询保留原分页。
- Windows GNU，Rust 优化构建，10 万条模拟记录，21 轮交替中位数。cafe 匹配 100 条，解析 53.81 → 13.42 ms，独立测额外堆分配峰值 47958115 → 47275 字节。deadbeef 未命中 67.27 → 14.07 ms。无过滤 42.25 → 43.18 ms，峰值不变。计时不含 Git 进程和输入文本。
- 本仓库另用相同 Git 命令对照首屏加全量与直接全量，7 轮中位数，单条命中 262 → 113 ms，未命中 278 → 121 ms，结果逐项一致（外部脚本计时，含输出过滤）。新增仅由标签保留的提交、Unicode 标题、查询边界及未命中作者不入表用例。本地 Windows GNU 合并回归 1040 通过、0 失败、26 忽略。
