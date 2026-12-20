---
id: class-inplace-rename
title: 类在编辑器里改名（Shift+F6 就地改名，文件一起改）
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/class-inplace-rename
pr:
claimed: 2026-12-20
files: [src/ui/workspace/files.rs]
---

## 要做什么

“在编辑器里改名”已经覆盖局部变量、参数和成员，类仍然弹 Rename 对话框。IntelliJ 的 `KotlinMemberInplaceRenameHandler`（任何有名字的 Kotlin 声明）和 Java 的 `MemberInplaceRenameHandler`（`PsiClass` 也是成员）对类同样就地改名，完成时跑完整的 Rename，文件名和类同名时一起改名（`RenameKotlinClassifierProcessor.prepareRenaming`、Java 的类改名）。

## 进度

### 2026-12-20

- 认领。
