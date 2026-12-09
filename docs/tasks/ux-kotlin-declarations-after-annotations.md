---
id: ux-kotlin-declarations-after-annotations
title: 体验：被语法误读成表达式的 Kotlin 声明不再从结构视图和索引里消失
features: "Structure 工具窗口"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-declarations-after-annotations
pr: 453
claimed: 2026-12-09
files:
  - src/index/symbols.rs
---

## 要做什么

tree-sitter-kotlin-sg 给函数调用加了动态优先级，`private`、`data` 这些修饰词又能当标识符，所以有些合法的顶层声明会被读成中缀表达式（`private` `fun` `RowScope.Line() {…}`），不出 ERROR，但声明从结构视图、索引、Go to Symbol 里消失。compose-samples 里有 3 处：

- Jetchat `Conversation.kt:702`：`@Composable` 换行 `private fun RowScope.DayHeaderLine() {`（注解 + 一个修饰词 + 带接收者、无参数的函数，后面还有代码时）；
- Jetsnack `ImageTextListLayout.kt:465`：`private annotation class X` 后面跟着带函数体的 `private fun`，两个声明一起被吞成一个表达式；
- Jetcaster `Space.kt:24`：`internal data object JetcasterAppDefaults {`。

## 进度
