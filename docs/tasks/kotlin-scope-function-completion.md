---
id: kotlin-scope-function-completion
title: Kotlin 补全列出 let / apply / also 等和 lambda 里的 it
features: [代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-scope-function-completion
pr: 701
claimed: 2026-12-20
files: [src/domain/completion.rs, src/usecase/complete_code.rs, src/ui/completion.rs, src/index/locals.rs]
---

## 要做什么

nowinandroid 里 `viewModel.le` 什么都不出，IntelliJ 会列出 `let {...}`；`.` 后面也没有 `apply`、`also`、`run`、`takeIf`、`toString()` 等任何值都有的成员。`let { }` 里输入 `i` 也不出 `it`。

## 进度

### 2026-12-20

- 认领。
- 做完。`domain::completion::kotlin_any_members()` 列出 `Any` 的成员和标准库对任意 `T` 的扩展（名字、尾部、类型、是否插 lambda），新的 `Scope::AnyValue` 排在 `Library` 之后，所以在类型自己的成员（项目或库）后面。`usecase::complete_code::complete` 在 Kotlin 的 `x.`（不是 `Type.`）时加上它们，接收者未知时也加。`Candidate.lambda` 为真的项在 `ui::completion` 里插入 `name { $0 }`，后面已经有 `{` 或 `(` 时只插名字。
- `index::locals::visible` 在 Kotlin 单参数 lambda 里加上 `it`（`implicit_it_lambda`：最内层没有显式参数的 lambda，且传给 `ONE_PARAMETER_LAMBDAS` 里的函数），作用域按 lambda 大小排，所以排在最前。
- 单元测试 `kotlin_values_have_the_scope_functions`、`a_one_parameter_lambda_has_it`；`a_fragment_completes_at_the_paused_line` 等三个测试改成先看类型自己的成员。
- 剩下的：`it` 的类型（IntelliJ 在右侧写）、按函数类型判断 lambda 参数个数（现在认函数名）、只对集合 / Closeable 等的扩展、继承来的成员不加粗。
