---
id: jdk-without-sources
title: 没有源码时也能索引 JDK 和 Android SDK，并分清 JDK 和 Kotlin 同名的类
features: 编辑器 / 导航（Go to Declaration）、External Libraries、反编译
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/jdk-without-sources
pr:
claimed: 2026-12-23
files: src/domain/jimage.rs, src/domain/class_stub.rs, src/domain/name_suggestions.rs, src/index/libraries.rs, src/index/java_interop.rs, src/index/nav.rs
---

## 要做什么

- JDK 没有 `src.zip`、Android SDK 没有装 `sources` 时，它们的类完全不在索引里：`list.` 没有补全，Ctrl+B 到不了 `String`。IntelliJ 直接读 class 文件，这里也从 `lib/modules` / `rt.jar` / `android.jar` 生成存根。
- 存根和 IntelliJ 反编译出来的一样写 `default`、`throws`、`@Deprecated` 和参数名。
- JDK 在索引里时，Java 的 `String` 和 Kotlin 的 `String` 分开：各语言只去自己的那个。

## 进度

### 2026-12-23

- 认领。
