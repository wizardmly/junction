---
id: perf-kotlin-coloring
title: 加快 Kotlin 编辑器的语义着色
features: 编辑器
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/perf-kotlin-coloring
pr:
claimed: 2026-12-26
files: [src/index/file_facts.rs, src/index/nav.rs（position / word_starts / unmatched_before）, src/index/kotlin_types.rs]
---

## 要做什么

按引用着色（`kotlin_reference_colors::colors`）在每次停止输入后整文件重算。compose-samples 的 UserInput.kt（45 KB）要 216 毫秒。按采样找热点优化，着色结果不能变。

## 进度
