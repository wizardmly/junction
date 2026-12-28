---
id: completion-complete-statement
title: 补全弹窗打开时 Ctrl+Shift+Enter 先选中当前项再补全语句
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-complete-statement
pr:
claimed: 2026-12-28
files: src/ui/file_editor/editing.rs
---

## 要做什么

IntelliJ 里补全列表开着时按 Ctrl+Shift+Enter，会先插入选中的项，再执行 Complete Current Statement。现在 Junction 忽略选中项，直接给没打完的单词加分号（`text.toUpp;`）。

## 进度
