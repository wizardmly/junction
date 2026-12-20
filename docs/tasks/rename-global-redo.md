---
id: rename-global-redo
title: 跨文件改名撤销后 Ctrl+Shift+Z 重做整个改名
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-global-redo
pr: 715
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/usecase/rename_symbol.rs, src/ui/file_editor/rename_in_place.rs]
---

## 要做什么

接 rename-global-undo（#712）/ rename-dialog-undo（#713）：跨文件改名后 Ctrl+Z → OK 能撤销整个改名，但之后 Ctrl+Shift+Z 什么都不做。IntelliJ 的全局命令撤销后可以重做：Redo 同样先问 “Redo Renaming … ?”（`Redo.getActionName`，标题 Redo），OK 后所有文件、文件名一起改回去，之后还能再撤销。

## 进度

### 2026-12-20

- 认领。
- 完成：
  - usecase `rename_symbol::redo(files, renamed)`：检查每个改过的文件还是撤销后的原文（否则 “Cannot redo: … has changed since the undo”，什么都不动），写回改名后的文本，再把文件改名；`redo_in_place(files, renamed, here, before, after)` 另外把在编辑器里改名的那个文件从 `before` 写回 `after`。测试 `redoes_an_undone_rename`（含重做后再撤销、撤销后改过文件时拒绝、对话框方式不改文件名）。
  - 编辑器：`global_redo` 字段，`rename_in_place::expect_redo_rename` / `redo_rename`，`input::Redo` 的 capture_action，文本等于撤销刚完成时的样子才发 `FileEditorEvent::RedoRename`。
  - 工作区：`RenamedInPlace` 加 `after`（撤销前从磁盘读，在编辑器里改名的那个文件改完时的文本），撤销成功后放进 `undone_rename`，并对那个文件的编辑器 `expect_redo_rename`；`redo_rename_in_place` 弹 “Redo {label}?”（标题 Redo），`redo_rename_now` 重做后 `retarget_tabs`、`files_changed`，放回 `renamed_in_place` 并 `expect_undo_rename`，可以继续撤销。新的改名清掉 `undone_rename`。
  - 顺手修：撤销 / 重做后编辑器被重新载入，对话框关闭时把焦点还给已经被替换掉的旧编辑器，键盘没反应；抽出 `focus_editor_after_dialog`（原来只在 Rename 对话框里用）在撤销、重做后也调用。
  - Linux Xvfb 实测：nowinandroid 的 FollowableTopic.kt 类改名 → Ctrl+Z → OK（git 干净）→ Ctrl+Shift+Z 弹 “Redo Renaming class FollowableTopic to FollowedTopic?” → OK（22 处改动、标签页 FollowedTopic.kt）→ Ctrl+Z → OK（git 干净）。
  - 没做：普通编辑和改名交错的多级全局撤销栈（IntelliJ 的 UndoManager 是完整的栈，这里只记最近一次改名）。
