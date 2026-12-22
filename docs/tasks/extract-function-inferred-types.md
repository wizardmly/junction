---
id: extract-function-inferred-types
title: Kotlin 重构用推断出来的类型（Extract Function 的参数、Introduce Variable / Parameter、Specify type explicitly）
features: [Extract Method, Introduce Variable]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/extract-function-inferred-types
pr: 724
claimed: 2026-12-22
files: [src/index/extract_method.rs, src/index/kotlin_types.rs, src/index/intentions.rs, src/ui/file_editor.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

- Extract Function：代码里用到 `val topics = repository.getTopics().first()`、`for (topic in topics)`、lambda 参数时，参数类型留空，要手填。IntelliJ 直接写出类型并补 import。
- 选区在 lambda 里用到外层的 `it` 时，IntelliJ 把它变成参数 `it: Topic`（测试数据 `extractFunction/parameters/it`）；解构出来的变量（`for ((id, topic) in map)`）也要成为参数。现在两种都漏掉，生成的代码编译不过。
- Introduce Variable 的 Specify type explicitly、Introduce Parameter 的类型、意图 Specify type explicitly / Convert property initializer to getter，也用 `index::kotlin_types` 补上原来推不出的类型。

## 进度

### 2026-12-22

- 认领。
- `extract_method::plan_with` 多收一个 `Inference { ty, it }`：`ty(offset)` 是那里声明的变量的类型，`it(offset)` 是隐式 `it` 所属 lambda 的位置。`plan` 只留给单测（不推断）。
- `kotlin_decls` 认解构声明（`multi_variable_declaration`：val、for、lambda 参数）；`implicit_parameters` 把外层 lambda 的 `it` 当作声明在选区前的变量。
- `kotlin_types` 新增 `type_of`（一段表达式的类型）、`type_ending`、`it_lambda`、`is_writable`（类型能不能写进代码）、`imports`（写出这个类型要补哪些 import）。
- 用到它的地方：Extract Function、Introduce Variable 的 Specify type explicitly、Introduce Parameter、意图 Specify type explicitly 和 Convert property initializer to getter。都是原来的推断没结果时才用。
- 测试：单测 `infers_kotlin_types`、`writes_types_with_their_imports`；Xvfb 实测 Extract Function（循环变量、`it`）和 Specify type explicitly（类型在另一个包，补了 import），Introduce Variable 只看到选项出现，没有勾选验证。Introduce Parameter、Convert property initializer to getter 没有在界面里试。
- 没做：IntelliJ 对部分提取出的表达式写明返回类型（规则没查清）；`if` / `when` / `try` 初始化式的类型。
