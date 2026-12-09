---
id: ux-kotlin-annotated-function-types
title: 体验：Kotlin 的 `@Composable () -> Unit` 不再被当成语法错误
features: "语法错误检查"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-annotated-function-types
pr: 449
claimed: 2026-12-09
files:
  - src/index/symbols.rs
  - src/infra/tree_sitter_syntax.rs
---

## 要做什么

Compose 代码里到处是带注解的函数类型参数：`content: @Composable () -> Unit`、`label: @Composable (() -> Unit)? = null`、`header: @Composable (ColumnScope.() -> Unit)?`。Junction 用的 tree-sitter-kotlin-sg 语法把注解名后面的 `(` 一律当成注解参数（grammar.js 的 `_annotation_constructor_invocation`），于是 `-> Unit` 报 “Unexpected tokens”，后面整段跟着乱，连函数声明都丢了（结构视图、导航受影响）。Kotlin 编译器在类型位置上遇到 “注解名 + 空白 + `(`” 时读成函数类型，AS 不报错。nowinandroid 全仓扫一遍有 39 处误报，几乎都是这个。
