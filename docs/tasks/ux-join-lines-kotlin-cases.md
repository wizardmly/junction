---
id: ux-join-lines-kotlin-cases
title: Join Lines 对照 IntelliJ 的 Kotlin 用例补漏
features: Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-kotlin-cases
pr: 585
claimed: 2026-12-13
files: src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

拿 Kotlin 插件 `idea/tests/testData/joinLines` 的 113 个用例跑 `line_edit::join_lines_in`（Kotlin），挑出不一致的照 Kotlin 插件的 Join Lines 处理器改。

## 进度

- 2026-12-13：对照 Kotlin 插件 `joinLines` 数据（临时 probe，没提交；113 个用例）一致 63 → 91，没有变差的。`line_edit.rs` 的改动：
  - `unwrap_block`：Kotlin 块里的语句含 `;` 时不去花括号（以前 `if (a) { b(); c() }` 变成 `if (a) b(); c()`）；`do` 块（收尾行 `} while (…)` 接在后面）、行尾 `else {`（`after_else`）、收尾行是 `} else …` 的 `if` 块也去花括号；块里是 `if` 时只在外层是 `if` / `when` 分支时不去（留给嵌套 `if` 合并），`while` / `for` / `do` / `else` 照去。
  - 新 `joined_trailing_comma`：普通合并之后，Kotlin 里在合并后的这一行找尾逗号（接在合并点之后，或合并点前只隔着空格和块注释），后面跟着 `)` / `]` / `>` 且开括号在这一行合并点之前时删掉（括号前的空格一起删），后面跟着 `->` 且上一行不是以逗号结尾时删掉；光标放在逗号原来的位置。
  - `join_kotlin_property`：允许注解修饰、去掉声明后面的 `;`、名字带反引号（两边写法不同也行）。
  - `kotlin_statements`：行尾 `}` 不再一律不加 `;`，而是找到配对的 `{`，看它所在的语句在不在函数体里；新 `accessor` 判断访问器行：下一行是访问器时，上一行是带初始值的属性或访问器才加 `;`，上一行是访问器时下一行是声明 / 语句就加。
  - 新单测 `kotlin_joins_after_intellij`。
- 剩下不一致的 21 个：行注释转块注释（FunctionCallsAndAComment、simpleInitWithComments 等）、类体 / 顶层两个声明合并后 IntelliJ 不留空格（MemberFunctions、FunctionDeclarations）、函数体转表达式体时语句跨行需要重排（NotSingleLineStatement、FunctionBody）、字符串模板的运算符优先级、带注释的 `when` 分支、隔一行空语句的声明加赋值（simpleInitWithSemicolons3）。
