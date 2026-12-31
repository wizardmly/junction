---
id: big-file-parse-once
title: 大文件里打字时不重复解析
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/big-file-parse-once
pr: 913
claimed: 2026-12-31
files: [src/index/symbols.rs, src/index/kotlin_syntax/names.rs]
---

## 要做什么

3.8 万行的 Kotlin 文件里打字时，补全每次按键把整个文件重复解析好几遍。

## 进度

### 2026-12-31

- `index::symbols::parse`：16 KB 以上的文本，读完（含 `kotlin_reread`）的语法树按内容缓存 2 份（`parse_once`），补全、高亮、行号槽问同一份内容时只解析一次。
- `kotlin_syntax::in_type`：先看光标前面能不能开始一个类型（`type_may_start`），语句开头直接返回否，不再解析整个文件。
- 测量（3.8 万行的 Kotlin 文件，Linux）：`bench_completion` 从约 172 毫秒降到约 105 毫秒；界面里打字时每个按键的后台计算从约 209 毫秒降到约 153 毫秒。
- 剩下：每次按键仍要对整个文件做一次声明提取（`declared_in`）和未使用检查，要再降需要按改动范围增量提取。

