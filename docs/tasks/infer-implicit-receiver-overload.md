---
id: infer-implicit-receiver-overload
title: 扩展函数里不带接收者调用扩展时，lambda 参数类型推错
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/infer-implicit-receiver-overload
pr:
claimed: 2026-12-30
files: [src/index/kotlin_types.rs]
---

## 要做什么

`private fun Flow<SearchResult>.f(other: Flow<UserData>) = combine(other) { searchResult, userData -> }` 里 `searchResult` 被推成 `UserData`（应是 `SearchResult`）。补全、类型提示和快速文档都受影响。

## 进度
