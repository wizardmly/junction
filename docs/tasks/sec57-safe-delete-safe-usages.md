---
id: sec57-safe-delete-safe-usages
title: Safe Delete：import 和字段赋值随声明一起删
features: 第 57 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec57-safe-delete-safe-usages
pr:
claimed: 2026-12-01
files: src/index/safe_delete.rs, src/ui/file_editor.rs
---

## 要做什么

FEATURES.md 第 57 节 ⬜ 行 “同时删掉调用 / 引用处”：照 IntelliJ 的 safe usage，import 和 Java 字段的简单赋值不算不安全的用处，删声明时一起删掉。

## 进度
