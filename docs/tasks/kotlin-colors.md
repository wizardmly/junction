---
id: kotlin-colors
title: "Kotlin 代码的颜色照 IntelliJ，代码没写完时也不乱"
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-colors
pr:
claimed: 2026-12-25
files: [src/index/kotlin_syntax/, src/theme.rs, vendor/gpui-component/src/highlighter/]
---

## 要做什么

Kotlin 的颜色来自 tree-sitter 的查询，和 IntelliJ 差很多：

- `return x.y { … }` 整行是关键字色；`is` / `in` / `as` / `!in` 不是关键字色；`get` / `set` 是函数色；`constructor` / `init` 没有颜色；`it` 是关键字色（应是粗体）。
- KDoc 和普通注释一个颜色，标签和链接没有区分；`var` 的名字没有下划线；类型参数、标签、具名参数没有自己的颜色；枚举项和顶层属性不是斜体；lambda 的花括号不是粗体。
- 代码没写完时，后面几行的关键字和名字颜色会乱。

照 IntelliJ 的 `KotlinHighlighter`（词法）和不需要解析引用的几个 `HighlightingVisitor`（`BeforeResolve…`、`Declaration…`、`AnnotationEntry…`、`NamedArguments…`）来，用 `index::kotlin_syntax` 的词法和解析结果；用 Kotlin 编译器 jar 里的 PSI 逐个核对。引用（调用、属性）要解析才知道的颜色另做。

## 进度

### 2026-12-25

- 认领。
