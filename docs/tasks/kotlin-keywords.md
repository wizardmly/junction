---
id: kotlin-keywords
title: 代码补全里的 Kotlin 关键字按位置给
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-keywords
pr:
claimed: 2026-12-26
files: src/index/kotlin_syntax、src/usecase/complete_code.rs、src/infra/index_code_model.rs、src/domain/completion.rs
---

## 要做什么

补全不看位置就给关键字：`return fi` 处给 `final` / `finally`，函数里给 `private`，类体里给 `return`。类体里打 `pr` 回车会插入 `print(...)`。照 IntelliJ 的 `KeywordCompletion` 只给写得进去的。
