---
id: ux-block-comment-cases
title: Comment with Block Comment 对照 IntelliJ 的用例补漏
features: Comment with Block Comment
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-block-comment-cases
pr: 582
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

- 2026-12-13：`line_edit::toggle_block_comment` 照 `CommentByBlockCommentHandler` 重写。先试 `uncomment_blocks`：选区只由块注释组成（中间只有空白），或没有选区、光标在注释里（`start <= caret <= end`）时去掉这些注释，单独占一行的 `/*` / `*/` 连行一起删。否则：空选区插入 `/**/`；整行选区且里面没有注释时 `{indent}/*\n…{indent}*/\n`（取非空行最浅的缩进）；其余情况用新的 `block_comments_in` 找出选区里已有的注释，把它们之间的非空白段各自包起来。新单测 `block_comments_after_intellij`。
- 对照 IntelliJ 的 `commentByBlock` 数据（临时 probe，没提交）：before1–5 一致；Ideadev27995 IntelliJ 把分段拆到不同行，这里不拆（probe 里 `<caret><selection>` 的偏移也算错了，没再追）。`commentByLine` 里 before5、AddSpace、AlignedWithSmartTabs 等不一致的都依赖代码风格设置，留给以后。
- 剩下：多光标时的块注释（IntelliJ 每个光标各自处理，这里通过 `edit_each` 已经是每个光标各自处理，但没按 IntelliJ 数据比）；行注释那几个依赖设置的用例。
