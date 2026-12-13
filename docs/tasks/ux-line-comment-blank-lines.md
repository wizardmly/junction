---
id: ux-line-comment-blank-lines
title: Comment with Line Comment 对选区里的空行照 IntelliJ 处理
features: Comment with Line Comment
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-line-comment-blank-lines
pr:
claimed: 2026-12-13
files: src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ `codeInsight/commentByLine` 的 Java 用例里，按测试的代码风格设置跑，before1–6 都一致，AddSpace、AlignedWithSmartTabs、CommentUncommentDoesNotAddSpacesOnEmptyLine、UncommentRemovingSpace 四个不一致，都和空行有关。照 IntelliJ 的 `CommentByLineCommentHandler`：

- 注释多行时选区里的空行也加 `//`（第一列模式在行首，缩进模式补到最小缩进），空行不加 “Add a space” 的空格；
- 光标在空行上按 Ctrl+/ 也注释这一行；
- 取消注释后只剩空白的行清成空行。

## 进度
