---
id: ux-move-statement-java-cases
title: Move Statement 对照 IntelliJ 的 Java 用例补漏
features: Move Statement Up / Down
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-move-statement-java-cases
pr: 583
claimed: 2026-12-13
files: src/index/selection.rs, docs/FEATURES.md
---

## 要做什么

拿 IntelliJ `codeInsight/moveStatementAction` 的 Java 用例（每个用例有 `_afterUp` / `_afterDown`）跑 `selection::move_statement`，挑出不一致的、照 IntelliJ 的 `MoveStatementHandler` / `StatementUpDownMover` / `DeclarationMover` 改。

## 进度

- 2026-12-13：对照 IntelliJ `codeInsight/moveStatementAction` 的 Java 数据（临时 probe，没提交；138 个上 / 下移）：一致 76 → 93，只差空白 5 → 8，没有变差的；Kotlin 插件 `moveUpDown` 的 classBodyDeclarations / closingBraces / expressions 三组多对 4 个，也没有变差的。`selection::move_statement` 的改动：
  - 新 `enclosing_unit`：行上的节点往上找到父节点是语句列表或成员列表（新 `is_member_list`：class / interface / enum / module 体、文件）的那一层；它从更早的行开始时移动整个它（注解下面的方法头、折行的返回类型、多行调用的后几行）。路上碰到 `when` / `switch` 时不用（分支照旧各自移动），有语法错误时不用，注释行不用（tree-sitter-kotlin 把函数体里的注释挂在函数体上，往上找会找到整个函数）。
  - 新 `with_doc`：成员列表里的 `/**` 注释和它后面的成员算一个整体，自己和相邻的那个都是。
  - 枚举常量（Java `enum_constant`、Kotlin `enum_entry`）用新 `swap` 按字节范围交换，分隔符不动；一边是常量一边不是时不动。
  - 新 `move_catch`：`} catch` / `catch` 行交换相邻的 catch 段（`catch_clause` / `catch_block`），旁边不是 catch 或是 `finally` 行时不动。
  - 选区结束在行首时不算那一行；Kotlin 里邻居是整个 `statements` 时取它的第一条 / 最后一条。
  - 新单测 `moves_after_intellij_java_cases`。
- 剩下（没做）：移进 / 移出嵌套类和枚举（declarations、insideEnum、moveOutsideNestedClass）、移进不带花括号的 `if` / `else`（braces、ifStatement）、按 Code Style 的空行设置调整空行（moveFieldThroughSpace 等）、`case` 段整体移动（caseBlockSelection）、多光标。
