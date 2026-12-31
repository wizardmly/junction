---
id: completion-local-inferred-types
title: 补全列表显示局部变量推断出的类型
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-local-inferred-types
pr: 897
claimed: 2026-12-31
files: src/domain/completion.rs, src/usecase/complete_code.rs, src/infra/index_code_model.rs
---

## 要做什么

`val names = listOf("a").map { it.uppercase() }` 之后补全 `nam`，Android Studio 在右侧显示 `List<String>`，Junction 是空的：局部变量、lambda 参数、`it` 没写类型时，只有字面量和构造调用能看出类型。补全时用现有的 Kotlin 类型推断补上（只算列表里会显示的那些）。

## 进度

- 2026-12-31：`CodeModel::infer_locals`（在 `complete_code` 排好序之后调用）对没类型的局部变量用 `type_info::receiver_type` 推断，最多 `INFERRED_LOCALS` = 24 个，在后台线程。每个要解析一次文件：24 个全要推断时 500 行约 55 ms、2000 行约 80 ms（release）。要更快可以让这些查询共用一次解析。Linux Xvfb 实测 Jetchat 的 Conversation.kt（`List<String>`、`LazyListState`、`TopAppBarScrollBehavior`）；Windows 需真机验证。
