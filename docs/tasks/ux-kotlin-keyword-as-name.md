---
id: ux-kotlin-keyword-as-name
title: 体验：Kotlin 里把关键字当值写（`val x = val`、`f(class)`）时报语法错误
features: "语法错误检查"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-kotlin-keyword-as-name
pr: 452
claimed: 2026-12-09
files:
  - src/infra/tree_sitter_syntax.rs
---

## 要做什么

tree-sitter-kotlin-sg 的 `simple_identifier` 也接受 `val`、`class`、`while` 等硬关键字，所以 `val x = val`、`g(class)`、`return while` 解析成功、不报错；Kotlin 编译器和 AS 在这里报 “Expecting an element”。

## 进度

- 2026-12-09：做完。`infra::tree_sitter_syntax`：Kotlin 文件在原来的 ERROR / MISSING 检查之后再走一遍树（`keywords_as_names`，TreeCursor，不进 ERROR 子树），`simple_identifier` 的文字是 `HARD_KEYWORDS` 之一、父节点是 `VALUE_PLACES`（value_argument、property_declaration、jump_expression、assignment、parenthesized_expression）、前面不是 `::` 时报 “Expecting an element”。7000 行的文件这一遍约 10ms，在后台线程。测试 `kotlin_keywords_are_not_values`。
  - 为什么只查值的位置：一开始查所有 `simple_identifier`，compose-samples 里有 3 处正确代码报错。是语法把注解后面的 `private fun Receiver.name()`、`private annotation class` 误读成了 `infix_expression`（关键字成了中缀表达式的操作数），这类误读不出 ERROR，但声明会从结构视图里丢失（Jetchat `Conversation.kt:702` 的 `DayHeaderLine`、Jetsnack `ImageTextListLayout.kt:465/479`），值得单独开任务查。
