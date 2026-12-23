---
id: kotlin-binary-library-members
title: 没有源码的 Kotlin 库：内置类型的成员、多个类型约束、typealias 和 @Deprecated
features: [反编译存根, 代码补全]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-binary-library-members
pr:
claimed: 2026-12-23
files: [src/domain/kotlin_metadata.rs, src/domain/class_stub.rs, src/index/libraries.rs]
---

## 要做什么

只有 jar、没有 `-sources.jar` 的 Kotlin 库已经按 `kotlin.Metadata` 生成存根，扩展函数也能补全。拿标准库 2.0.21 和协程 1.9.0 的 jar 和源码包各跑一遍补全，差在：

- `List` / `Map` / `Int` / `String` 这些内置类型没有 class 文件（在 `*.kotlin_builtins` 里），`topics.` 后面没有 `size`、`get`、`isEmpty`。
- 类型参数有多个约束时只留下最后一个（`C.ifEmpty where C : Collection<*>, C : R` 变成 `C : R`），扩展列到不适用的类型上。
- `@Deprecated` 和 `DeprecationLevel.HIDDEN` 没写进存根，`maxBy` 列出早就隐藏的 `Topic?` 版本，过时的不加删除线。
- `typealias` 没写进存根。

## 进度

### 2026-12-23

- 认领。
