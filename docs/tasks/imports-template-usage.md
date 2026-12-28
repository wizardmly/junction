---
id: imports-template-usage
title: Optimize Imports 不再删掉只在 `$name` 模板里用到的 import
features: 编辑器代码分析
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/imports-template-usage
pr:
claimed: 2026-12-28
files: src/domain/imports.rs, src/index/dependencies.rs
---

## 要做什么

Kotlin 里只在字符串模板 `"$NAME"` 中用到的 import 被当成未使用，Ctrl+Alt+O 会把它删掉，代码编不过。在 compose-samples 上跑检查时发现。同类问题一起修：反引号名字（`` `when` ``）的 import、Gradle 的 `org.gradle.kotlin.dsl.assign`、解构用的 `componentN`。

## 进度
