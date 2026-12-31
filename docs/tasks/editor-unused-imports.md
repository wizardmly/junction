---
id: editor-unused-imports
title: "编辑器里没用到的 import 像 AS 一样置灰"
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-unused-imports
pr: 907
claimed: 2026-12-31
files: [src/domain/imports.rs, src/domain/diagnostics.rs, src/ui/file_editor.rs, src/ui/file_editor/hover_fix.rs, src/ui/file_editor/unused_imports.rs, src/ui/file_editor/reference_colors.rs, src/ui/file_editor/problems.rs, src/ui/file_editor/fixes.rs, vendor/gpui-base/src/input/base/element.rs]
---

## 要做什么

AS 里 Kotlin / Java 文件中没用到的 import 整行置灰（`NOT_USED_ELEMENT_ATTRIBUTES`），算一个警告，悬停说明原因，Alt+Enter 可以 Optimize imports。
现在只有 Code › Inspect Code 和 Optimize Imports 认得它们，编辑器里看不出来。

## 进度

- 2026-12-31：做完。`imports::unused_import_statements` 给出每条没用 import 的字节范围（`unused_imports` 现在认 `//noinspection UnusedImport` 和 `@file:Suppress`）；`ui/file_editor/unused_imports.rs` 用装饰集合置灰（建在引用着色之前，灰色盖过它），问题走新的 `Origin::Unused`（诊断带 `UNNECESSARY` 标记，vendor 的 `element.rs` 不画波浪线，和过时删除线一样）；Alt+Enter / 悬停的 “Optimize imports” 是 `Choice::OptimizeImports`。Optimize Imports 改用 `edit_range`，撤销不再选中 import 块。用 nowinandroid、compose-samples 和几个库的源码扫过，抽查报出的都是真的没用。
- 剩下：没用到的 `*` 导入、局部变量和 private 成员置灰（另开任务）。
