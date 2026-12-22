---
id: kotlin-type-inference
title: Kotlin 接收者类型推断（局部变量初始化式、lambda 参数、Compose 的 by、函数返回值）
features: [编辑器]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-type-inference
pr:
claimed: 2026-12-22
files: [src/index/kotlin_types.rs, src/index/destructuring.rs, src/index/nav.rs, src/index/type_info.rs]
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
