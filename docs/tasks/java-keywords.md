---
id: java-keywords
title: Java 补全只给能写在那里的关键字
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-keywords
claimed: 2026-12-26
pr:
files: src/index/java_syntax/keywords.rs（新）、src/index/java_syntax/mod.rs、src/infra/index_code_model.rs
---

## 要做什么

Java 文件里不管光标在哪都列出全部关键字（类体里打 `i` 给 `if`、`instanceof`）。照 IntelliJ 的 `KeywordCompletionItemProvider` 按位置给。

## 进度
