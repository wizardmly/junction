---
id: reformat-comment-spacing
title: Reformat Code 保留注释前的空格（对齐的行尾注释不再被压成一个空格）
features: 编辑器代码分析
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reformat-comment-spacing
pr: 835
claimed: 2026-12-28
files: src/domain/reformat.rs
---

## 要做什么

IntelliJ 的格式化保留代码和注释之间原有的空格（Java：`createSpacing(0, Integer.MAX_VALUE, …)`；Kotlin：行尾注释至少一个空格，多的保留）。现在 Junction 把它们压成一个空格，对齐好的行尾注释会被打乱。

## 进度

- 2026-12-28：完成。`domain/reformat.rs` 的 `normalize` 在每行注释开头调用 `comment_spacing`，把前面的空白换回原样（所有运算符分支之后也生效）。依据：`JavaSpacePropertyProcessor` 的 `createSpacing(0, Integer.MAX_VALUE, …)`、`kotlinSpacingRules.kt` 的 `commentSpacing`，以及测试数据 `DanglingComments.after.kt`。`spacing` 测试里原来期望压成一个空格的那条断言改成了保留。
- Groovy（`.gradle`）保持原来的行为。
