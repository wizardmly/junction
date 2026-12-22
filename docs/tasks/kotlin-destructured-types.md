---
id: kotlin-destructured-types
title: Kotlin 解构变量的类型（`for ((k, v) in map)`、`{ (a, b) -> }`、`val (a, b) = …`）
features: [编辑器]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-destructured-types
pr:
claimed: 2026-12-22
files: [src/index/destructuring.rs, src/index/nav.rs, src/index/types.rs, src/index/type_info.rs]
---

## 要做什么

`for ((id, topic) in topicsById)` 里 `topic.` 没有补全，也跳不到成员的声明（IntelliJ 按 Map 的值类型列出）。解构出来的变量按 Map / Pair / Triple / Map.Entry / IndexedValue / data class 的分量取类型，补全、跳转、Quick Documentation、Type Info 都用它。

## 进度

### 2026-12-22

- 认领。
