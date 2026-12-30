---
id: infer-bare-cast-arguments
title: `is Result.Success` / `as Result.Success` 之后推出类型实参
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/infer-bare-cast-arguments
pr:
claimed: 2026-12-30
files: [src/index/kotlin_types.rs]
---

## 要做什么

`val r: Result<Post>`，`if (r is Result.Success) r.data.` 里 `data` 推不出类型（Kotlin 会把没写的类型实参从原类型推出来）。密封类的 `UiState<T>` / `Result<T>` 到处都是这种写法。

## 进度
