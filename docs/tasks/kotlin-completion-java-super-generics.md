---
id: kotlin-completion-java-super-generics
title: Kotlin 补全里 Java 父接口的成员带上类型参数，去掉重复项
features: FEATURES.md 第 7 节（代码补全）
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/kotlin-completion-java-super-generics
claimed: 2026-12-26
pr:
files: src/index/extensions.rs, src/infra/index_code_model.rs
---

## 要做什么

JDK 21 下 `mutableListOf("a").addF` 列出两条 `addFirst`：一条 `(e: String!)`，一条
`(e: E!)`。后者来自 `java.util.SequencedCollection`，它没带上类型参数。应该只有一条。

## 进度
