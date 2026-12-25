---
id: deprecated-strikethrough
title: "用到 @Deprecated 的名字标出来"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-strikethrough
pr: 762
claimed: 2026-12-25
files: [src/index/deprecated_uses.rs, src/ui/file_editor/deprecated.rs, src/ui/file_editor/reference_colors.rs, src/index/locals.rs, src/index/kotlin_types.rs]
---

## 要做什么

IntelliJ 给用到的 `@Deprecated` 声明画删除线（`DEPRECATED_ATTRIBUTES`，`forRemoval = true` 是 `MARKED_FOR_REMOVAL_ATTRIBUTES`，红色删除线），Kotlin 和 Java 都有；声明本身的名字也画。补全列表里也有（先查现在有没有）。

- 用 docs/tasks/kotlin-reference-colors.md 和 docs/tasks/java-reference-colors.md 的后台计算；要认准是哪个声明，重载里只有一个过时时不能猜。
- 提示的文字（“'x' is deprecated. message”）和 Kotlin `ReplaceWith` 的快速修复可以另开任务。
- 和 Kotlin / Java 编译器的过时警告核对。

## 进度

### 2026-12-25

- 认领。
- 规则（查 IntelliJ 源码，和上面写的不一样）：
  - Kotlin 照编译器的 `DEPRECATION`：删除线（`DEPRECATED_ATTRIBUTES`，深色 `#BCBEC4`、浅色 `#404040`），没有波浪线，算警告；`DeprecationLevel.ERROR` 是普通错误；`HIDDEN` 不提示。
  - Java 照 `DeprecationInspection` / `MarkedForRemovalInspection`：现在不画删除线，是黄色波浪线，`forRemoval = true` 是红色。过时的成员里面、同一个顶层类里、import 里不提示。
  - 声明本身的名字两种语言都不画。
- 索引：`Symbol.deprecated`，JDK 和库的存根写出 `@Deprecated(since="9", forRemoval=true)`（`class_stub::written_deprecated`），缓存版本加一。
- `index/deprecated_uses.rs`：`uses()` 对每个名字先看有没有同名的过时声明（大多数名字到这里就结束），有才用 Go to Declaration 找它是谁；找到的几个声明要全是过时的、而且 `is_certain`（接收者的类型确实有它、import 看得见它），才算。`is_quiet` 看 `@Suppress` / `@SuppressWarnings`。提示文字照编译器和 IntelliJ 的写法。
- 编辑器：和名字颜色同一个后台任务，算完颜色接着算；`ui/file_editor/deprecated.rs` 用装饰记位置，编辑时跟着走。Kotlin 的删除线是装饰画的，vendor 里带 `DEPRECATED` 标签的诊断不再画波浪线。编译和语言服务器在同一个位置说的过时警告只显示一次。
- 顺带修的（都是核对时发现的）：
  - `class A(source: Source) { val source = source.buffer() }`：右边的 `source` 是构造参数，以前 Ctrl+点击、重命名、推断类型都当成属性自己（`locals::width_at`、`kotlin_types::scope`）；`constructor(a: X) : this(a.b())` 里的 `a` 以前认不出类型；局部的 `val a = a()` 右边的 `a` 不再当成变量自己。
  - Java 的 getter 当属性用时，两个包里有同名的类按 import 选（`java_accessors`）。
- 核对：
  - Kotlin 编译器在 1453 个文件里报 199 处，对上 165 处，多标 1 处（Kotlin 1.9 的编译器也报它，2.0 没报）。没对上的：依赖的库不在测试工程里、按期望类型选重载（`assistChipBorder(…)`）。
  - Java 编译器在 1248 个文件里报 32 处，全部对上；另外标出的 11 处用的是 Kotlin 声明，Java 编译器在这个测试里看不到它们。
  - Kotlin 全部文件共 16 秒（平均每个 0.01 秒，最慢 0.6 秒），Java 5 秒，在后台。
- 没做：`since` 比模块的 Java 版本新时不提示（Junction 不知道模块的版本）；其余见 docs/tasks/deprecated-more.md。
