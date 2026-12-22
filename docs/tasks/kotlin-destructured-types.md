---
id: kotlin-destructured-types
title: Kotlin 解构变量的类型（`for ((k, v) in map)`、`{ (a, b) -> }`、`val (a, b) = …`）
features: [编辑器]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-destructured-types
pr: 722
claimed: 2026-12-22
files: [src/index/destructuring.rs, src/index/nav.rs, src/index/types.rs, src/index/type_info.rs]
---

## 要做什么

`for ((id, topic) in topicsById)` 里 `topic.` 没有补全，也跳不到成员的声明（IntelliJ 按 Map 的值类型列出）。解构出来的变量按 Map / Pair / Triple / Map.Entry / IndexedValue / data class 的分量取类型，补全、跳转、Quick Documentation、Type Info 都用它。

## 进度

### 2026-12-22

- 认领。
- 新模块 `index::destructuring`：`variable_type` 找光标处生效的解构（for / 外层 lambda / 所在块里的 val，取最里面的，lambda 自己的同名参数会挡住外面的），按 `component_type` 取分量类型；`full_type` 推断表达式的完整类型（带泛型实参，`nav::receiver_type` 只有类名），链式集合函数在这里加。返回 `Some(None)` 表示是解构变量但类型不知道，这时不再拿文件里别的同名声明来猜。
- 接入点：`nav::receiver_type`（补全、跳转）、`nav::element_type`（`items.first()`、再套一层 for；另外 `map.values.forEach { it. }` 靠 `receiver_element`）、`type_info::receiver_type`（Quick Doc、Type Info 显示 `List<Topic>` 而不是 `List`）。
- `types::data_class_properties` 给出主构造函数的全部属性（含 private 的，按位置对应 componentN）。
- 坑：探针是把 ` name.x` 插进文本里再推断，`val (a, b) = expr` 后面同一行插会变成初始化式的一部分，所以插在下一条语句前；`value`、`data` 是软关键字，语法树里标识符内层还有一个关键字节点（`type_info::identifier`）。
- 剩下：`groupBy` / `associateBy` 的键、`a to b`、库函数的 lambda 参数。Quick Doc 对 for / lambda 解构写 `local val`，是按 K2 解构项都是 val 推的，没有对着真的 IDE 核对。
