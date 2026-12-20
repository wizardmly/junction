---
id: rename-related-inheritors
title: 类改名时提议一起改名的子类（Rename Inheritors）
features: [重构]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-related-inheritors
pr:
claimed: 2026-12-20
files: [src/index/service.rs, src/ui/rename_variables_dialog.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

接 rename-related-variables（#716）/ rename-related-tests（#717）：IntelliJ 给 Kotlin / Java 类或接口改名时，还会找出它的所有子类和实现（`AutomaticInheritorRenamer` / `InheritorRenamer`，`ClassInheritorsSearch` 深度搜索），名字按 `NameSuggester` 跟着变的（`TopicsRepository` → `SubjectsRepository` 时 `OfflineFirstTopicsRepository` → `OfflineFirstSubjectsRepository`）列在 “Rename Inheritors” 对话框里，勾选的连同用处和文件一起改。顺序同 Kotlin 插件注册的顺序：Variables、Inheritors、Tests。Rename 对话框里对应 “Rename inheritors” 选项（默认勾上）。

## 进度

### 2026-12-20

- 认领。
