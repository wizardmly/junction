---
id: class-order
title: 代码补全里同名的类：能直接用的排前面，用不了的不列
features: 代码补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/class-order
pr:
claimed: 2026-12-26
files: src/usecase/complete_code.rs、src/infra/index_code_model.rs、src/index/java_interop.rs、src/ui/completion.rs
---

## 要做什么

Kotlin 里打 `List`、`Array`、`ArrayList`、`Date`，补全先列 `java.util.List`、`java.lang.reflect.Array`、`java.sql.Date`，选第一个就加错 import；Java 里还列出 `kotlin.*` 的类。照 IntelliJ：已经可见的（同包、已导入、默认导入）排在要加 import 的前面（`NotImportedWeigher`），Kotlin 里不列映射到 Kotlin 类型的 Java 类。

## 进度

### 2026-12-26

- 认领。
