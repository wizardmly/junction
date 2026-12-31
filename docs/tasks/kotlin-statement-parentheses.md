---
id: kotlin-statement-parentheses
title: "以 ( 开头的 Kotlin 语句不再被接成上一行的调用"
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-statement-parentheses
pr: 909
claimed: 2026-12-31
files: [src/index/symbols.rs, src/index/unused_declarations.rs]
---

## 要做什么

tree-sitter 把 `val x = f(a)` 下一行的 `(tool as T).level = 1` 读成 `f(a)(tool as T).level`，语句块提前结束，
之后用到的局部变量会被误标成没用到。

## 进度

- 2026-12-31：做完。`index::symbols::glued_statements`（在 `kotlin_reread` 里）：缩进行首的 `(` 被读成上一行的调用、右括号后跟 `.` / `?.` / `!!` 时，在它前面放 `;` 再解析；括号和方括号里换行照旧接着读。结构视图、导航、置灰都跟着对了。用 IntelliJ 的 9449 个 Kotlin 文件复查置灰：原来两处误报（以 `(` 开头的语句之后用到的局部变量）没了。
- 剩下：后面不是成员访问的情况（如 lambda 最后一行的 `(a + 1) * 2`）仍按原语法读。
