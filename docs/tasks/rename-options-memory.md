---
id: rename-options-memory
title: Rename 对话框记住选项（Rename variables / inheritors / tests、Search in comments）
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-options-memory
pr:
claimed: 2026-12-20
files: [src/settings.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

IntelliJ 的 Rename 对话框把选项存进设置（`KotlinCommonRefactoringSettings.renameVariables` / `renameInheritors`、`JavaRefactoringSettings.RENAME_TESTS`、按类 / 方法 / 字段分开的 `RENAME_SEARCH_IN_COMMENTS_FOR_*`），下次打开照上次的勾；在编辑器里改名时也按这些设置决定要不要提议改变量 / 子类 / 测试（`AutomaticRenamerFactory.isEnabled`）。Junction 现在每次都恢复默认，在编辑器里改名总是提议。

## 进度

### 2026-12-20

- 认领。
