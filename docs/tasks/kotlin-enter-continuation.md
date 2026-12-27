---
id: kotlin-enter-continuation
title: 回车缩进：二元运算、比较和中缀调用的续行和 Reformat Code 一致
features: §33
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-enter-continuation
pr:
claimed: 2026-12-27
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

IntelliJ 的回车缩进来自格式化器。现在编辑器里：

- Kotlin 的 `val x = a &&` 回车缩进 4，Reformat Code 是 8。
- `return a ==` 回车不缩进。
- `key to`、`a then` 这类中缀调用后回车不缩进。

改成和 Reformat Code 一致，`if (` / `while (` 条件里保持同一缩进。

## 进度
