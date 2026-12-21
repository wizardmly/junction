---
id: rename-options-memory
title: Rename 对话框记住选项（Rename variables / inheritors / tests、Search in comments）
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-options-memory
pr: 719
claimed: 2026-12-20
files: [src/settings.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

IntelliJ 的 Rename 对话框把选项存进设置（`KotlinCommonRefactoringSettings.renameVariables` / `renameInheritors`、`JavaRefactoringSettings.RENAME_TESTS`、按类 / 方法 / 字段分开的 `RENAME_SEARCH_IN_COMMENTS_FOR_*`），下次打开照上次的勾；在编辑器里改名时也按这些设置决定要不要提议改变量 / 子类 / 测试（`AutomaticRenamerFactory.isEnabled`）。Junction 现在每次都恢复默认，在编辑器里改名总是提议。

## 进度

### 2026-12-20

- 认领。

### 2026-12-21

- `DiffSettings` 加 `rename_variables` / `rename_inheritors` / `rename_tests`（默认 true）和 `rename_comments_class` / `_method` / `_field`（默认 false），键 `diff_rename_*`。
- `rename_dialog.rs`：打开时从设置读（`comments_setting` 按符号种类选类 / 方法 / 字段那一份），Refactor 和 Preview 时 `remember` 存回（没变不写）。
- `files.rs` 的 `rename_elsewhere`：编辑器里改名完成时 `Automatic` 的三个开关读设置。
- Linux Xvfb 实测：TopicsRepository 对话框勾 Search in comments、取消 Rename variables → Preview → 再打开照旧，settings.conf 里 `diff_rename_variables=false`、`diff_rename_comments_class=true`；编辑器里改名回车直接到 Rename Inheritors。
- 没做：设置页里没有这些选项（IntelliJ 也只在对话框里改）。
