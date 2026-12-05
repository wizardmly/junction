---
id: ux-usages-kotlin-soft-keywords
title: Find Usages / Rename 不把 Kotlin 软关键字（@get:、get() =、private set）当成用处
features: [Find Usages（Alt+F7）, Show Usages, Rename]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-kotlin-soft-keywords
pr: 368
claimed: 2026-12-05
files: [src/index/nav.rs]
---

## 要做什么

在 nowinandroid 的 `lazyStats.get()` 上 Show Usages，列出了 176 条，其中有测试里的 `@get:Rule(order = 0)` 和 `val x: Boolean get() = true` 这样的行。它们是 Kotlin 的软关键字（注解的使用处目标、属性访问器），不是对某个叫 `get` 的符号的引用，IntelliJ 不会列。Rename 一个叫 `get` / `set` / `field` 的符号时也会把它们改掉，改坏代码。

## 进度

- 2026-12-05：`index::nav::kotlin_soft_keyword(line, at, word)`：`@x:` 形式的使用处目标；`get` / `set` 后面是 `(…)` 再接 `=`（不是 `==`）、`{` 或 `:`，且前面是空、修饰符（private / internal / override…）、注解或同一行的 `val` / `var` 声明，并且不在 `.`、`?.`、`::` 之后；`private set` 这类只有修饰符、没有参数和函数体的也算。Kotlin 文件里 `usages_in_file`（Find Usages / Show Usages / 库里的用处）和 `occurrences_in`（Rename）都会跳过这些位置。单元测试 `kotlin_soft_keywords_are_not_names` 覆盖了这些情况，以及 `x.get()`、`get() == null`、`Lazy::get`、`set(key, value)`、`val set = …` 这些仍然算用处的情况。实测 nowinandroid 里 `get` 的用处从 176 条降到 80 条。剩下的是不同接收者上的 `.get()` 调用（Gradle 的 `Provider.get()` 等），要靠库里声明的解析才能区分，没做。
