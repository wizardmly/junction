---
id: ux-join-lines-java-cases
title: Join Lines 对照 IntelliJ 的 Java 用例补漏
features: Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-java-cases
pr:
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
