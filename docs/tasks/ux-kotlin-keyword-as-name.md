---
id: ux-kotlin-keyword-as-name
title: 体验：Kotlin 里把关键字当值写（`val x = val`、`f(class)`）时报语法错误
features: "语法错误检查"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-keyword-as-name
pr: 452
claimed: 2026-12-09
files:
  - src/infra/tree_sitter_syntax.rs
---

## 要做什么

tree-sitter-kotlin-sg 的 `simple_identifier` 也接受 `val`、`class`、`while` 等硬关键字，所以 `val x = val`、`g(class)`、`return while` 解析成功、不报错；Kotlin 编译器和 AS 在这里报 “Expecting an element”。
