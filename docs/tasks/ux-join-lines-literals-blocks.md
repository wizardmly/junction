---
id: ux-join-lines-literals-blocks
title: Join Lines 合并 Java 字符串拼接、去掉单语句块的花括号
features: 编辑器 › Join Lines
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-literals-blocks
pr: 542
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs
---

## 要做什么

接着 #541，照 IntelliJ 的 Java Join Lines：
- `LiteralJoinLinesHandler`：`"a" +` + `"b"`（或 `"a"` + `+ "b"`）→ `"ab"`，光标在接口处。
- `BlockJoinLinesHandler`：`if (x) {` + `foo();` + `}` → `if (x) foo();`（`else` / `for` / `while` 同样），
  Code Style 里对应语句 Force braces 是 Always 时不合。

## 进度

- 2026-12-12：`line_edit.rs` 加 `join_literals`（上一行以闭合的字符串结尾、可带 `+`，下一行以字符串开头、上一行没 `+` 时要以 `+` 开头；`"""` 文本块不算）和 `unwrap_block`（`if` / `else` / `for` / `while` 行以 `{` 结尾、下一行一条以 `;` 结尾的语句、再下一行只有 `}`），`JoinSyntax` 加 `forced_braces`，`editing.rs` 从 Java 的 Wrapping 设置里取 Force braces。单元测试加在 `joins_comments_and_declarations`。Linux Xvfb 实测：`"Hello, " +` / `"world"` 合成 `"Hello, world"`，光标在接口处；`if (s.isEmpty()) {` / `return;` / `}` 合成 `if (s.isEmpty()) return;`。
- 没做：lambda 的单表达式块（`x -> {` / `return y;` / `}` → `x -> y`）、`} else` 前的块、Kotlin 的对应合并。
