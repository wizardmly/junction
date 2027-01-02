---
id: perf-kotlin-reread
title: "大 Kotlin 文件打字：误读重解析改为增量，去掉整树扫描"
features: 性能
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/perf-kotlin-reread
pr:
claimed: 2027-01-02
files: [src/index/symbols.rs]
---

## 要做什么

3.8 万行的 Kotlin 文件里打字时，每次改动解析都要为 `kotlin_reread` 整树扫一遍找 `explicit_delegation`（约 20 ms），发现误读时从头重解析整个文件（300 ms 以上）。改成只查 `by` 出现处，重解析用增量解析。

## 进度
