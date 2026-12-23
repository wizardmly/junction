---
id: kotlin-goto-overload
title: Ctrl+B 直接跳到调用的那个重载
features: [代码导航]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-goto-overload
pr:
claimed: 2026-12-23
files: [src/index/overloads.rs, src/index/nav.rs, src/index/extensions.rs, src/index/kotlin_signature.rs, src/index/sources.rs]
---

## 要做什么

- `topics.partition { }` 上按 Ctrl+B（或 Ctrl+点击、快速文档）列出标准库里 12 个 `partition` 让人选；IntelliJ 按编译器的重载决议直接到 `Iterable<T>.partition`。
- 照 Kotlin 的规则缩小：扩展函数要适用于接收者；成员先于扩展；按 import 的层级（逐个 import、同包、`.*`、默认 import）；参数个数、命名参数、默认值、尾随 lambda；参数类型；还剩几个时取接收者和参数最具体的。
- Java 的重载按参数个数和看得出来的类型选。
- 看不出来的时候照旧列出来让人选，不乱猜。

## 进度

### 2026-12-23

- 认领。
