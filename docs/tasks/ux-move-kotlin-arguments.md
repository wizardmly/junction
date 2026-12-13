---
id: ux-move-kotlin-arguments
title: Move Statement 在 Kotlin 的参数 / 实参列表里按行移动
features: Move Statement Up / Down
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-move-kotlin-arguments
pr:
claimed: 2026-12-13
files: src/index/selection.rs, docs/FEATURES.md
---

## 要做什么

照 Kotlin 插件的 `KotlinExpressionMover`（测试数据 `codeInsight/moveUpDown/parametersAndArguments`、`trailingComma`）：光标在跨行写的函数参数、类参数、调用实参的某一行上时，Move Statement 交换这一行和上 / 下一行的参数，逗号留在原来的位置（最后一个没有逗号的照旧没有，尾逗号照旧有），行尾注释跟着参数走；到列表边上、或者参数和括号写在同一行时不动。现在这种情况会把整个函数 / 语句移走。

## 进度
