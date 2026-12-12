---
id: ux-complete-statement-first-line
title: Complete Current Statement 在多行语句的第一行 / 中间行
features: Complete Current Statement
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-first-line
pr: 577
claimed: 2026-12-12
files: src/domain/complete_statement.rs, docs/FEATURES.md
---

## 要做什么

光标在一条跨多行语句的第一行或中间行（`foo(a,|` 换行 `    b)`、`foo()|` 换行 `    .bar()`、`if (a &&|` 换行 `    b) {`）按 Ctrl+Shift+Enter 时，现在只在光标下面开新行。IntelliJ 是把整条语句一起补（`JavaSmartEnterProcessor` 的 fixer 作用在整条语句的 PSI 上），补完光标停在语句末尾（`AfterSemicolonEnterProcessor`），没什么可补时在语句末尾开新行（`plainEnter`）。照这个做。

## 进度

- 2026-12-12：`complete_statement::complete` 在光标行往下延续时（行末是 `(` `[` `,` `.` `=` `&&` `||` `+` `-`，或下一行以 `.` `)` `+` 等开头）用新的 `statement_end` 往下找语句结尾：一直包含括号还没关、上一行以运算符结尾、下一行接着写的行，到括号关上的那行；空行、`}` 开头的行、文件末尾也算结尾（括号没关时在那里补上）。找不清时（中间有 `//` 注释、括号没关就遇到以 `;` `{` `}` 结尾的行，比如 lambda 块）返回 `None`，只在光标下开新行。找到后从 `statement_start`（上面没关的括号所在行）到结尾整条交给原来的补全逻辑（拆成 `complete_range`），所以条件、方法声明、`;` 都照旧补。
- 没什么可补时：Java 在语句末尾开新行（IntelliJ `JavaSmartEnterProcessor.doEnter` 先由 `AfterSemicolonEnterProcessor` 把光标移到语句末尾再 `plainEnter`）；Kotlin 的 `KotlinPlainEnterProcessor` 在光标处 `plainEnter`，所以 Kotlin 退回只看光标行。判断“没改东西”是看结果是否只在语句后面插了空白。
- 原来的单测 `foo(a,` / `    b|` / `    );` 期望在 `b` 下开新行，现在照 IntelliJ 改成在 `);` 后开新行。新单测 `statements_going_on_below`。
- `ends_open` 排除了 `++` / `--`，避免 `i++|` 被当成往下延续。
- Linux Xvfb 实测：`foo(a,|` 换行 `b)` 按 Ctrl+Shift+Enter 补成 `b);` 光标在 `;` 后；`b);` 已完整时在它下面开新行。
