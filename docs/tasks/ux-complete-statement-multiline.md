---
id: ux-complete-statement-multiline
title: Complete Current Statement 处理跨多行的语句（括号在上面的行里打开）
features: 编辑器 › Complete Current Statement
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-complete-statement-multiline
pr: 531
claimed: 2026-12-12
files: src/domain/complete_statement.rs
---

## 要做什么

Complete Current Statement（Ctrl+Shift+Enter）现在只看光标所在的一行。语句跨多行时（`foo(a,` 换行 `    b|`），
只给 `b` 加了 `;`，变成 `b;`，括号没关；`if (a &&` 换行 `b|` 也补不出条件括号和代码块。
IntelliJ 的 smart enter 按 PSI 看整条语句：补成 `foo(a,\n    b);`、`if (a &&\n    b) {…}`。

## 进度

- 2026-12-12：做完。`src/domain/complete_statement.rs`：`statement_start` 从光标所在行往上看（最多 50 行，遇到以 `;` `{` `}` 结尾、空行、带 `//` 注释的行、注解 / 文档注释行就停），累计每行括号（`(` `[`）开闭差（`bracket_balance`，跳过字符串），取最外层还没关的括号所在行作为语句开头；`complete` 用它当 `start`，后面的处理（`condition` / `function` / `simple`）原样作用在多行文字上，换行和缩进保留。光标这行以 `(` `[` `,` 结尾或下一行接着写（`continues_statement`）时不这样，还是开新行。新测试 `statements_over_several_lines`。
- Linux Xvfb 实测：`int x = Math.max(a,` 换行 `b` 上按 Ctrl+Shift+Enter → `b);`，光标在 `;` 后。
- 剩下：光标在语句第一行、语句往下延续（IntelliJ 也会补到最后一行）；上面的行有 `//` 注释时的多行语句；`do` 补成 `do {…} while ();`。
