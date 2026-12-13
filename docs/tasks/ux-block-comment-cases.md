---
id: ux-block-comment-cases
title: Comment with Block Comment 对照 IntelliJ 的用例补漏
features: Comment with Block Comment
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-block-comment-cases
pr:
claimed: 2026-12-13
files: src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ `codeInsight/commentByBlock` 的 Java 用例里，`line_edit::toggle_block_comment` 一个都不对。照 IntelliJ 的 `CommentByBlockCommentHandler` 改：

- 选中整行（从行首到后面某行行首）时，`/*` 和 `*/` 各占一行，缩进和代码对齐；取消时把这两行删掉；
- 选区里已有块注释时，不嵌套：在已有注释前后分段注释（`/*a*//*b*/` 这种）；
- 选区里只有块注释（中间只有空白）时，全部取消；
- 没有选区、光标在块注释里时，取消这个注释。

## 进度
