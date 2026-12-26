---
id: java-keywords
title: Java 补全只给能写在那里的关键字
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-keywords
claimed: 2026-12-26
pr: 787
files: src/index/java_syntax/keywords.rs（新）、src/index/java_syntax/mod.rs、src/infra/index_code_model.rs
---

## 要做什么

Java 文件里不管光标在哪都列出全部关键字（类体里打 `i` 给 `if`、`instanceof`）。照 IntelliJ 的 `KeywordCompletionItemProvider` 按位置给。

## 进度

### 2026-12-26

- `index::java_syntax::keywords`：用 Java 词法器把光标前的代码读成大括号作用域（文件 / 类型 / 块 / switch / 数组）、未闭合的括号和当前语句开头，按位置给关键字；Java 不再用整张关键字表。
- 照 IntelliJ 的 `KeywordCompletionTest` 抽出 88 个按关键字计数的用例核对，69 个一致；其余是 Java 8 语言级别、按期望类型过滤、成员访问后（这里不走关键字补全）、拼写容错。
- 在 intellij-community 的 Java 源码里对 65106 个关键字逐个验证“光标放在它开头时能给出它”：漏 13 处，都是 `x.super` / `X.class` 这类成员访问和参数里的 `List<byte[]>`（后者已修）。每次判断中位数 20µs，最大 0.8ms。
- 没做：见 FEATURES.md 那一行。
