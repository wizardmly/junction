---
id: kotlin-functional-interfaces
title: Kotlin 里给函数式接口传 lambda：补全和参数类型
features: 编辑器 / 补全、类型推断
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-functional-interfaces
pr: 741
claimed: 2026-12-23
files: src/index/functional.rs, src/index/kotlin_types.rs, src/index/presentation.rs, src/index/symbols.rs, src/infra/index_code_model.rs, src/domain/completion.rs, src/ui/completion.rs, src/ui/file_editor/templates.rs
---

## 要做什么

- `view.setOnClickListener { it. }`、`future.thenApply { row -> }`、`fun interface`：lambda 参数的类型，后面能补全、能跳转。
- 补全多列一项只传 lambda 的调用：`setOnClickListener { l: (View!) -> Unit }`，选中写成 `setOnClickListener { }`。
- lambda 有两个以上参数时，选中后写上参数名 `{ v, event ->  }`，Tab 逐个改（IntelliJ 的 `TrailingLambdaInsertionHandler`），Kotlin 自己的高阶函数也一样。

## 进度

### 2026-12-23

- 认领。
- `index::functional::method`：接口（连同父接口）唯一没写的方法；Java 的接口都算，Kotlin 的要 `fun interface`（符号的 detail 里加 `fun`，索引缓存版本 16）。`java.lang.Iterable` 这类 Kotlin 有自己类型的不算，不能传 lambda。
- 类型推断：`kotlin_types` 的 `converted` 把函数式接口的参数类型换成函数类型，`it`、具名参数、`Runnable { }` 构造都走这里。
- 补全项：`CompletionText::functional` 记最后一个参数的名字和类型，`IndexCodeModel::function` 写成 `(View!) -> Unit`，挂起的方法带 `suspend`。
- 参数名：`name_suggestions::lambda_parameters`，有名字用名字，没有按类型取；`templates::insert_lambda` 按模板展开，`escapes_to_end` 让 Esc 到花括号里。只在能展开模板的地方写名字。
- nowinandroid 抽样 549 处：耗时不变。Go to Declaration 一万处和 master 相比有 3 处不同：两处 `orEmpty` 从 7 个候选变成对的 1 个，一处 `it.state`（类不在本机）仍是按名字猜。
- 没做：lambda 开头把参数名列成补全项（docs/tasks/kotlin-lambda-names.md）。Windows 上没有手动试。
