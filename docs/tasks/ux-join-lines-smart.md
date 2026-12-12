---
id: ux-join-lines-smart
title: Join Lines 合并注释、Java 声明和赋值
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-smart
pr: 541
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs
---

## 要做什么

IntelliJ 的 Join Lines（Ctrl+Shift+J）有一批 `JoinLinesHandlerDelegate`，Junction 只做了纯文本拼接：
- `CommentJoinLinesHandler`：两行 `//` 注释合成一行时去掉第二行的 `//`（`// a` + `// b` → `// a b`）；
  块注释里下一行开头的 `*` 去掉（`/** a` + ` * b` → `/** a b`）。
- `DeclarationJoinLinesHandler`（Java）：`int x;` + `x = 1;` → `int x = 1;`，光标在语句末尾。

## 进度

- 2026-12-12：`line_edit::join_lines_in(text, sel, JoinSyntax)`，`JoinSyntax` 带行注释前缀、块注释是不是 `*/` 结尾、是不是 Java；`join_lines` 只留给测试。注释：上一行有行注释（`has_line_comment`，跳过字符串）且下一行以前缀开头时去掉前缀和空白，用一个空格接上；上一行在块注释里（以 `/*` 或 `*` 开头、不以 `*/` 结尾）且下一行以 `*`（不是 `*/`）开头时去掉 `*`。声明：`join_declaration` 认 `类型 名字;`（`<>` 外没有逗号，没有 `=` `(` 等）和下一行的 `名字 = 值;`（不是 `==`，值里不提到这个名字，没有 `//`）。`editing.rs` 的 `join_lines` 按文件扩展名传 `JoinSyntax`。单元测试 `joins_comments_and_declarations`。Linux Xvfb 实测：`// first part` / `// second part` 合成 `// first part second part`，`int x;` / `x = 1;` 合成 `int x = 1;`，光标在 `;` 后。
- 没做：IntelliJ 的 `LiteralJoinLinesHandler`（`"a" +` / `"b"` → `"ab"`）、`BlockJoinLinesHandler`（单语句块去花括号）、`NestedIfJoinLinesHandler`、Kotlin 的对应处理；行注释合并时的右边距换行。
