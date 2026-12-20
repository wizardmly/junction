---
id: rename-related-inheritors
title: 类改名时提议一起改名的子类（Rename Inheritors）
features: [重构]
status: done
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
- 完成：
  - index：`hierarchy::inheritors(index, name)`（复用 Type Hierarchy 的 `subtypes` 深度遍历，只要项目里的 Kotlin / Java 类），服务 `CodeIndex::inheritors_of`；测试 `finds_every_inheritor_for_rename`。
  - UI：`rename_variables_dialog::INHERITORS`；工作区 `with_automatic_renames` 改成 Variables → Inheritors → Tests 的链，类的两步共用 `classes_step`（等索引任务 → 按 `suggest_name` 算新名字 → `choose_automatic`），前面已经选中改名的类（`also` 里同名同文件）后面不再列；`Automatic::inheritors`。
  - Rename 对话框：“Rename inheritors” 复选框（`RenameRequest::rename_inheritors`，类和接口）。
  - 顺手修（#717 的 Rename Tests）：`goto_test::tests_named_after` 只要有 `@Test` 的文件（以前 core/testing、data-test 里的 Fake / Test 辅助类也列出来）；对话框里名字不再被截断，让文件:行截断。
  - Linux Xvfb 实测见 FEATURES.md。
- 没做：按声明位置区分同名的类（子类按名字找）；IntelliJ 不深搜 Java 类（`ClassInheritorsSearch.search(aClass)` 默认也是深搜，一致）。
