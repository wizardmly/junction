---
id: completion-complete-statement
title: 补全弹窗打开时 Ctrl+Shift+Enter 先选中当前项再补全语句
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-complete-statement
pr: 836
claimed: 2026-12-28
files: src/ui/file_editor/editing.rs
---

## 要做什么

IntelliJ 里补全列表开着时按 Ctrl+Shift+Enter，会先插入选中的项，再执行 Complete Current Statement。现在 Junction 忽略选中项，直接给没打完的单词加分号（`text.toUpp;`）。

## 进度

- 2026-12-28：完成。`editing.rs` 的 `complete_statement` 在补全列表开着时先用 `route_overlay_action` 把 Enter 交给列表，再 `defer_in` 执行补全语句（列表在本次按键处理完后才插入）。vendor `completions.rs` 加了 `is_completion_list_open`（不含代码操作菜单）。Linux 虚拟桌面实测：方法补成 `text.toUpperCase();`，`if (text.isEmp` 补成带代码块的 `if (text.isEmpty()) {}`。
