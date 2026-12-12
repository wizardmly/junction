---
id: ux-join-lines-literals-blocks
title: Join Lines 合并 Java 字符串拼接、去掉单语句块的花括号
features: 编辑器 › Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-literals-blocks
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs
---

## 要做什么

接着 #541，照 IntelliJ 的 Java Join Lines：
- `LiteralJoinLinesHandler`：`"a" +` + `"b"`（或 `"a"` + `+ "b"`）→ `"ab"`，光标在接口处。
- `BlockJoinLinesHandler`：`if (x) {` + `foo();` + `}` → `if (x) foo();`（`else` / `for` / `while` 同样），
  Code Style 里对应语句 Force braces 是 Always 时不合。

## 进度
