---
id: perf-kotlin-coloring
title: 加快 Kotlin 编辑器的语义着色
features: 编辑器
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/perf-kotlin-coloring
pr: 809
claimed: 2026-12-26
files: [src/index/file_facts.rs, src/index/nav.rs（position / word_starts / unmatched_before）, src/index/kotlin_types.rs]
---

## 要做什么

按引用着色（`kotlin_reference_colors::colors`）在每次停止输入后整文件重算。compose-samples 的 UserInput.kt（45 KB）要 216 毫秒。按采样找热点优化，着色结果不能变。

## 进度

- 2026-12-26：Linux 上量的 `colors()` 单次耗时（项目符号已索引，不含依赖库）：UserInput.kt 216 → 154 毫秒，Conversation.kt 148 → 99，PlayerScreen.kt 109 → 77。小文件几乎不变，两个项目全部文件合计快约 7%。nowinandroid 和 compose-samples 共 673 个 Kotlin 文件的着色结果与改之前逐条一致。
  - `file_facts::words`：正在着色的文件（和它的副本）的单词位置只找一次，`nav::word_starts` 供 `lines_mentioning`、`smart_cast`、`declaration`、`loop_variable` 用。别的文件查得少，建表反而更慢（试过，整体从 216 变 360 毫秒）。
  - `nav::position` 按字节分块数换行。
  - `nav::unmatched_before` 跳过没有要找的括号的行。
  - 还能做的：`code_chars` 的分配、`Infer` 里重复的类型推断（占大头，要做记忆化）。
  - 量法：临时写一个忽略测试，`ProjectIndex::load` 加 `update` 后对大文件跑 `colors()`；采样用 `perf record --call-graph=dwarf`。
