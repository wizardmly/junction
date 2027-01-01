---
id: refactor-this
title: Refactor This（Ctrl+Alt+Shift+T，macOS ⌃T）弹出适用的重构
features: [代码智能]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/refactor-this
pr:
claimed: 2027-01-01
files: [src/ui/file_editor/refactor_this.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

IntelliJ 的 `RefactoringQuickListPopupAction`：光标处弹出 “Refactor This”，列出适用的重构，数字键直接选；Extract/Introduce 一组带标题。Junction 一直没有（菜单任务里记为没做）。

## 进度
