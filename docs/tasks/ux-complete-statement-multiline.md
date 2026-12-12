---
id: ux-complete-statement-multiline
title: Complete Current Statement 处理跨多行的语句（括号在上面的行里打开）
features: 编辑器 › Complete Current Statement
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-multiline
pr:
claimed: 2026-12-12
files: src/domain/complete_statement.rs
---

## 要做什么

Complete Current Statement（Ctrl+Shift+Enter）现在只看光标所在的一行。语句跨多行时（`foo(a,` 换行 `    b|`），
只给 `b` 加了 `;`，变成 `b;`，括号没关；`if (a &&` 换行 `b|` 也补不出条件括号和代码块。
IntelliJ 的 smart enter 按 PSI 看整条语句：补成 `foo(a,\n    b);`、`if (a &&\n    b) {…}`。

## 进度
