---
id: kotlin-loop-variable-type
title: Kotlin for 循环变量的类型（成员补全、跳转）
features: [代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-loop-variable-type
pr:
claimed: 2026-12-20
files: [src/index/nav.rs]
---

## 要做什么

`for (followableTopic in topics)` 里 `followableTopic.` 没有补全（IntelliJ 列出 FollowableTopic 的成员）。循环变量取被迭代集合的元素类型。

## 进度

### 2026-12-20

- 认领。
