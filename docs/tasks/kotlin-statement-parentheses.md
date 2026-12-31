---
id: kotlin-statement-parentheses
title: "以 ( 开头的 Kotlin 语句不再被接成上一行的调用"
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-statement-parentheses
pr:
claimed: 2026-12-31
files: [src/index/symbols.rs, src/index/unused_declarations.rs]
---

## 要做什么

tree-sitter 把 `val x = f(a)` 下一行的 `(tool as T).level = 1` 读成 `f(a)(tool as T).level`，语句块提前结束，
之后用到的局部变量会被误标成没用到。

## 进度
