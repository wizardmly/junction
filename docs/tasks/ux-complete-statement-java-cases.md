---
id: ux-complete-statement-java-cases
title: Complete Current Statement 对照 IntelliJ 的 Java 测试用例补漏
features: Complete Current Statement
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-java-cases
pr:
claimed: 2026-12-12
files: src/domain/complete_statement.rs, docs/FEATURES.md
---

## 要做什么

把 IntelliJ `java/java-tests/testData/codeInsight/completeStatement` 里的 Java 用例逐个跑一遍 `complete_statement::complete`（只比对结果文本和光标），挑出常见、不靠语义就能做对的几类修掉：

- 光标在块的 `}` 行：在 `}` 后开新行，不加 `;`；
- `case "x"` / `default`：补 `:` 后在下一行缩进一级；
- `if (x) return` 这种一行的分支也补 `;`；
- `int x =`：补成 `int x = |;`；
- `foo(` 后面是注释、`}` 或别的语句：补成 `foo();`；
- 类里的 `void foo`：补成方法；
- 块里最后的 `return;` / `throw …;` 已经完整时，光标跳出块（IntelliJ 的 `LeaveCodeBlockEnterProcessor`）；
- 接口里的方法补了 `;` 时光标停在 `;` 后。

## 进度
