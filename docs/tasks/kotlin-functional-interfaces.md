---
id: kotlin-functional-interfaces
title: Kotlin 里给函数式接口传 lambda：补全和参数类型
features: 编辑器 / 补全、类型推断
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-functional-interfaces
pr:
claimed: 2026-12-23
files: src/index/functional.rs, src/index/kotlin_types.rs, src/index/presentation.rs, src/index/symbols.rs, src/infra/index_code_model.rs, src/domain/completion.rs, src/ui/completion.rs
---

## 要做什么

- `view.setOnClickListener { it. }`、`future.thenApply { row -> }`、`fun interface`：lambda 参数的类型，后面能补全、能跳转。
- 补全多列一项只传 lambda 的调用：`setOnClickListener { l: (View!) -> Unit }`，选中写成 `setOnClickListener { }`。
- lambda 有两个以上参数时，选中后写上参数名 `{ v, event ->  }`，Tab 逐个改（IntelliJ 的 `TrailingLambdaInsertionHandler`），Kotlin 自己的高阶函数也一样。

## 进度

### 2026-12-23

- 认领。
