---
id: kotlin-loop-variable-type
title: Kotlin for 循环变量的类型（成员补全、跳转）
features: [代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-loop-variable-type
pr: 705
claimed: 2026-12-20
files: [src/index/nav.rs]
---

## 要做什么

`for (followableTopic in topics)` 里 `followableTopic.` 没有补全（IntelliJ 列出 FollowableTopic 的成员）。循环变量取被迭代集合的元素类型。

## 进度

### 2026-12-20

- 认领。
- 做完。先写了个临时探针（没提交）：把 nowinandroid 所有非测试 .kt 文件建成索引，对 1207 处 `x.y` 成员访问逐个调 `nav::member_receivers`，501 处推得出接收者类型、706 处推不出。推不出的大多是库类型（Compose 的 layoutInfo、androidx 的 viewModelScope、Gradle DSL，本机没有库源码）；项目类型里最集中的是 for 循环变量（NewsResourceCard.kt 的 `followableTopic` 9 处）。
- `nav::loop_element_type`：在 `at` 之前找最近的 `for (name in …)`，取到闭合 `)` 前的被迭代表达式，拼成 `xs.x` 交给已有的 `element_type`（复用其中 `List<T>` 等容器、`filter {}` 等保持元素的调用、成员属性的链）。挂在 `receiver_type` 里 `declared_type` 之后（Kotlin），补全和跳转到声明都走这里。改完探针 510 处推得出。测试 `a_loop_variable_is_an_element_of_what_it_iterates`。
- 剩下（探针里看到的）：Map 解构 `forEach { (key, item) -> }`、`for ((k, v) in map)`、`withIndex()`；`listOf(x).forEach { it. }`（接收者是调用）；Compose `items(items = list) { item -> }` 这类库函数的 lambda 参数。
