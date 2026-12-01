---
id: sec57-safe-delete-docs
title: Safe Delete：调用处和 Kotlin 属性赋值与 IntelliJ 一致，更新文档
features: 第 57 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec57-safe-delete-docs
pr: https://github.com/wizardmly/junction/pull/351
claimed: 2026-12-01
files: docs/FEATURES.md
---

## 要做什么

FEATURES.md 第 57 节最后一行 ⬜（调用处、Kotlin 属性的赋值）查 IntelliJ 源码确认行为，和 IntelliJ 一致就改成 ✅。

## 进度

- 2026-12-01：`KotlinFirSafeDeleteProcessor.findUsages` 里只有 `KtImportDirective` 里的引用是 safe usage，属性赋值和调用都是普通用处；Java 的 `JavaSafeDeleteProcessor` 对方法调用也是不安全的用处。Junction 现在就是这样，只改文档。
