---
id: sec57-safe-delete-safe-usages
title: Safe Delete：import 和字段赋值随声明一起删
features: 第 57 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec57-safe-delete-safe-usages
pr: https://github.com/wizardmly/junction/pull/348
claimed: 2026-12-01
files: src/index/safe_delete.rs, src/ui/file_editor.rs
---

## 要做什么

FEATURES.md 第 57 节 ⬜ 行 “同时删掉调用 / 引用处”：照 IntelliJ 的 safe usage，import 和 Java 字段的简单赋值不算不安全的用处，删声明时一起删掉。

## 进度

- 2026-12-01：
  - 查了 IntelliJ 的 `JavaSafeDeleteProcessor`：类在非静态 import 里的引用、方法 / 字段在静态 import 里的引用都是 safe usage；字段赋值是 `SafeDeleteFieldWriteReference`，右边是能安全丢掉的表达式（`RefactoringUtil.verifySafeCopyExpression`）且整句只有这个赋值时算安全，删掉整条语句。
  - `index::safe_delete::{SafeUse, safe_use, line_range, without}`：按 Find Usages 给的行文本判断，import 行（最后一段是这个名字，不带别名和 `*`）和 Java 字段的 `name = 值;` / `this.name = 值;`（值是字面量、变量、`this`）。
  - `FileEditor::safe_delete` 把用处分成安全和不安全两类；确认框提示带走几个 import / 赋值；删时本文件和声明一起替换（一次撤销），别的文件从磁盘读、核对那一行没变再删、写回，发 `FilesWritten`。
  - 没做：删调用语句、Kotlin 属性赋值、构造方法里只给被删字段赋值的参数（IntelliJ 会提议一起删），记在 FEATURES 第 57 节的 ⬜ 行。
