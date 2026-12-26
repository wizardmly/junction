---
id: class-order
title: 代码补全里同名的类：能直接用的排前面，用不了的不列
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/class-order
pr: 775
claimed: 2026-12-26
files: src/usecase/complete_code.rs、src/infra/index_code_model.rs、src/index/java_interop.rs、src/ui/completion.rs、src/domain/completion.rs、src/index/kotlin_syntax
---

## 要做什么

Kotlin 里打 `List`、`Array`、`ArrayList`、`Date`，补全先列 `java.util.List`、`java.lang.reflect.Array`、`java.sql.Date`，选第一个就加错 import；Java 里还列出 `kotlin.*` 的类。照 IntelliJ：已经可见的（同包、已导入、默认导入）排在要加 import 的前面（`NotImportedWeigher`），Kotlin 里不列映射到 Kotlin 类型的 Java 类。

## 进度

### 2026-12-26

- 认领。
- 候选多了两个排序键：`Candidate::distance`（类怎么被文件看到，`complete_code::place`，≤ `Candidate::SEEN` 表示不用 import）和 `popularity`（`domain::completion::popularity`，照 `KnownElementWeigher`）。
- `CodeModel::seen_declarations`：文件 import 的和同目录的声明一定列出，不会被 `declarations` 的数量上限挤掉。`CodeModel::nested_types`：本文件里要带外层类名的嵌套类。
- `java_interop::has_another`：另一种语言有自己那一份的库类型不列。
- `Completion::qualifier`：插在名字前面的 `Outer.` 或包名（`complete_code::class`）。
- `CodeContext::in_type`（`kotlin_syntax::in_type`，用解析器判断名字是不是类型）。
- `completion::lift_shorter`：只用于 Java（Kotlin 插件把 `liftShorter` 去掉了）。
- 实测（nowinandroid 334 处类名引用，打 3 个字母）：已导入时正确的类排第一从 49 处到 88 处，前 5 从 118 到 137；还有 191 处因为测试用的库缓存里没有 AndroidX 而列不出来，和本任务无关。Java（intellij 1235 处）打 3 个字母排第一 520 处。
- 没做：按使用习惯学习顺序（`stats`）、按期望类型排序、别名导入在补全里显示别名。
