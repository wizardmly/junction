---
id: kotlin-lambda-receivers
title: Kotlin lambda 里的 it / this 和集合元素按类型跳转
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-lambda-receivers
pr:
claimed: 2026-12-18
files: [src/index/nav.rs]
---

## 要做什么

Ctrl+B（以及靠它判断的 Quick Definition、Parameter Info、Find Usages 过滤）按接收者类型挑同名成员，
但下面这些常见的 Kotlin 写法认不出接收者，别的类的同名成员会混进来：

- lambda 的 `it` 和显式参数：`r?.let { it.load() }`、`rs.map { it.load() }`、`rs.forEach { r -> r.load() }`；
- 作用域函数的隐式 `this`：`with(r) { load() }`、`r.apply { load() }`、`r.run { this.load() }`；
- 集合取元素：`rs.first().load()`、`rs.firstOrNull()?.load()`；
- Kotlin 里名叫 `self` 的方法（以前当成 Python / Rust 的 `self`）。

## 进度
