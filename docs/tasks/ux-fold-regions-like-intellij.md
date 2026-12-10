---
id: ux-fold-regions-like-intellij
title: Kotlin / Java 的折叠区照 IntelliJ 的折叠规则挑，不再是“所有跨三行的语法节点”
features: 代码折叠
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-regions-like-intellij
pr: 480
claimed: 2026-12-10
files: vendor/gpui-component/src/highlighter/fold_rules.rs（新）, vendor/gpui-component/src/highlighter/input_adapter.rs, vendor/gpui-component/src/highlighter/mod.rs（一行）, vendor/gpui-base/src/input/editor/display_map/fold_placeholder.rs
---

## 要做什么

现在 tree-sitter 里每个跨三行以上的具名节点都是折叠区。nowinandroid 的 Kotlin 文件里一千多个这样的区域 IntelliJ 根本不折：函数体里的整段语句（`statements`）、单个参数、属性声明、`when` 分支、调用链等。它们大多没有占位符，折起来时露出首尾两行；Ctrl+- 会先折这些区域，而不是外层的函数体；Expand to Level 也把它们算成一层。

照 IntelliJ 的折叠规则只折这些：

- Kotlin（`KotlinFoldingBuilder.needFolding` / `getRangeToFold`）：import 列表、块注释 / KDoc、类体、lambda、主构造函数、多行字符串、lambda 以外的 `{ }` 块（函数 / getter / setter 体，if / else / for / while / try / catch / finally / init / 次构造函数）、`when` 的 `{ }`、两个参数以上的跨行调用和注解的参数表（从 `(` 起）、表达式体函数（从 body 前最近的换行处起）。
- Java（`JavaFrontendFoldings` / `JavaBackendFoldings`）：import、块注释、方法 / 构造函数 / 初始化块 / lambda 的体、至少有一条语句的控制流块和 switch 体、类体（文件里唯一的顶层类除外）、匿名类、注解参数表、文本块、record 头。
- 其他语言不变。

占位符补全：lambda `forEach { x -> ... }` 从 `{` 折成 `{...}`（以前 `{` 不在行尾就没有占位符）；Kotlin 多行字符串 `"""首行 ..."""`，Java 文本块 `"""首行...`；参数在前面几行结束、body 换行的表达式体函数 `): T = {...}`。

## 进度
