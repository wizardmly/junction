---
id: ux-join-lines-when-entries
title: Kotlin Join Lines 合并 when 分支、去掉多余的尾逗号
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-when-entries
pr: 547
claimed: 2026-12-12
files: src/domain/line_edit.rs
---

## 要做什么

照 Kotlin 插件的 `JoinWhenEntryHandler`：`when` 里相邻两个一行写完的分支，右边表达式相同时合成一个分支
（有主语 `when (x)` 用 `, `，没有主语用 ` || `），不同或下一个是 `else` 时用 `; ` 连接。照
`JoinWithTrailingCommaHandler`：合并后括号里的内容变成一行时，去掉多余的尾逗号（`foo(a, b,` + `)` → `foo(a, b)`）。

## 进度

- 2026-12-12：做完。`src/domain/line_edit.rs` 新增 `when_entries`（在 `smart_join` 的 Kotlin 分支里）、`when_subject`（往上找最内层还没关的
  `{`，是 `when` 时返回有没有主语）、`arrow_at`（括号和字符串外的 `->`）、`redundant_trailing_comma`（左边行以 `,` 结尾、下一行以
  `)` / `]` 开头、对应的左括号就在左边这行）。合并分支时光标在分支开头，`; ` 连接时光标在 `;` 后，尾逗号去掉后光标在右括号前，
  都和 IntelliJ 一样。两行有注释时不处理，走原来的注释连接。
  单元测试在 `joins_comments_and_declarations`；Linux Xvfb 实测有主语的 `when` 合并分支、`listOf(1, 2,` + `)`。
