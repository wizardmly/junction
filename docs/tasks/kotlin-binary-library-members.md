---
id: kotlin-binary-library-members
title: 没有源码的 Kotlin 库：内置类型的成员、多个类型约束、typealias 和 @Deprecated
features: [反编译存根, 代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-binary-library-members
pr: 731
claimed: 2026-12-23
files: [src/domain/kotlin_metadata.rs, src/domain/class_stub.rs, src/index/libraries.rs, src/index/presentation.rs, src/index/symbols.rs, src/infra/index_code_model.rs]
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
- `kotlin_metadata::builtins` 读 `*.kotlin_builtins`：开头是版本号（个数 + 若干 int），后面是 `PackageFragment`，字符串表和类名表分开编号（class 文件里两者是同一张表），所以 `Decoded` 多了 `classes`；注解在扩展字段 150。`class_stub::builtins_stub` 每个文件写一个存根 `kotlin/collections/collections.kotlin_builtins.kt`，有 class 文件的类（`Unit`、`Deprecated`、`IntIterator`…）不重复写。
- 多个约束写成 `where`（`Scope::constraints`）；`typealias` 右边写全限定名，否则 `ArrayList<E> = ArrayList<E>` 指向自己。
- `class_stub::Annotation` / `Value`：class 文件的注解连参数一起读，写成源码的样子；编译器自己加的（`NotNull`、`Metadata`、`java.lang.annotation.*`）不写。函数的注解在它编译成的 JVM 方法上，名字和描述符照 `JvmProtoBufUtil.getJvmMethodSignature`（`Scope::jvm_signature`、`jvm_class`）；属性的在合成方法 `getX$annotations` 上，接口的在 `DefaultImpls` 里。
- 补全：库里 `internal` 的成员、隐藏的成员不列，过时的成员加删除线（`presentation::reach`）。顺带修了：注解的文字里有 private 这个词（`@Deprecated("private since 2")`）时成员被当成私有的。
- 存根格式版本 4，升级后只有 jar 的库会重新生成一次存根。
- 查过：标准库 2.0.21 和协程 1.9.0，20 种接收者，只有 jar 时的列表和有源码包时一样（差别见 FEATURES.md 第 47 节）。Linux Xvfb 实测 `topics.`、`topics.sumB`、在 `size` 上 Ctrl+B；Windows 需真机验证。
- 剩下：在存根上点 Download Sources，换成源码时按同一路径找文件；多平台库的源码在 `commonMain/` / `jvmMain/` 下、门面类 `DurationKt` 的源文件叫 `Duration.kt`，都找不到，提示 “this class isn't in them”。要改成按声明在索引里找。
