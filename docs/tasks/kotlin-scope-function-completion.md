---
id: kotlin-scope-function-completion
title: Kotlin 补全列出 let / apply / also 等和 lambda 里的 it
features: [代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-scope-function-completion
pr:
claimed: 2026-12-20
files: [src/domain/completion.rs, src/usecase/complete_code.rs, src/ui/completion.rs, src/index/locals.rs]
---

## 要做什么

nowinandroid 里 `viewModel.le` 什么都不出，IntelliJ 会列出 `let {...}`；`.` 后面也没有 `apply`、`also`、`run`、`takeIf`、`toString()` 等任何值都有的成员。`let { }` 里输入 `i` 也不出 `it`。

## 进度

### 2026-12-20

- 认领。
