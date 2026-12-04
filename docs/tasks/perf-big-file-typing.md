---
id: perf-big-file-typing
title: 性能：大文件里打字时补全不再整文件重新解析
features: "性能"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-big-file-typing
pr:
claimed: 2026-12-04
files:
  - src/index/symbols.rs
  - src/index/locals.rs
  - src/bench.rs
---

## 要做什么

在 Signal-Android（5300 个 Kotlin 文件）里打开 MessageTable.kt（286 KB），每敲一个字母，后台补全都要把整个文件用 tree-sitter 从头解析两遍（局部变量一遍、本文件符号一遍），再遍历全文件的标识符，一次约 150 ms。改成：

- `symbols::parse` 记住最近解析过的几个大文件（≥ 16 KB）的语法树：同样的文本直接复用，只改了一小段（≤ 4 KB）的文本用旧树增量解析；
- `locals::visible` 只遍历包含光标的最外层作用域，不遍历整个文件。

## 进度
