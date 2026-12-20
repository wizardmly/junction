---
id: rename-dialog-undo
title: Rename 对话框改完后 Ctrl+Z 撤销整个改名
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-dialog-undo
pr: 713
claimed: 2026-12-20
files: [src/ui/workspace/files.rs, src/usecase/rename_symbol.rs]
---

## 要做什么

接 rename-global-undo（#712）：用 Rename 对话框改名之后，Ctrl+Z 只撤销当前文件（要撤销整个改名得点通知里的 Undo）。IntelliJ 里对话框方式的 Rename 同样是全局命令，Ctrl+Z 先问 “Undo Renaming … ?”，OK 后所有文件和文件名一起撤销。

## 进度

### 2026-12-20

- 认领。
- 做完。对话框的 apply 成功后，当前标签页的文件在改动的文件里时，调它（重新载入后的编辑器）的 `expect_undo_rename`，并记下 `RenamedInPlace { before: None, .. }`；`before` 改成 `Option`，`undo_rename_now` 在 None 时用 `rename_symbol::undo`（对话框的改动里已经包含当前文件）。通知里的 Undo 按钮用过后清掉这条记录。`Renamed` 加了 `Clone`。
- Linux Xvfb 实测 nowinandroid（Shift+F6 两次打开对话框，`isFollowed` → `followed`，Refactor，Ctrl+Z → OK）。
- 剩下：Redo。
