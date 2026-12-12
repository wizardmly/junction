---
id: ux-join-lines-smart
title: Join Lines 合并注释、Java 声明和赋值
features: 编辑器 › Join Lines
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-join-lines-smart
pr:
claimed: 2026-12-12
files: src/domain/line_edit.rs, src/ui/file_editor/editing.rs
---

## 要做什么

IntelliJ 的 Join Lines（Ctrl+Shift+J）有一批 `JoinLinesHandlerDelegate`，Junction 只做了纯文本拼接：
- `CommentJoinLinesHandler`：两行 `//` 注释合成一行时去掉第二行的 `//`（`// a` + `// b` → `// a b`）；
  块注释里下一行开头的 `*` 去掉（`/** a` + ` * b` → `/** a b`）。
- `DeclarationJoinLinesHandler`（Java）：`int x;` + `x = 1;` → `int x = 1;`，光标在语句末尾。

## 进度
