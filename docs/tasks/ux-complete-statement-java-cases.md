---
id: ux-complete-statement-java-cases
title: Complete Current Statement 对照 IntelliJ 的 Java 测试用例补漏
features: Complete Current Statement
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-java-cases
pr: 579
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

- 2026-12-12：测法：把 IntelliJ `java/java-tests/testData/codeInsight/completeStatement` 的 `X.java` / `X_after.java` 导出到一个目录，临时写一个 `#[ignore]` 测试逐个调用 `complete(ImportStyle::Java, …, "    ")`，按“完全一致 / 去掉空白后一致 / 不一致”分类（这个探针没有提交）。改之前 56 / 21 / 72，改之后 72 / 26 / 51，原来一致的没有变坏。
- 改动都在 `src/domain/complete_statement.rs`：
  - `statement`：只有 `}` 的行 → `new_line_after`；类里没有括号的 `void foo` → `void foo(|) {}`。
  - `body`：一行分支（`if (x) return`）也按 `needs_semicolon` 补 `;`，改了就光标停在末尾。
  - `function`：Java 不带方法体的声明补了 `;` 时光标停在 `;` 后（IntelliJ `AfterSemicolonEnterProcessor` 对 `PsiMethod`）。
  - `simple`：新 `label`（`SwitchLabelColonFixer`：补 `:` 后下一行缩进一级；同一 switch 别的 `case` 用 `->` 时补 ` -> {` 块）；`trailing_assignment`（`x =` → `x = |;`）；`returns_value`（往上找方法头，非 void 时 `return` → `return|;`，lambda 里不管）；`leave_block`（`LeaveCodeBlockEnterProcessor`：`return` / `throw` 已完整且下一行就是外层块的 `}` 时光标跳出块）；Java 行末的 `(` / `[` 不再只开新行，交给 `close_open` 补上。
  - `statement_end`：往下找时遇到注释行、或往下看的第一行就是一条完整语句 / 块（`foo(|` 换行 `bar();`）时，语句就只是光标这行。
  - `continues_statement`：`//`、`/*` 开头的行不算接着写（以前因为 `/` 被当成运算符）。
- 原有单测改了期望：`case 1|` 现在补成 `case 1:` 加缩进的新行；接口里 `void run(|` 补完光标停在 `;` 后（完整的 `void run();|` 照旧开新行）。新单测 `java_cases_after_intellij`。
- 剩下没做（51 个）：要重新格式化的（`for(;;)` 的空格、`else if` 的格式）、要语义的（三元运算符补 `:`、lambda 体、数组初始化、`new` 表达式、switch 表达式）、Javadoc 和注释里的、下一行大括号风格（`if (x)` 换行 `{`）、一行两条语句。
- Linux Xvfb 实测：`case 1|` 补成 `case 1:` 并在下一行缩进；`return a;|` 后面是 `}` 时光标跳到 `}` 下面的新行；`}|` 行在后面开新行。
