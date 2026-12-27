---
id: kotlin-reformat-compose
title: Kotlin 格式化：用 compose-samples 对比出的缩进和空格问题
features: §33
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-reformat-compose
pr:
claimed: 2026-12-27
files: src/domain/reformat.rs
---

## 要做什么

用 compose-samples 的全部 Kotlin 文件跑一遍 Reformat Code，修掉和 IntelliJ 不一致的地方：

- `default + x`、`step + 1` 里的二元加号被当成正负号，空格被吞掉。
- 多行 lambda 参数（`->` 单独成行）的缩进。
- 行尾是 `==` / `!=` / `<=` / `>=` 时下一行没有续行缩进。
- 单独一行的 `by`、`) : A(),` 后面的父类型、行尾的 `else`、访问器前的注解。

## 进度
