---
id: ux-move-kotlin-arguments
title: Move Statement 在 Kotlin 的参数 / 实参列表里按行移动
features: Move Statement Up / Down
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-move-kotlin-arguments
pr: 584
claimed: 2026-12-13
files: src/index/selection.rs, docs/FEATURES.md
---

## 要做什么

照 Kotlin 插件的 `KotlinExpressionMover`（测试数据 `codeInsight/moveUpDown/parametersAndArguments`、`trailingComma`）：光标在跨行写的函数参数、类参数、调用实参的某一行上时，Move Statement 交换这一行和上 / 下一行的参数，逗号留在原来的位置（最后一个没有逗号的照旧没有，尾逗号照旧有），行尾注释跟着参数走；到列表边上、或者参数和括号写在同一行时不动。现在这种情况会把整个函数 / 语句移走。

## 进度

- 2026-12-13：新 `selection::move_in_list`，在 `move_statement` 里最先试。从光标行的节点往上找 `value_arguments` / `function_value_parameters` / `primary_constructor`（碰到语句列表、成员列表、lambda、函数体就停，lambda 里的语句照旧按语句移）；列表有语法错误时不管。元素（去掉注释和 `modifiers`）按行分组，同一行的算一组；交换相邻两组所在的整行，每个位置原来有没有逗号保持不变，逗号后面的 `//` 注释跟着元素走。相邻一组和括号或别的代码同行时不动；到列表边上不动。
- 对照 Kotlin 插件 `moveUpDown` 数据（临时 probe，没提交）：parametersAndArguments / trailingComma 一致 11 → 47（共 55），连同 classBodyDeclarations / closingBraces / expressions 一共 95 → 133，没有变差的（输入少逗号的 funParams4 因为语法错误走原来的路，结果和以前一样）；Java `moveStatementAction` 仍是 93 + 8。剩下的 8 个是 IntelliJ 按代码风格自动补尾逗号，和输入本身少逗号要补逗号的用例。
- 上一轮的单测里 “光标在 `2)` 行移动整个调用” 改成不动，和 Kotlin 插件的 funParams9（参数和 `)` 同行时 IS_APPLICABLE: false）一致；整句移动改用调用链 `.bar()` 那一行测。新单测 `moves_kotlin_parameters_and_arguments`。
