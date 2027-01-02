---
id: reformat-join-else
title: "Reformat：单行代码块后单独一行的 else / catch / finally 接到同一行"
features: 重构与格式化
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/reformat-join-else
pr: 941
claimed: 2027-01-02
files: [src/domain/reformat.rs]
---

## 要做什么

`if (a) {b();}` 下一行是 `else {` 时，Reformat Code 把它原样留着；IntelliJ 的 “'else' on new line” 默认关，会接成 `{b();} else {`。`try { }` / `catch` 后的 `catch`、`finally` 同理。只有 `}` 单独一行时现在才会接。

## 进度

- 2027-01-02：做完。`brace_layout` 的 “`}` 下一行是关键字就接上” 现在也认以 `}` 结尾的单行 `if` / `else` / `try` / `catch` 块（`do … while` 不算）。测试 `joins_else_and_catch_after_one_line_blocks`。
- 走查时看到、没做：多行代码块的 `}` 和最后一条语句同一行（`println("hello");}`）时 IntelliJ 会换行，这里还原样保留。单行代码块默认保留是 `sec33-reformat-rest-20` 定的（Settings 里 “Simple blocks in one line” 可关）。

