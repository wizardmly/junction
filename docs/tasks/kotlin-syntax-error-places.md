---
id: kotlin-syntax-error-places
title: "Kotlin 语法错误的波浪线画在代码没写完的地方"
features: Problems
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-syntax-error-places
pr:
claimed: 2026-12-25
files: [src/index/kotlin_syntax/, src/infra/tree_sitter_syntax.rs]
---

## 要做什么

syntax-error-places 的 Kotlin 部分。现在 Kotlin 的错误还是 tree-sitter 的 ERROR / MISSING 节点：方法写到一半，标在整个类的第一行；`val x =` 标在下一个声明的 `=` 上；一处没写完标出好几处。

- 照 IntelliJ 的 Kotlin 解析器（`KotlinParsing` / `KotlinExpressionParsing`）写一个只找错误的，和 `index::java_syntax` 一样，提示照它（`Expecting an element`、`Expecting a top level declaration` …）。
- 用 Kotlin 编译器 jar 里的解析器（`KtPsiFactory` 或 `PsiFileFactory`）在没写完的真实文件上给出答案，逐个核对；没有错误的文件不能有误报。

## 进度

### 2026-12-25

- 认领。
