---
id: rename-in-place
title: Shift+F6 改局部变量和参数时在编辑器里直接改名（IntelliJ 的 in-place rename）
features: "Rename"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-in-place
pr: 693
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
- 完成。`src/ui/file_editor/rename_in_place.rs`：`rename_in_place(name, occurrences)` 把各处（行、UTF-16 列）换成字节范围，核对每处还是这个名字（不是就返回 false，走对话框），光标所在的那处排第一，用 live template 的 `Session`（一个变量、多处副本）开始编辑，记下原文和原名（`RenameInPlace`）。`rename_enter` 校验 `domain::rename::check_name`，不合法 `revert_rename`（按前后缀算一次编辑恢复原文）并提示；`rename_escape` 恢复；`rename_element`（Shift+F6）在改名中调 `rename_with_dialog`：恢复后发 `FileEditorEvent::Rename { dialog: true }`。
- `Workspace::rename_symbol` 多了 `dialog` 参数：拿到 `RenameTarget` 后，kind 是 variable / parameter、所有出现都在当前文件的代码里（没有 `other`）、设置 `refactor_in_editor` 开着、当前编辑器是这个文件时，交给编辑器在原处改名；否则照旧开对话框。`start_template_with_lookup` 清掉 `renaming`。
- `rename_dialog::open`：打开时名字全选。
- 剩下：IntelliJ 改名时弹出的候选名字 lookup；类 / 方法 / 属性的 in-place 改名（`MemberInplaceRenamer`：本文件里原处改，完成时再改其他文件，带 “Press Shift+F6 to show dialog” 提示和选项弹窗）。
