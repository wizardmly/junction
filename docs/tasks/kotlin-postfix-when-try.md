---
id: kotlin-postfix-when-try
title: Kotlin 后缀补全补齐 when / try / itor / 数字循环
features: [Live Templates]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-postfix-when-try
pr:
claimed: 2026-12-20
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs, src/index/surround.rs]
---

## 要做什么

照 IntelliJ 的 `KotlinPostfixTemplateProvider` 补上 kotlin-postfix-completion 没做的模板：`when`（`KotlinWhenSurrounder`，枚举 / sealed 列出分支）、`try`（`KotlinTryCatchSurrounder`，按抛出的异常写 catch，只在整条语句时）、`itor`（`val iterator = expr.iterator(); while (iterator.hasNext()) { val next = iterator.next() }`）、`Int` 上的 `fori`（`for (i in 0 until n)`）和 `forr`（`for (i in n downTo 0)`）。

## 进度

### 2026-12-20

- 认领。
