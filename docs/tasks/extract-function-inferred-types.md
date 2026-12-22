---
id: extract-function-inferred-types
title: Kotlin 重构用推断出来的类型（Extract Function 的参数、Introduce Variable / Parameter、Specify type explicitly）
features: [Extract Method, Introduce Variable]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/extract-function-inferred-types
pr:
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
