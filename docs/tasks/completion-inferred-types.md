---
id: completion-inferred-types
title: 补全列表给没写类型的属性 / 表达式体函数显示推断出的类型
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-inferred-types
pr:
claimed: 2026-12-19
files: [src/index/presentation.rs]
---

## 要做什么

补全列表右侧的类型只取写出来的类型，`val count = 0`、`val repo = Repo<Int>()`、`fun make() = Repo()` 这类留给推断的什么都不显示；AS 的补全显示推断出的类型（`Int`、`Repo<Int>`）。先按初始化表达式本身能看出的类型补上（字面量、构造调用、`as`、数值运算、字符串拼接，同 Specify type explicitly 用的 `introduce::kotlin_type`）。

## 进度

### 2026-12-19

- 认领。
