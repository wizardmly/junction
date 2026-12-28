---
id: complete-statement-finished-code
title: Complete Current Statement 不再改坏已经写完整的代码
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/complete-statement-finished-code
pr:
claimed: 2026-12-28
files: src/domain/complete_statement.rs, src/domain/reformat.rs
---

## 要做什么

在 nowinandroid / compose-samples 的完整代码上逐行按 Ctrl+Shift+Enter（应该只换行），发现多类改坏代码：`fun foo(` 行末插出第二个 `)` 和函数体；多行参数列表中间插出多余的 `)`；`},` 变成 `} ,`；原始字符串里的内容被改。

## 进度
