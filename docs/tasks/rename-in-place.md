---
id: rename-in-place
title: Shift+F6 改局部变量和参数时在编辑器里直接改名（IntelliJ 的 in-place rename）
features: "Rename"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-in-place
pr:
claimed: 2026-12-19
files:
  - src/ui/file_editor/rename_in_place.rs
  - src/ui/workspace/files.rs
  - src/ui/rename_dialog.rs
---

## 要做什么

AS 默认（Settings › Editor › Code Editing › Refactorings › In the editor）对局部变量和参数按 Shift+F6 是在编辑器里直接改名：名字被选中，所有用处跟着一起改，Enter 完成、Esc 放弃，再按一次 Shift+F6 打开对话框（`VariableInplaceRenamer` / `InplaceRefactoring`）。Junction 一直弹对话框，而且对话框里名字没有全选，直接打字会插到名字前面。

## 进度

### 2026-12-19

- 认领。
