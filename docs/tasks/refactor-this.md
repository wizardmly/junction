---
id: refactor-this
title: Refactor This（Ctrl+Alt+Shift+T，macOS ⌃T）弹出适用的重构
features: [代码智能]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/refactor-this
pr: 924
claimed: 2027-01-01
files: [src/ui/file_editor/refactor_this.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor.rs, src/ui/keymap.rs, src/ui/workspace/menu.rs, src/ui/workspace/search.rs]
---

## 要做什么

IntelliJ 的 `RefactoringQuickListPopupAction`：光标处弹出 “Refactor This”，列出适用的重构，数字键直接选；Extract/Introduce 一组带标题。Junction 一直没有（菜单任务里记为没做）。

## 进度

### 2027-01-01

- `ui::file_editor::refactor_this`：`available(path, text, caret)` 决定列哪些，`separator` 分组；弹窗复用 Surround With 的 `ContextActions`（`Choice::RefactorThis`），选中后派发对应 action。
- 坑：keymap 页的条目要用 IntelliJ 的 action id（`Refactorings.QuickListPopupAction`），随便填一个会让 keymap 把代码里的默认快捷键解绑。
- Linux Xvfb 实测 Kotlin：函数名上 9 项、import 行上没有 Change Signature、按 1 进入 Rename。macOS 的 ⌃T 未测。
