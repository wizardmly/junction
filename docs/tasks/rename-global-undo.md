---
id: rename-global-undo
title: 在编辑器里改名跨文件后，Ctrl+Z 撤销整个改名
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-global-undo
pr: 712
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs, src/usecase/rename_symbol.rs]
---

## 要做什么

在编辑器里改名（成员、类）改到了别的文件后，Ctrl+Z 只撤销当前文件，别的文件和改过的文件名不动。IntelliJ 把它当全局命令：Ctrl+Z 先问 “Undo Renaming class A to B?”（`UndoRedo.askUser`，标题 Undo，OK / Cancel），确定后所有文件和文件名一起撤销；别的文件在这之后又改过时不能撤销。

## 进度

### 2026-12-20

- 认领。
- 做完。`FileEditorEvent::RenamedInPlace` 带上改名前的全文 `before`；工作区 `rename_elsewhere` 改完别的文件后记下 `RenamedInPlace { path, before, label, files, renamed }`（`renamed_in_place` 字段），并调编辑器的 `expect_undo_rename` 记下此刻的文本。编辑器 capture `input::Undo`：文本还等于那时的文本时发 `FileEditorEvent::UndoRename`，不走普通撤销。工作区弹 “Undo Renaming {kind} {old} to {new}?”，OK 后 `rename_symbol::undo_in_place`（先按 `undo` 还原别的文件和文件名，别的文件改过就整个拒绝，再把这个文件写回 `before`），`retarget_tabs` 换回旧文件，`files_changed` 重新载入。
- 测试 `undoes_a_rename_made_in_the_editor`；Linux Xvfb 实测 nowinandroid。
- 顺手更正 class-inplace-rename 写的实测数字（是 21 个文件，不是 10 个）。
- 剩下：Redo；对话框方式的 Rename 的 Ctrl+Z（现在靠通知里的 Undo 按钮）。
