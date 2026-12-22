---
id: kotlin-type-inference
title: Kotlin 接收者类型推断（局部变量初始化式、lambda 参数、Compose 的 by、函数返回值）
features: [编辑器]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-type-inference
pr: 723
claimed: 2026-12-22
files: [src/index/kotlin_types.rs, src/index/kotlin_signature.rs, src/index/destructuring.rs, src/index/nav.rs, src/index/type_info.rs]
---

## 要做什么

`x.` 的成员补全、Ctrl+B 和 Quick Doc 要先知道 `x` 的类型。在 nowinandroid 上统计 3555 处 `x.成员`，有 2205 处认不出 `x`（没算库源码）。常见的几类：

- `val topics = repository.getTopics().first()` 这样靠初始化式推断的局部变量；
- `val uiState by viewModel.uiState.collectAsStateWithLifecycle()` 等属性委托；
- 类型带泛型时的 `it` 和 lambda 参数（`flow.map { it.map { … } }`、`items(topics) { topic -> }`、工程里自己写的高阶函数）；
- 签名写成多行的函数、没写返回类型的 `fun f() = …` 和 `val x get() = …`、父类里的成员、扩展函数。

同名声明在文件里有多个时，也应该取光标处作用域内的那个，而不是文件里的第一个。

## 进度

### 2026-12-22

- 认领。
- 新模块 `index::kotlin_types`：`full_type(index, text, end, depth)` 给出在 `end` 结束的表达式的完整类型（带泛型实参）。名字依次看智能转换、解构、lambda 参数、for 变量、作用域内的声明（`declaration` / `scope`）、隐式接收者的成员、顶层声明；`library_result` 是标准库 / Flow / Compose 常用函数的表，没有库源码也认；其余函数用 `callee` 找声明，`unify` / `substitute` 带入泛型。
- 新模块 `index::kotlin_signature`：只按文本读类型、函数签名、表达式末尾一段（`tail`）、实参、括号层级，代码没写完也能用。`destructuring` 里原来的 `full_type`、`split`、`parts` 等搬到这两个模块。
- 接入点：`nav::receiver_type` 在 `depth == 0` 时先问它，认不出再走原来的逻辑；`type_info::receiver_type` 用它显示带泛型的类型；`type_info::declaration` 认 `by`。
- 防止绕圈：一次提问共用一个预算（`STEPS`，线程局部的 `Question`），引擎回头用 `nav::receiver_type` 时 `depth ≥ 1`，不会再进引擎。
- 量法（临时测试，没提交）：nowinandroid 所有 Kotlin 文件里 `x.成员` 3555 处（含字符串里的点），认不出接收者的 2205 → 1634；和旧结果不同的 26 处抽查了一半，都是旧的错（多半是取了文件里第一个同名声明，或把集合当成元素）。3555 处合计 3.5 s → 1.5 s。224 KB、3000 个函数的单文件里每次约 3 ms（旧的约 1 ms）。这台机器没有库源码，剩下的多是库类型。
- 坑：只有一个字母的泛型参数在认不出时要当成未知，不能把 `T` 当类名；`(size: Topic) -> Int` 这种函数类型里的名字不是声明；认不出接收者时，`import kotlinx.coroutines.flow.map` 说明接收者是 Flow。
- 剩下：`if` / `when` / `try` 当初始化式、隐式接收者的泛型实参、Java 成员的泛型。
