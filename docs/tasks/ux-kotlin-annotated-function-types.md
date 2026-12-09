---
id: ux-kotlin-annotated-function-types
title: 体验：Kotlin 的 `@Composable () -> Unit` 不再被当成语法错误
features: "语法错误检查"
status: done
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

## 进度

- 2026-12-09：做完。`index::symbols::blank_type_annotations`：在 `@` 前一个非空白字符是 `:` `,` `<` `(` `>` `=`（类型开始的位置），注解名（可带包名）后面有空格或制表符再跟 `(` 时，把 `@名字` 换成等长空格；`symbols::parse` 对 Kotlin 先做这一步，最近解析树的缓存也按换过的文本存，增量解析的编辑范围不会错。只换 ASCII，偏移量、行列号不变。声明上的注解（`@Composable\nfun`、`@Suppress("x")`）和字符串里的不动。`index::presentation` 的参数和属性类型跳过 `type_modifiers`，和 IntelliJ `DeclarationPresenters.getTrimmedTypeText` 用 type element 一致。索引缓存版本：store 7→8，libraries 8→9（以前解析坏的文件要重新抽符号）。测试：`kotlin_annotated_function_types_parse`、`kotlin_composable_parameters_show_their_function_types`。
  - 代价：被换掉的类型注解在解析树里看不到了（例如 Find Usages 找 `Composable` 时不会从解析树里找到 `content: @Composable () -> Unit` 这一处），比起整段函数解析失败可以接受。
  - 剩下：compose-samples 的 JetNews `Post.kt` 第 57 行，`when {` 里上一分支 `-> PostLayout.VERTICAL` 换行后下一分支以 `(this.width <= 700.dp)` 开头，语法把它接成调用 `PostLayout.VERTICAL(...)`（Kotlin 不允许换行后接调用参数），报 “identifier expected”。等长替换修不了，要改语法本身。
