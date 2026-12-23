---
id: kotlin-lambda-names
title: Kotlin 的 lambda 开头补全参数名
features: 编辑器 / 补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-lambda-names
pr:
claimed: 2026-12-23
files: src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/index/name_suggestions.rs
---

## 要做什么

- `topics.map { | }` 的补全里列出 `topic ->`；数据类和 `Pair` 列出解构 `(first, second) ->`；两个以上参数列出 `acc, topic ->`。照 IntelliJ 的 `K2TrailingFunctionParameterNameCompletionContributorBase`，用例在它的 `completion/testData/basic/fullJdk/lambdaSignature`。
- 参数名的取法已有 `name_suggestions::lambda_parameters`，lambda 参数的类型已有 `kotlin_types`。

## 进度

### 2026-12-23

- 认领。
