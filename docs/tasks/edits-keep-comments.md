---
id: edits-keep-comments
title: "Join Lines 和意图动作不把 // 后面的代码注释掉"
features: 编辑器
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/edits-keep-comments
pr:
claimed: 2027-01-01
files: [src/domain/line_edit.rs, src/domain/keep_comments.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

- Join Lines（Ctrl+Shift+J）：行尾有 `// …` 时，下一行代码现在被接进注释里。照 IntelliJ 的 `JoinLinesHandler.convertEndComments` 先换成 `/* … */`。
- Alt+Enter 意图动作：改写结果不能丢注释，也不能把代码接到 `// …` 后面。

## 进度
