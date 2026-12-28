---
id: complete-statement-finished-code
title: Complete Current Statement 不再改坏已经写完整的代码
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/complete-statement-finished-code
pr: 839
claimed: 2026-12-28
files: src/domain/complete_statement.rs, src/domain/reformat.rs
---

## 要做什么

在 nowinandroid / compose-samples 的完整代码上逐行按 Ctrl+Shift+Enter（应该只换行），发现多类改坏代码：`fun foo(` 行末插出第二个 `)` 和函数体；多行参数列表中间插出多余的 `)`；`},` 变成 `} ,`；原始字符串里的内容被改。

## 进度

- 2026-12-28：完成。`domain/complete_statement.rs`：`complete` 包住原来的逻辑（现为 `fix`），原始字符串 / 块注释里和跨行 `when` 分支只换行；原来括号全配对、修补后不配对就丢掉修补（`brackets_match`，用新加的 `reformat::line_brackets`）。另修：Kotlin 没东西可补时在光标处换行（原来单独修光标行，`fun f(` 行末会多出 `)` 和函数体）；`}` 后只有 `else` / `catch` / `finally` / `while` 才补空格；跨行条件保留 `)` 前的换行；含 `"""` 的语句不按整条处理。
- 语料核对（nowinandroid + compose-samples 每 3 个文件取 1 个，14056 行）：逐行按键，改动从 675 行降到 50 行，剩下的都是给没有类体的类补 `{}`（IntelliJ 行为一致）。
