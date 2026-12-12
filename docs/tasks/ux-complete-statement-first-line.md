---
id: ux-complete-statement-first-line
title: Complete Current Statement 在多行语句的第一行 / 中间行
features: Complete Current Statement
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-first-line
pr:
claimed: 2026-12-12
files: src/domain/complete_statement.rs, docs/FEATURES.md
---

## 要做什么

光标在一条跨多行语句的第一行或中间行（`foo(a,|` 换行 `    b)`、`foo()|` 换行 `    .bar()`、`if (a &&|` 换行 `    b) {`）按 Ctrl+Shift+Enter 时，现在只在光标下面开新行。IntelliJ 是把整条语句一起补（`JavaSmartEnterProcessor` 的 fixer 作用在整条语句的 PSI 上），补完光标停在语句末尾（`AfterSemicolonEnterProcessor`），没什么可补时在语句末尾开新行（`plainEnter`）。照这个做。

## 进度
