---
id: kotlin-postfix-when-try
title: Kotlin 后缀补全补齐 when / try / itor / 数字循环
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-postfix-when-try
pr: 703
claimed: 2026-12-20
files: [src/domain/postfix_templates.rs, src/ui/file_editor/postfix.rs, src/ui/completion.rs, src/index/surround.rs]
---

## 要做什么

照 IntelliJ 的 `KotlinPostfixTemplateProvider` 补上 kotlin-postfix-completion 没做的模板：`when`（`KotlinWhenSurrounder`，枚举 / sealed 列出分支）、`try`（`KotlinTryCatchSurrounder`，按抛出的异常写 catch，只在整条语句时）、`itor`（`val iterator = expr.iterator(); while (iterator.hasNext()) { val next = iterator.next() }`）、`Int` 上的 `fori`（`for (i in 0 until n)`）和 `forr`（`for (i in n downTo 0)`）。

## 进度

### 2026-12-20

- 认领。
- 做完。`postfix_templates::Action::Surround(Surrounder)`：`when` / `try` 删掉 `.key` 后调 `FileEditor::surround(…, expression = true)`，和 Surround With 同一套（枚举 / sealed 分支、按抛出的异常写 catch、选中 Exception）。新的 `Ty`（Any / Boolean / Int / NotInt）替掉原来的 `boolean` 字段；`fori` / `forr` 各有两条（可迭代、`Int`），`at_typed(text, cursor, is_int)` 在同键的模板里取第一个类型对得上的：整数字面量（`42`、`0xFF`，不含 `1L`）或 `index::types::type_of` 得出 `Int`。编辑器里 `is_int` 用 `class_texts` 查库，补全弹窗里只看本文件声明（右侧示例文字用）。`itor` 是模板，`$ITERATOR$` 三处同步、`$NEXT$`。
- 顺手修了个 bug：`index::surround::when_branches` 判断枚举所在文件是 Kotlin 还是 Java 用的是“有 `fun ` 或没有 `;`”，带 Apache license 头（`(the "License");`）的 Kotlin enum 文件被当成 Java 解析，跨文件的枚举一个分支都列不出来（Surround With 的 when 也一样）。改用 `catches::lang_of`，测试里的枚举文件加上 license 头。
- 剩下：`for destructuring`（Map / Pair 列表的 `for ((key, value) in map)`；IntelliJ 里它和 `for` 同键，同时适用时弹选择框）、Java 的后缀模板、Postfix Completion 设置页。
