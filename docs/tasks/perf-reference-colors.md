---
id: perf-reference-colors
title: 大文件里停止输入后，语义高亮出得更快
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-reference-colors
pr:
claimed: 2026-12-28
files: [src/index/nav.rs, src/index/symbols.rs, src/index/view_binding.rs, src/index/file_facts.rs, src/index/kotlin_types.rs]
---

## 要做什么

40～50 KB 的 Kotlin 文件每次改动后，语义高亮（按引用解析的颜色）要在后台算 100～190 毫秒。用 perf 找出重复的计算去掉，着色结果保持不变。

## 进度
