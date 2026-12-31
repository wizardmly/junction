---
id: editor-unused-imports
title: "编辑器里没用到的 import 像 AS 一样置灰"
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-unused-imports
pr:
claimed: 2026-12-31
files: [src/domain/imports.rs, src/ui/file_editor/unused_imports.rs, src/ui/file_editor/reference_colors.rs, src/ui/file_editor/problems.rs, src/ui/file_editor/fixes.rs, vendor/gpui-base/src/input/base/element.rs]
---

## 要做什么

AS 里 Kotlin / Java 文件中没用到的 import 整行置灰（`NOT_USED_ELEMENT_ATTRIBUTES`），算一个警告，悬停说明原因，Alt+Enter 可以 Optimize imports。
现在只有 Code › Inspect Code 和 Optimize Imports 认得它们，编辑器里看不出来。

## 进度
