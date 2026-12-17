---
id: ux-angle-brace-type-tokens
title: 尖括号只在像类型参数时才配对（比较运算的 < > 不再高亮）
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-angle-brace-type-tokens
pr: 631
claimed: 2026-12-17
files: [src/index/brace_match.rs]
---

## 要做什么

括号配对现在把 Java / Kotlin 的每个 `<` `>` 都当括号，`if (a < b && c > d)` 里的两个也会配上（FEATURES.md 里写成“和 IntelliJ 一样”，其实不一样）。IntelliJ 用 `JavaPairedBraceMatcher` / `KotlinPairedBraceMatcher`（都继承 `PairedBraceAndAnglesMatcher`）：`<` / `>` 只有在往里看到配对的另一半之前只隔着类型里能出现的记号时才算括号，`JavaBraceMatcherTest.testBinaryStatement` 断言 `3 < 4 ? 5 > 6` 不配对。照着做：

- Java 允许：空白、注释、标识符、`,`、`@`、`[`、`]`、`?`、`extends`、`super`；
- Kotlin 允许：空白、注释、标识符、`,`、`@`、`[`、`]`、`in`、`out`、`*`、`:`、`::`、`(`、`)`、`class`、`.`；
- 中间的 `<` `>` 计层数，遇到别的记号（运算符、字面量、其他关键字、字符串）就不算括号。

## 进度

- 2026-12-17：`src/index/brace_match.rs` 的 `Code::lex` 切完括号后，用 `angle_pairs` 照 `PairedBraceAndAnglesMatcher.isBrace` 检查每个 `<` / `>`：从它往里（`<` 往后、`>` 往前）一个记号一个记号地走，遇到同向的尖括号层数加一、反向的减一，减到 0 才算括号；空白和注释跳过，字符串、数字、不在上面列表里的关键字（`type_word`）和其他符号一遇到就不算。不算括号的尖括号直接从括号列表里去掉，和 IntelliJ 的 `isLBraceToken` 返回 false 一样，不进配对的栈、Move Caret to Matching Brace 也不停在上面。
  - 单测加在 `angle_brackets_pair_in_java_and_kotlin`：IntelliJ 的 `JavaBraceMatcherTest`（`ArrayList<? extends @Anno String[]>` 配、`ArrayList<String` 不配、`3 < 4 ? 5 > 6` 不配）和 `KotlinBraceMatcherTest`（`A<in T, out F, *>`、`A<T : List<@Ann(B::class) Int>>` 配）的例子，加上 `if (a < b && c > d)`、`List<String?>`、`Map<String, () -> Unit>` 不配。
  - Xvfb 实测（Ang.kt）：光标在 `if (a < b && c > d)` 的 `<` 前不再高亮；光标在 `Map<` 后面时 `<` 和最外层的 `>` 高亮。
  - 顺便在 nowinandroid 里量了常用操作的主线程 CPU（打开文件、输入带补全、格式化、撤销、文件结构、Go to Class、Find in Files），并在输入补全时用 gdb 采样：忙的都在 Xvfb 软件渲染的 Vulkan 驱动里，应用逻辑没有热点。
