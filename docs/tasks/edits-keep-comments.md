---
id: edits-keep-comments
title: "Join Lines 和意图动作不把 // 后面的代码注释掉"
features: 编辑器
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/edits-keep-comments
pr: 935
claimed: 2027-01-01
files: [src/domain/line_edit.rs, src/domain/keep_comments.rs, src/domain/mod.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

- Join Lines（Ctrl+Shift+J）：行尾有 `// …` 时，下一行代码现在被接进注释里。照 IntelliJ 的 `JoinLinesHandler.convertEndComments` 先换成 `/* … */`。
- Alt+Enter 意图动作：改写结果不能丢注释，也不能把代码接到 `// …` 后面。

## 进度

- 2027-01-01：完成。
  - `domain/keep_comments.rs`：`line_comment_at_end`（跳过字符串和块注释）、`as_block`（同 IntelliJ）、`keeping`（意图结果的注释检查）。
  - `join_lines_in` 在连接前把行尾 `//` 换成块注释；两个旧测试预期（`foo() // x bar()`）本身就是这个问题，改成 IntelliJ `FunctionCallsAndAComment` 的结果。
  - `show_context_actions` 末尾过一遍 `keeping`。
  - 没做：像 IntelliJ `CommentSaver` 那样把会丢的注释挪到结果旁边（现在是不列出该意图）。快速修复（`Choice::Fix`）和 Surround / Unwrap 没走这个检查。
