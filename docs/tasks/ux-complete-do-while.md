---
id: ux-complete-do-while
title: Complete Current Statement 给 do 补上 while ()
features: 编辑器 › Complete Current Statement
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-do-while
pr:
claimed: 2026-12-12
files: src/domain/complete_statement.rs
---

## 要做什么

IntelliJ 的 `DoWhileConditionFixer`（Java）和 Kotlin 的 smart enter（`K2SmartEnterTest.testDoWhile*`）：
`do` 后按 Ctrl+Shift+Enter 得到 `do {` / `} while (|);`（Kotlin 没有 `;`），光标在条件里；
`do {` 的块已经有 `}` 但后面没有 `while` 时在 `}` 后补 ` while ()`；`} while` 没有括号时补上括号。
Junction 现在把 `do` 当成 `try` 一样只给块，`} while` 还会被补成 `} while;`。

## 进度
