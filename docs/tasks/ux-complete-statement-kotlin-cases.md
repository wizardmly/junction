---
id: ux-complete-statement-kotlin-cases
title: Complete Current Statement 对照 IntelliJ 的 Kotlin 用例补漏
features: Complete Current Statement
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-kotlin-cases
pr:
claimed: 2026-12-12
files: src/domain/complete_statement.rs, docs/FEATURES.md
---

## 要做什么

把 IntelliJ `K2SmartEnterTest` 的 135 个 Kotlin 用例逐个跑一遍 `complete_statement::complete`（测法同 ux-complete-statement-java-cases），挑不靠语义就能做对的几类修掉（函数体、属性的 getter / setter、`object :` 表达式体、参数列表等）。

## 进度
