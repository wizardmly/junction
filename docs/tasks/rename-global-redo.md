---
id: rename-global-redo
title: 跨文件改名撤销后 Ctrl+Shift+Z 重做整个改名
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-global-redo
pr:
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/usecase/rename_symbol.rs, src/ui/file_editor/rename_in_place.rs]
---

## 要做什么

接 rename-global-undo（#712）/ rename-dialog-undo（#713）：跨文件改名后 Ctrl+Z → OK 能撤销整个改名，但之后 Ctrl+Shift+Z 什么都不做。IntelliJ 的全局命令撤销后可以重做：Redo 同样先问 “Redo Renaming … ?”（`Redo.getActionName`，标题 Redo），OK 后所有文件、文件名一起改回去，之后还能再撤销。

## 进度

### 2026-12-20

- 认领。
