---
id: perf-kotlin-reread
title: "大 Kotlin 文件打字：误读重解析改为增量，去掉整树扫描"
features: 性能
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/perf-kotlin-reread
pr: 940
claimed: 2027-01-02
files: [src/index/symbols.rs]
---

## 要做什么

3.8 万行的 Kotlin 文件里打字时，每次改动解析都要为 `kotlin_reread` 整树扫一遍找 `explicit_delegation`（约 20 ms），发现误读时从头重解析整个文件（300 ms 以上）。改成只查 `by` 出现处，重解析用增量解析。

## 进度

- 2027-01-02：做完。`delegations_before_bodies` 改为按 `by` 的出现处用 `descendant_for_byte_range` 查节点；`kotlin_reread` 每一轮用 `edited_in_place` 把被抹掉的范围告诉上一棵树（长度和换行不变），再增量解析。测试 `a_reread_reads_like_a_parse_from_scratch` 对比增量和从头解析的语法树。
- 测法：3.8 万行的 Kotlin 文件第 20000 行连续敲 43 个键，按线程看 `/proc/<pid>/task` 的 CPU 时间：worker 线程每键 139–160 ms → 112–119 ms；主线程约 27 ms 不变。
- 还能做的：增量解析本身每键 20–50 ms；不同线程偶尔同时解析同一份文本（`parse_once` 没有“解析中”的登记）；`symbols::declared` 每键仍遍历整棵树。

