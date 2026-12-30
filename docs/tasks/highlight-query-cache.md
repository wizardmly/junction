---
id: highlight-query-cache
title: 高亮查询只编译一次，打开 Kotlin 文件快 40ms
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/highlight-query-cache
pr:
claimed: 2026-12-30
files: [vendor/gpui-component/src/highlighter/highlighter.rs]
---

## 要做什么

性能复查：每打开一个 Kotlin 文件，`SyntaxHighlighter::new` 都在界面线程重新编译一遍 tree-sitter 高亮查询（约 40ms；diff 两边各一次）。编译结果按语言缓存。

## 进度
