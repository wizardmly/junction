---
id: perf-reference-colors
title: 大文件里停止输入后，语义高亮出得更快
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-reference-colors
pr: 844
claimed: 2026-12-28
files: [src/index/nav.rs, src/index/symbols.rs, src/index/view_binding.rs, src/index/file_facts.rs, src/index/kotlin_types.rs]
---

## 要做什么

40～50 KB 的 Kotlin 文件每次改动后，语义高亮（按引用解析的颜色）要在后台算 100～190 毫秒。用 perf 找出重复的计算去掉，着色结果保持不变。

## 进度

2026-12-28：perf 剖析出三处重复计算，都已去掉。

- `import` 行：`nav::definitions_until` 对限定名调用 `receiver_type`，会插 `.x` 复制整个文件并重新解析。现在用 `nav::import_qualifier` 认出 import / package 行，只把大写开头的限定名当类名。
- 问表达式类型的临时副本：新增 `symbols::probe`，副本直接登记原文件的声明（同一行后面的声明列号加 2）；`extract_shared` 的 8 项缓存改成按最近使用淘汰，原文件不会被副本挤掉。
- View Binding：文件里要有 `XxxBinding` 这样的类名才查（`names_a_binding`，每份文本判断一次），每个接收者名字的声明查找按文本缓存（`file_facts::binding`）。

738 个真实文件的着色结果前后逐条相同，总耗时 8.7 s → 5.9 s。剩下的耗时比较分散（类型推断、智能转换、隐式接收者），没有单个明显的大头。
