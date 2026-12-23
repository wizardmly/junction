---
id: kotlin-download-sources-multiplatform
title: Download Sources 后找对多平台 Kotlin 库的源文件
features: [反编译存根]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-download-sources-multiplatform
pr: 732
claimed: 2026-12-23
files: [src/index/sources.rs, src/index/symbols.rs, src/index/libraries.rs, src/domain/class_stub.rs, src/domain/kotlin_metadata.rs, src/ui/file_editor.rs]
---

## 要做什么

- 在反编译存根上点 Download Sources，下载后按同一路径找源文件。标准库、协程、Compose 这些多平台库的源码在 `commonMain/`、`jvmMain/` 下，门面类 `DurationKt` 的源文件叫 `Duration.kt`，`*.kotlin_builtins` 没有对应的源文件：都要等两分钟，然后提示 “this class isn't in them”。
- 改成在解压出来的源码里按包名和声明找；`expect` / `actual` 两份时打开 `actual`；重载按接收者和参数类型对应，不只看顺序。

## 进度

### 2026-12-23

- 认领。
- `src/index/sources.rs` 的 `declaration(root, stub, text, line)`：取光标外面最里层的声明，在同包的源文件里找同名、同容器的，按“接收者和参数一样 > 不是 `expect` > 同一路径 > 重载顺序”挑；源码里没有就退到外一层的类。原来的 `symbols::same_member` 并到这里。最慢一次约 0.45 秒（`kotlin.collections`），在后台线程。
- 编辑器等源码目录解压完（`libraries::unpacked`）再找一次，找不到马上提示，不再等两分钟。
- `Metadata.package`（`pn`）：`@JvmPackageName` 的门面类，存根的包名和路径用 Kotlin 包名，补全的 import 也跟着对了（原来 `use` 会补成 `kotlin.jdk7.use`）。存根格式版本 5。
- 查过：标准库和协程 922 个声明（`getOrDefault` 等 11 个找不到是包名问题，已修，没有重跑整份抽查）。
- 剩下（都值得单开任务）：
  - `@A(...)` 换行 `@B(X::class)` 换行 `public interface X {`：语法树读成表达式，`X` 从索引里丢了，它的成员变成顶层函数（`kotlin.time.TimeSource`），`symbols::misread_modifiers` 没认出这种。
  - `topics.partition { }` 上 Ctrl+B 弹出 12 个重载让人选，IntelliJ 直接跳到 `Iterable<T>.partition`；可以用 `extensions::applying` 按接收者筛。
