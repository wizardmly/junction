---
id: perf-big-file-colors
title: 性能：大文件里语义着色不再为每个名字扫一遍全文
features: [性能]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-big-file-colors
pr: 852
claimed: 2026-12-29
files: [src/index/file_facts.rs, src/index/destructuring.rs, src/index/sticky_lines.rs]
---

## 要做什么

几百 KB 的 Kotlin 文件里，语义着色的耗时远超过按文件大小的比例：解析每个名字时有几处整文件扫描、哈希和比较。把它们每次着色只做一遍。

## 进度

2026-12-29：完成。
- 量法：compose-samples 的 Jetchat UserInput.kt（45 KB）把函数重复几遍拼成大文件，perf 采样 `kotlin_reference_colors::colors`。
- `file_facts`：着色期间保留的那份文本，它的哈希（`extract_shared` 每次都算）、`contains` 查找（解构、smart cast、别名的快速否定）和 `FileFacts` 只算一次，按指针认同一份文本。
- `sticky_lines::scopes` 用 `extract_shared`，和同一次按键里别的功能共用符号。
- 45 KB：53 → 40 ms；316 KB：1.83 → 1.01 s。语料上 738 个文件的着色结果和修改前一致。

剩下：316 KB 时仍比按比例的慢（按名字算行号、往回找括号等都是按位置扫）；文件里有语法错误时的修复解析也随大小超线性（一个 180 KB、光标处半句话的文件约 50 ms / 次）。
