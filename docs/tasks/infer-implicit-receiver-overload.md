---
id: infer-implicit-receiver-overload
title: 扩展函数里不带接收者调用扩展时，lambda 参数类型推错
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/infer-implicit-receiver-overload
pr: 889
claimed: 2026-12-30
files: [src/index/kotlin_types.rs]
---

## 要做什么

`private fun Flow<SearchResult>.f(other: Flow<UserData>) = combine(other) { searchResult, userData -> }` 里 `searchResult` 被推成 `UserData`（应是 `SearchResult`）。补全、类型提示和快速文档都受影响。

## 进度

- 2026-12-30：`kotlin_types.rs` 的 `parameter_type` 里 `combine` 的捷径只看实参；现在实参比 lambda 参数少一个、且隐式接收者是 `*Flow` 时，第 0 个参数取接收者元素。nowinandroid `GetSearchContentsUseCase.kt` 推成 `SearchResult` / `UserData`。
- 顺带发现：`getTopics()` 调用带 `operator fun invoke` 的构造参数推不出类型（nowinandroid 的用例类都这么写）。新增 `Infer::invoked`，只认文件里能看到声明的值。
- 没做：`this.useCases.getTopics()` 这种带接收者的 `invoke` 调用；Linux 测过，Windows 靠 CI。
