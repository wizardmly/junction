---
id: ux-fill-paragraph-disabled
title: 不是纯文本文件时 Edit › Fill Paragraph 置灰（同 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fill-paragraph-disabled
pr: 488
claimed: 2026-12-10
files: src/ui/file_editor/editing.rs, src/ui/workspace/menu.rs（几行）
---

## 要做什么

Fill Paragraph 只在纯文本文件里起作用（上一个任务 ux-edit-fill-paragraph），但在 Kotlin / Java 等文件里 Edit 菜单项仍然可点，点了什么也不发生。IntelliJ 的 `FillParagraphAction.isValidForFile` 在没有 `ParagraphFillHandler` 的文件类型里让它不可用，主菜单里显示成灰色。

## 进度

- 2026-12-10：
  - `FileEditor::can_fill_paragraph`（`.txt` 或没有扩展名），动作和菜单共用；Edit 菜单里当前编辑器不是纯文本文件时 Fill Paragraph 置灰。
  - `cargo test` 978 个全过。Linux 实测（Xvfb）：打开 Main.kt 时 Edit 菜单里 Fill Paragraph 是灰的，切到 notes.txt 后可用。
