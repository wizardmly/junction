---
id: ux-complete-statement-kotlin-do-while
title: Complete Current Statement 补 Kotlin 的 do-while 写法
features: Complete Current Statement
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-kotlin-do-while
pr:
claimed: 2026-12-12
files: src/domain/complete_statement.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `K2SmartEnterTest.testDoWhile*`，补上 Kotlin 里 Complete Current Statement 还不对的 do-while 写法：

- `do while` / `do while (x)`（没有块）：补成 `do {` / `} while (…)`；
- `do` 下一行是没有大括号的循环体（后面有或没有 `while (x)`）：把那一行包进块里；
- 光标在 `} while (x)`（条件已写好）上：光标进 `do` 的块里；
- 光标在没有大括号的 `do` 循环的 `while (x)` 行上：同上，把循环体包进块里。

## 进度
