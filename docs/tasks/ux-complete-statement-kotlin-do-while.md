---
id: ux-complete-statement-kotlin-do-while
title: Complete Current Statement 补 Kotlin 的 do-while 写法
features: Complete Current Statement
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-kotlin-do-while
pr: 578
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

- 2026-12-12：把 IntelliJ `K2SmartEnterTest.testDoWhile*` 的 12 个用例搬成单测 `kotlin_do_while_forms`，原来 9 个不对。`complete_statement.rs` 新加（都只在 Kotlin 里走）：
  - `Ctx::kotlin_do`：`do while (…)` 和 `do` 下一行是循环体（不以 `}` `{` `//` `@` `while` 开头、不以 `{` 或运算符结尾）的情况，再下一行是同缩进的 `while (x)` 时一起换掉；
  - `Ctx::braceless_do_while`：光标在 `while (x)` 行上，上一行是循环体、再上一行是单独的 `do`；
  - `Ctx::into_do_block`：光标在 `} while (x)` 上、条件写好了时，往上找同缩进的 `do {`，在它下面开新行；
  - 共用的 `Ctx::do_block`（拼出 `do {` / 循环体 / `} while (…)`）、`line_after` / `line_before` / `while_line` 和自由函数 `paren_condition`。
- 和 IntelliJ 不同的一处：`testDoWhile12`（`} while (true|` 括号没关）IntelliJ 进块里、留着 `(true`，这里还是补上 `)`，单测里写明了。Java 的 `} while (x);` 处理不变。
- Linux Xvfb 实测：`do` / `    i++` / `while (i < 3)` 在 `while` 行按 Ctrl+Shift+Enter 变成 `do {` / 光标行 / `i++` / `} while (i < 3)`；再在 `} while (i < 3)` 上按，光标进 `do {` 下面的新行。
