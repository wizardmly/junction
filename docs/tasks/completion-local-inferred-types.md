---
id: completion-local-inferred-types
title: 补全列表显示局部变量推断出的类型
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-local-inferred-types
pr:
claimed: 2026-12-31
files: src/domain/completion.rs, src/usecase/complete_code.rs, src/infra/index_code_model.rs
---

## 要做什么

`val names = listOf("a").map { it.uppercase() }` 之后补全 `nam`，Android Studio 在右侧显示 `List<String>`，Junction 是空的：局部变量、lambda 参数、`it` 没写类型时，只有字面量和构造调用能看出类型。补全时用现有的 Kotlin 类型推断补上（只算列表里会显示的那些）。

## 进度
