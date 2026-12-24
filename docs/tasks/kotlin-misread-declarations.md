---
id: kotlin-misread-declarations
title: Kotlin：解析器读错的声明也进索引
features: 索引 / 跳转 / 补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-misread-declarations
pr: 745
claimed: 2026-12-24
files: src/index/symbols.rs, src/index/introduce.rs, src/index/generate.rs, src/index/surround.rs
---

## 要做什么

语法把几种写法的声明读成表达式或语法错误，它们连同成员就不在索引里，跳转、搜索、补全都找不到：

- `data object X { … }` 后面还有别的声明；
- `object X {`、`@A @B("") public interface X {`（标准库的 `TimeSource`）这样的声明，类体里的内容让语法更愿意读成中缀调用；
- 主构造函数另起一行、前面只有修饰符：`class X⏎internal constructor(…)`（okio 的 `ByteString`、标准库的 `ByteArray`）。

## 进度

### 2026-12-24

- 认领。
- `symbols::kotlin_reread` 多认几种读错的写法，改掉几个字节（长度、行号都不变）再解析一次，最多 8 轮（`REREAD_ROUNDS`）：
  - `misread_declarations`：先去掉关键字前的修饰符，没有了就去掉前面的注解，再没有就把 `object` / `interface` 写成 `class`（`class` 不会被读成标识符）。
  - `detached_constructors`：去掉单独一行的主构造函数前面的修饰符，以及它和类名之间的注释。
- `blank_type_annotations` 认连着的几个注解，以及注解后换行再写 `(`。
- 坑：`object` 改成 `class` 后，语法树里是 `class_declaration`。要问是不是 `object`，用 `symbols::is_kotlin_object(node, text)`，它看原文；`interface` 在 `refine` 里同样看原文。去掉的注解和修饰符在树里也没有了，所以这几种写法的 `@Deprecated`、`private` 不起作用。
- 索引缓存版本加一，旧缓存会重建。
- 核对方法：手写的扫描器找出 39975 个声明，和收集到的比；另外检查类体和文件顶层有没有不是声明的节点。2779 个文件里读错的 16 个 → 0 个，其他文件逐条相同。nowinandroid 的补全列表不变，Java 的只有来自修好的 `PluginDependencyAnalysis` 的变化。
- 剩下：反引号名字的函数没进索引，新建了 [kotlin-backtick-names](kotlin-backtick-names.md)。
