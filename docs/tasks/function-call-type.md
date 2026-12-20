---
id: function-call-type
title: Type Info / Quick Doc：函数调用按声明给出返回类型（含 Unit）
features: [代码索引与跳转]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/function-call-type
pr: 714
claimed: 2026-12-20
files: [src/index/type_info.rs, src/index/service.rs, src/ui/file_editor/type_info.rs]
---

## 要做什么

Type Info（Ctrl+Shift+P）在调用工程里的函数时（`NiaTopicTag(…)`、`load()`）显示 “Type is unknown”，局部变量 `val x = load()` 的 Quick Documentation 也推不出类型。IntelliJ 按函数声明的返回类型显示，块函数体没写返回类型时是 `Unit`。

## 进度

### 2026-12-20

- 认领。
- 做完。`index::type_info::function(index, name)` 取代 `is_function`：不是函数（或同名有类）时 None，否则读每个声明（`quick_doc::declaration`，最多 8 个）用 `kotlin_return_type` 取返回类型，都一致时给出。`type_of` / `kotlin_local_definition` 的参数改成 `Function`（`&dyn Fn(&str) -> Option<Option<String>>`），其他办法都推不出时用调用的函数的返回类型。
- 测试 `reads_a_kotlin_function_return_type`、`types_what_the_declarations_show`；Linux Xvfb 实测 nowinandroid。
- 剩下：Java 方法、库函数（没有源码）、泛型函数按实参推出的类型。
- 顺带看过“解构变量的类型”（`for ((k, v) in map)`、`{ (a, b) -> }`、`val (a, b) = xs.partition {}`）：接收者推断现在只取泛型的第一个参数、按简单名，要先能表示 `Map<K, V>` / `Pair<A, B>` 才好做，留作后续。
