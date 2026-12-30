---
id: highlight-query-cache
title: 高亮查询只编译一次，打开 Kotlin 文件快 40ms
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/highlight-query-cache
pr: 876
claimed: 2026-12-30
files: [vendor/gpui-component/src/highlighter/highlighter.rs]
---

## 要做什么

性能复查：每打开一个 Kotlin 文件，`SyntaxHighlighter::new` 都在界面线程重新编译一遍 tree-sitter 高亮查询（约 40ms；diff 两边各一次）。编译结果按语言缓存。

## 进度

- 2026-12-30：做完。`highlighter.rs` 的 `compiled()` 按语言缓存 `Arc<Query>`（语法和查询源码都没变才复用）。实测 Kotlin 42ms → 6µs。同时查过 nowinandroid：索引约 7 秒 CPU、RSS 310MB、空闲 CPU 0.3%；开着文件时的空闲 CPU 几乎都是 Xvfb 软件渲染光标闪烁（llvmpipe），真机没有这部分。
