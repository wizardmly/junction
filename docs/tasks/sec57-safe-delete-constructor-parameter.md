---
id: sec57-safe-delete-constructor-parameter
title: Safe Delete：删字段时提议删掉只给它赋值的构造方法参数
features: 第 57 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec57-safe-delete-constructor-parameter
pr:
claimed: 2026-12-01
files: src/index/safe_delete.rs, src/ui/file_editor.rs
---

## 要做什么

FEATURES.md 第 57 节 ⬜ 行里的 “构造方法里只用来给被删字段赋值的参数”：照 IntelliJ，删掉 Java 字段和它的赋值后，构造方法里因此不再用到的参数，接着提议删掉（连同调用处的实参）。

## 进度
