---
id: infer-bare-cast-arguments
title: `is Result.Success` / `as Result.Success` 之后推出类型实参
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/infer-bare-cast-arguments
pr: 890
claimed: 2026-12-30
files: [src/index/kotlin_types.rs]
---

## 要做什么

`val r: Result<Post>`，`if (r is Result.Success) r.data.` 里 `data` 推不出类型（Kotlin 会把没写的类型实参从原类型推出来）。密封类的 `UiState<T>` / `Result<T>` 到处都是这种写法。

## 进度

- 2026-12-30：`kotlin_types.rs` 新增 `Infer::with_arguments`：拿目标类声明的父类型和原类型对上，推出类型实参；`expression` 的 `as` / `as?` 和智能转换 `cast` 都用它。`when (val r = …)` 之前不进智能转换检查，一并补了。
- JetNews 里 `runBlocking { (… as Result.Success).data }` 的 7 处原来推不出，现在都能。
- 没做：父类型实参里嵌套类型参数（`Sub<T> : Base<List<T>>`）；`(a..b) + (c..d)` 仍推不出。Linux 测过，Windows 靠 CI。
