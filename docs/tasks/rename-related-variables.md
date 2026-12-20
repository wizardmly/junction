---
id: rename-related-variables
title: 类改名后提议一起改名的变量（Rename Variables）
features: [重构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-related-variables
pr: 716
claimed: 2026-12-20
files: [src/domain/rename_variables.rs, src/domain/rename.rs, src/usecase/rename_symbol.rs, src/ui/rename_variables_dialog.rs, src/ui/rename_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

IntelliJ / Android Studio 给类改名时（对话框或在编辑器里改名完成时），会找出类型是这个类、名字里带着类名的变量和参数（`AutomaticVariableRenamer`），弹出 “Rename Variables” 对话框，列出旧名字和按 `NameSuggester` 推出的新名字（`followableTopic` → `followedTopic`，`List<FollowableTopic>` 的 `followableTopics` → `followedTopics`），勾选的和类一起改名，整个算一次改名（一次撤销）。Junction 现在只改类本身。

## 进度

### 2026-12-20

- 认领。
- 完成：
  - domain `rename_variables`：`split_words`（`NameUtilCore.splitNameIntoWordList`）、`NameSuggester`（照搬 IntelliJ 的算法，NameSuggesterTest 的 changes / suggestions 用例全部移植）、`suggest_name`（`AutomaticRenamer.suggestNameForElement`：同名返回新类名、已经以新类名结尾不动、集合类型先 `unpluralize` 再 `pluralize`）、`declared_with`（一行里类名的用处属于哪个变量：Kotlin 的 `name: …Type`（排除 `class X : Type`、类型参数上界、返回类型）和 `val/var name … = …Type…`，Java 的 `Type name` / `List<Type> names` / `Type[] names`）。`name_suggestions::pluralize` 改成 `pub(crate)` 复用。
  - domain `rename::apply_all`：多个名字一起替换（都按原文的位置），取代原来单个名字的 `apply`（只留在测试里）。
  - usecase `rename_symbol::rename_with(…, also: &[Also])` 取代 `rename`（测试里留了个同名帮手）；`related_variables(files, occurrences, old, new)` 按 IntelliJ 的排序（按名字）列出候选；`redo_in_place` 修成跳过 `here` 自己的那条 edit（变量也在这个文件里改时，重做不再报 Cannot redo）。测试 `renames_variables_along_with_their_class`、`redoes_a_rename_whose_variables_changed_its_own_file`。
  - UI `rename_variables_dialog`（新文件）：`AutomaticRenamingDialog` 的样子；OK 给出勾选的变量和新名字，关闭（Cancel / Esc / ×）给空列表。
  - 工作区 `with_related_variables`：类改名先找候选，有就弹对话框，OK 后对每个变量调 `rename_target`（和它自己的 Rename 一样找用处，只取代码里的、不是别的符号的），再交给 `finish_dialog_rename` / `finish_in_place_rename` 用 `rename_with` 一次改完；在编辑器里改名时本文件的类用处已经是新名字，按新名字的位置补进候选查找。
  - Rename 对话框：Kotlin / Java 类多一个 “Rename variables” 复选框（`RenameRequest::rename_variables`）。
- 没做：推断类型的集合不去复数；一个声明跨多行时找不到；对话框右侧的用处预览；“Rename variables” 选项不记忆；Rename tests / Rename inheritors 等其他自动改名。
