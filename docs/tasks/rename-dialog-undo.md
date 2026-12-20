---
id: rename-dialog-undo
title: Rename 对话框改完后 Ctrl+Z 撤销整个改名
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-dialog-undo
pr:
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/usecase/rename_symbol.rs]
---

## 要做什么

接 rename-global-undo（#712）：用 Rename 对话框改名之后，Ctrl+Z 只撤销当前文件（要撤销整个改名得点通知里的 Undo）。IntelliJ 里对话框方式的 Rename 同样是全局命令，Ctrl+Z 先问 “Undo Renaming … ?”，OK 后所有文件和文件名一起撤销。

## 进度

### 2026-12-20

- 认领。
