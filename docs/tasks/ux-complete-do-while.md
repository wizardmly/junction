---
id: ux-complete-do-while
title: Complete Current Statement 给 do 补上 while ()
features: 编辑器 › Complete Current Statement
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-do-while
pr: 539
claimed: 2026-12-12
files: src/domain/complete_statement.rs
---

## 要做什么

IntelliJ 的 `DoWhileConditionFixer`（Java）和 Kotlin 的 smart enter（`K2SmartEnterTest.testDoWhile*`）：
`do` 后按 Ctrl+Shift+Enter 得到 `do {` / `} while (|);`（Kotlin 没有 `;`），光标在条件里；
`do {` 的块已经有 `}` 但后面没有 `while` 时在 `}` 后补 ` while ()`；`} while` 没有括号时补上括号。
Junction 现在把 `do` 当成 `try` 一样只给块，`} while` 还会被补成 `} while;`。

## 进度

- 2026-12-12：`complete_statement.rs` 加 `Ctx::do_while`（`do`、`do {`）和 `Ctx::do_while_condition`（`} while`、`} while (`、`} while ()`），`brace_closed` 拆出 `closing_brace` 返回关块那行的范围，在那行补 ` while ()`（`}` 后原有的内容保留）。单元测试 `do_while_loops`（Java 8 个、Kotlin 5 个，照 IntelliJ 的测试数据）。Linux Xvfb 实测：Java 方法体里的 `do` 按 Ctrl+Shift+Enter 得到 `do {` / `} while (|);`，输入条件后保存正确。
- 没做：Kotlin `do while (x)`（testDoWhile9/10）、`} while (true|` 时光标进块（testDoWhile12），这两种写法少见。
