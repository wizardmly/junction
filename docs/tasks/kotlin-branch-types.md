---
id: kotlin-branch-types
title: Kotlin 的 if / when / try 表达式也能推出类型
features: [编辑器, Type Info, 补全, Introduce Variable]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-branch-types
pr: 729
claimed: 2026-12-23
files: [src/index/kotlin_types.rs, src/index/branches.rs, src/index/introduce.rs, src/index/type_info.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

- `val state = when (result) { … }`、`if (a) b else c`、`try { … } catch …` 现在推不出类型：后面 `state.` 的补全和跳转、Type Info、Introduce Variable / Extract Function 写的类型都没有。
- 照 Kotlin：各分支最后一个表达式的类型取共同的父类型，`return` / `throw` / `error()` 的分支不算，`null` 的分支让结果可空。
- lambda 以这样的表达式结尾时（`map { if (x) a else b }`）同样。

## 进度

### 2026-12-23

- 认领。
- `index::branches`（新）：`of(tree, text, range)` 给出每个分支的结果（`Branch::Value` / `Unit` / `Leaves`），`end` 找表达式真正的结尾（`else` 单独一行时 `signature::value` 会在上一行就断开），`last_of` 找 lambda 最后一句。
- `Infer::common` 合成共同类型：去重，`null` 变可空，`emptyList()` 跟着旁边的 `List<Topic>` 走，不同的类取最近的共同父类型（`Infer::supers`，标准库和协程的容器在 `library_super`）。没有共同父类型时推不出。
- `State.Shown(…)` 现在推成 `State.Shown` 而不是 `Shown`：nowinandroid 里有好几个 `Success`，只按简单名找父类型会找错。`emptyList()` / `mutableListOf()` 没有元素时推成 `List<?>`，以前推不出。
- `introduce::is_value`：这三种只有值被用到时才算表达式，Introduce Variable 和 Type Info 的 Expressions 列表里才有它们。
- 测过：单元测试；nowinandroid 里的 `if` / `when` / `try` 逐个核对，20708 个名字和成员问一遍 7.8 秒，没有变慢；Linux Xvfb 实测 Type Info、Introduce Variable、补全。
- 没做：交叉类型；扩展函数里的 `this` 作为分支的值。
