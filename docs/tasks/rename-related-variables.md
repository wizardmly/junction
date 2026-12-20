---
id: rename-related-variables
title: 类改名后提议一起改名的变量（Rename Variables）
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-related-variables
pr:
claimed: 2026-12-20
files: [src/domain/rename_variables.rs, src/domain/rename.rs, src/usecase/rename_symbol.rs, src/ui/rename_variables_dialog.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

IntelliJ / Android Studio 给类改名时（对话框或在编辑器里改名完成时），会找出类型是这个类、名字里带着类名的变量和参数（`AutomaticVariableRenamer`），弹出 “Rename Variables” 对话框，列出旧名字和按 `NameSuggester` 推出的新名字（`followableTopic` → `followedTopic`，`List<FollowableTopic>` 的 `followableTopics` → `followedTopics`），勾选的和类一起改名，整个算一次改名（一次撤销）。Junction 现在只改类本身。

## 进度

### 2026-12-20

- 认领。
