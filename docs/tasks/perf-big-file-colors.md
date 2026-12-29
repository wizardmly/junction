---
id: perf-big-file-colors
title: 性能：大文件里语义着色不再为每个名字扫一遍全文
features: [性能]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-big-file-colors
pr:
claimed: 2026-12-29
files: [src/index/file_facts.rs, src/index/destructuring.rs, src/index/sticky_lines.rs]
---

## 要做什么

几百 KB 的 Kotlin 文件里，语义着色的耗时远超过按文件大小的比例：解析每个名字时有几处整文件扫描、哈希和比较。把它们每次着色只做一遍。

## 进度
