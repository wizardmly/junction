---
id: reformat-block-braces
title: Reformat 时多行代码块的花括号换行
features: Reformat Code
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-block-braces
pr:
claimed: 2027-01-02
files: src/domain/reformat.rs, docs/FEATURES.md
---

## 要做什么

跨多行的代码块（方法、语句、类体、lambda）Reformat 后，`{` 那行的后续代码换到下一行，`}` 单独一行，照 IntelliJ 的 Java / Kotlin 格式化器。现在 `bar(); }`、`list.forEach { foo(it)` 原样不动。

## 进度
