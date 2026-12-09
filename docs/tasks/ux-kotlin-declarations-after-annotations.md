---
id: ux-kotlin-declarations-after-annotations
title: 体验：被语法误读成表达式的 Kotlin 声明不再从结构视图和索引里消失
features: "Structure 工具窗口"
status: done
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

- 2026-12-09：做完。原因：语法里 `_generic_call_expression` 带 `prec.dynamic(1)`，GLR 两种读法都不出错时选动态优先级高的，于是“标识符中缀表达式 + 调用 + 尾随 lambda”胜过函数 / 类声明；同样的代码放在文件末尾、多一个修饰词、参数里有 `a: Int` 时又读对了，没法从写法上提前判断。
  - 修法在 `index::symbols::parse`（所有用解析树的功能都跟着好）：Kotlin 解析完看根节点的子节点，`*_expression` 开头（跳过注解和注释）是一串 `KOTLIN_MODIFIERS` 再接 `fun / class / object / interface / val / var / typealias`（`object` 在这里是 `object_literal`）就是误读（`misread_modifiers`）；把其中一个修饰词换成等长空格重新解析，最多 `RECOVER_ROUNDS` 轮（`kotlin_declarations_reread`）。换哪个：离关键字最近、且不是 `enum` / `annotation` 的那个，都是就换最近的。`.kts` 顶层的 `plugins { }` 这类调用以标识符开头，不动。
  - 代价：重读出来的声明在树里少一个修饰词（多半是可见性），所以结构视图里看不出它是 private，Change Signature 读到的可见性也是默认；比整个声明消失好。没有误读的文件只多一次根节点子节点遍历。大文件（≥16KB）重读结果按原文缓存一份（`reread_cache`），打字时同一文本不重复重读。
  - CACHE_VERSION：store 9→10，libraries 10→11。
  - 测试 `kotlin_declarations_misread_as_expressions_are_reread`（三种写法 + 脚本里的 `plugins { }` 不动）。扫 compose-samples（363 个 .kt）和 nowinandroid：顶层除 getter 外不再有表达式，3 处声明全部回到结构里。
