---
id: ux-angle-brace-type-tokens
title: 尖括号只在像类型参数时才配对（比较运算的 < > 不再高亮）
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-angle-brace-type-tokens
pr:
claimed: 2026-12-17
files: [src/index/brace_match.rs]
---

## 要做什么

括号配对现在把 Java / Kotlin 的每个 `<` `>` 都当括号，`if (a < b && c > d)` 里的两个也会配上（FEATURES.md 里写成“和 IntelliJ 一样”，其实不一样）。IntelliJ 用 `JavaPairedBraceMatcher` / `KotlinPairedBraceMatcher`（都继承 `PairedBraceAndAnglesMatcher`）：`<` / `>` 只有在往里看到配对的另一半之前只隔着类型里能出现的记号时才算括号，`JavaBraceMatcherTest.testBinaryStatement` 断言 `3 < 4 ? 5 > 6` 不配对。照着做：

- Java 允许：空白、注释、标识符、`,`、`@`、`[`、`]`、`?`、`extends`、`super`；
- Kotlin 允许：空白、注释、标识符、`,`、`@`、`[`、`]`、`in`、`out`、`*`、`:`、`::`、`(`、`)`、`class`、`.`；
- 中间的 `<` `>` 计层数，遇到别的记号（运算符、字面量、其他关键字、字符串）就不算括号。

## 进度
