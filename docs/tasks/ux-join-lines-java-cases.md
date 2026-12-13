---
id: ux-join-lines-java-cases
title: Join Lines 对照 IntelliJ 的 Java 用例补漏
features: Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-java-cases
pr: 581
claimed: 2026-12-13
files: src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

把 IntelliJ `java/java-tests/testData/codeInsight/joinLines` 的用例逐个跑一遍 `line_edit::join_lines_in`（测法同 ux-complete-statement-java-cases），挑常见、不靠语义的几类修掉：

- 光标在空行上：删掉空行，下一行保持缩进（以前下一行的缩进被吃掉、前面多一个空格）；
- `case 0:` + `case 1:` → `case 0, 1:`；
- 同类型的声明 `int a;` + `int b;` → `int a, b;`（局部变量和字段）；
- `int x = 0;` + `x = 3;`（初始值是字面量）→ `int x = 3;`；
- 合并嵌套 `if` 时保留原来的 `if(` 写法。

## 进度

- 2026-12-13：测法同 ux-complete-statement-java-cases：把 IntelliJ `codeInsight/joinLines` 的 `X.java` / `X_after.java` 导出，临时的 `#[ignore]` 探针逐个调 `join_lines_in`（`<selection>` 当选区，结果文件没有 `<caret>` 时不比光标）。改之前一致 25 个，改之后 44 个，原来一致的没有变坏。
- 改动都在 `src/domain/line_edit.rs`：
  - `join_lines_in`：光标（没有选区）所在行是空行时，整行删掉，下一行缩进不动，光标在下一行代码前（IntelliJ `SCR3493*`、`OnEmptyLine`、`SCR6299`）。
  - 新 `merge_declarations` / `declaration_parts`（`DeclarationJoinLinesHandler` 的同类型声明合并）：按第一个顶层 `=` / `,` 前的最后一个词找出名字，前面的修饰符 + 注解 + 类型两行相同（第二行类型后的 `/*…*/` 跟着名字走）就合成 `T a, b…;`；`var`、`return` 等关键字开头的不合。
  - 新 `merge_case_labels`：左边行最后一个 `case X:` 和下一行的 `case Y:` 合成 `case X, Y:`；`->` 的不合。
  - `join_declaration`：声明的初始值是字面量（`is_literal`：数字、字符串、字符、`null`、`true`、`false`）时也能被下一行的赋值替换；赋值行末尾的 `//` 注释保留（新 `line_comment_at`，`has_line_comment` 改为调用它）。
  - `nested_if`：外层写成 `if(` 时合并后也是 `if(`。
- 新单测 `java_joins_after_intellij`。
- 剩下没做：文本块（`"""`）的各种合并、行注释接代码时转成块注释（`ConvertComment*`）、调用链合并（要知道方法返回自己的类型）、`if` 链 / 赋值表达式的几种、`SPACE_AFTER_COMMA` 关掉时的写法。
- Linux Xvfb 实测：`int a;` / `int b = 2;` 按 Ctrl+Shift+J 成 `int a, b = 2;`；空行上按，空行没了、下一行 `foo();` 缩进不变；`case 0:` / `case 1:` 成 `case 0, 1:`。
