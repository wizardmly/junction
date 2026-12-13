---
id: ux-line-comment-blank-lines
title: Comment with Line Comment 对选区里的空行照 IntelliJ 处理
features: Comment with Line Comment
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-line-comment-blank-lines
pr: 586
claimed: 2026-12-13
files: src/domain/line_edit.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ `codeInsight/commentByLine` 的 Java 用例里，按测试的代码风格设置跑，before1–6 都一致，AddSpace、AlignedWithSmartTabs、CommentUncommentDoesNotAddSpacesOnEmptyLine、UncommentRemovingSpace 四个不一致，都和空行有关。照 IntelliJ 的 `CommentByLineCommentHandler`：

- 注释多行时选区里的空行也加 `//`（第一列模式在行首，缩进模式补到最小缩进），空行不加 “Add a space” 的空格；
- 光标在空行上按 Ctrl+/ 也注释这一行；
- 取消注释后只剩空白的行清成空行。

## 进度

- 2026-12-13：`line_edit::toggle_line_comment` 的行注释分支：`commented` 只看非空行，但全是空行时算未注释（光标在空行上也能注释）；注释时空行写成 `{缩进}//`（第一列模式没有缩进，否则用缩进最浅那一行的缩进原文，Tab 加空格也照抄），不加 add_space 的空格；取消注释后行里只剩空白时清成空行。
- 对照 IntelliJ `codeInsight/commentByLine` 的 Java 数据（临时 probe，没提交），按 `JavaCommentByLineTest` 里每个用例的设置（LINE_COMMENT_AT_FIRST_COLUMN、LINE_COMMENT_ADD_SPACE）跑：单光标的 10 个全部一致（以前 6 个；AddSpace、AlignedWithSmartTabs、CommentUncommentDoesNotAddSpacesOnEmptyLine、UncommentRemovingSpace 是这次修好的）。多光标的 5 个没比。新单测 `line_comments_on_blank_lines`。
- 顺带看了 Extend Selection 的 `selectWordAction` 数据：Java / Kotlin 在 ux-java-extend-selection、ux-kotlin-extend-selection 里已经对照过（编辑器走 `java_selection` / `kotlin_selection`，不是 `selection::extend`），这次没改。
