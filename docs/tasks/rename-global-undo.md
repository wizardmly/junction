---
id: rename-global-undo
title: 在编辑器里改名跨文件后，Ctrl+Z 撤销整个改名
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-global-undo
pr:
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs, src/usecase/rename_symbol.rs]
---

## 要做什么

在编辑器里改名（成员、类）改到了别的文件后，Ctrl+Z 只撤销当前文件，别的文件和改过的文件名不动。IntelliJ 把它当全局命令：Ctrl+Z 先问 “Undo Renaming class A to B?”（`UndoRedo.askUser`，标题 Undo，OK / Cancel），确定后所有文件和文件名一起撤销；别的文件在这之后又改过时不能撤销。

## 进度

### 2026-12-20

- 认领。
