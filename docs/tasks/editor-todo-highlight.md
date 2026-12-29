---
id: editor-todo-highlight
title: 编辑器里高亮 TODO 注释并在错误条上打标记
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-todo-highlight
pr:
claimed: 2026-12-29
files: src/domain/todo.rs, src/ui/file_editor/todo_marks.rs, src/ui/file_editor.rs, src/ui/file_editor/error_stripe.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 在编辑器里把注释中的 `TODO` / `FIXME` 项画成 `TODO_DEFAULT_ATTRIBUTES`（深色 8BB33D、浅色 008DDE，斜体），多缩进一级的后续注释行算同一项（`IndexPatternSearcher.findContinuation`），错误条上打标记，悬停显示内容。现在编辑器里 TODO 注释和普通注释一样是灰色。照着做。

## 进度
