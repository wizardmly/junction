---
id: imports-template-usage
title: Optimize Imports 不再删掉只在 `$name` 模板里用到的 import
features: 编辑器代码分析
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/imports-template-usage
pr: 837
claimed: 2026-12-28
files: src/domain/imports.rs, src/index/dependencies.rs
---

## 要做什么

Kotlin 里只在字符串模板 `"$NAME"` 中用到的 import 被当成未使用，Ctrl+Alt+O 会把它删掉，代码编不过。在 compose-samples 上跑检查时发现。同类问题一起修：反引号名字（`` `when` ``）的 import、Gradle 的 `org.gradle.kotlin.dsl.assign`、解构用的 `componentN`。

## 进度

- 2026-12-28：完成。`domain/imports.rs` 加了 `mentioned_names`（Kotlin 里 `$` 是分隔符，Java 标识符里保留）和 `is_used`，Optimize Imports、未使用 import 检查和 `index/dependencies.rs` 共用。在 nowinandroid、compose-samples、AS 插件源码共 738 个文件上核对：语法检查没有误报；未使用 import 里 6 处误报没了（nowinandroid 的 5 处 `assign`、JetNews 的 `JETNEWS_APP_URI`），剩下的 12 处都是真没用到（或本包多余导入）。
