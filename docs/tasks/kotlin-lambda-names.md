---
id: kotlin-lambda-names
title: Kotlin 的 lambda 开头补全参数名
features: 编辑器 / 补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-lambda-names
pr: 742
claimed: 2026-12-23
files: src/index/lambda_names.rs, src/index/kotlin_types.rs, src/index/kotlin_signature.rs, src/index/nav.rs, src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/domain/completion.rs, src/ui/completion.rs
---

## 要做什么

- `topics.map { | }` 的补全里列出 `topic ->`；数据类和 `Pair` 列出解构 `(first, second) ->`；两个以上参数列出 `acc, topic ->`。照 IntelliJ 的 `K2TrailingFunctionParameterNameCompletionContributorBase`，用例在它的 `completion/testData/basic/fullJdk/lambdaSignature`。
- 参数名的取法已有 `name_suggestions::lambda_parameters`，lambda 参数的类型已有 `kotlin_types`。

## 进度

### 2026-12-23

- 认领。
- `index::lambda_names`：`place` 判断光标是不是在 lambda 的参数位置（`only`：只能写参数名，别的候选都不列），`suggestions` 给出名字；解构的名字来自数据类的参数、`componentN` 的函数体（`= key`）或类型，`List` 不解构，有私有的一项也不解构，照 `getComponents`。
- `kotlin_types::lambda_parameters`：lambda 传给的函数给每个参数的名字和类型；`forEach` 按 Kotlin 自己的（`@HidesMembers`），Map 写了第一个名字后按 Java 的 `BiConsumer`。
- 补全里是 `CandidateKind::LambdaParameters`，排在最前，不参与排序（保持建议的顺序），没有图标，选中写 `topic -> `。
- 拿 nowinandroid 里 272 处带参数的 lambda 对照时顺带修了：`map.forEach { k, v -> }` 的类型、区间的元素类型、带尾随 lambda 时先选最后一个参数是函数类型的重载。
- `nav::code_before`：往前找接收者时跳过上面行的注释。以前 `// Loads all.` 的下一行会被当成 `all.xxx`，补全不列局部变量，类型推断、跳转也错。
- 对比 master：nowinandroid 抽样补全的耗时不变；Go to Declaration 一万处里 23 处不同：14 处从多个候选变成 1 个，1 处从找不到变成找到，没有变成找不到的；Java 语料 3.3 万处没有不同。
- 没做：要 import 的 `component1()` 扩展不列解构（要一次加几个 import）。`data object X { … }` 后面紧跟另一个顶层声明时语法树读错，X 不进索引（见到时再开任务）。Windows 上没有手动试。
