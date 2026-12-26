---
id: java-accessor-rename
title: Java getter / setter 改名时一起改 Kotlin 里的属性写法
features: 重构 / Rename
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/java-accessor-rename
pr: 805
claimed: 2026-12-26
files: src/index/java_properties.rs, src/index/service.rs, src/usecase/rename_symbol.rs, src/domain/rename.rs, src/ui/workspace/files.rs
---

## 要做什么

- 把 Java 的 `getText()` 改成 `getTitle()` 时，Kotlin 里的 `label.text` 改成 `label.title`；改 setter 时同样改赋值的地方。新名字不再是 getter（`readText`）时，Kotlin 里改成调用 `label.readText()`。
- 照 IntelliJ 的 `RenameJavaSyntheticPropertyHandler` / `RenameSyntheticDeclarationByReferenceHandler`：在 Kotlin 的 `label.text` 上改名时，改的是 Java 的 getter 和 setter。

## 进度

`index/java_properties.rs` 的 `usages` 已经能找出这些用法（Find Usages 在用）。

2026-12-26：第一条做完。`java_properties::renamed_usages` 在 Rename 查用处时把属性写法
列进去（改 getter 时连同 setter 的赋值处）；确定新名字后 `java_properties::rewrites` 算出
改法，经 `Also::edits` 和改名在同一次写盘里完成（`files.rs` 的 `property_rewrites`）。
当前文件里有属性写法时走对话框，不在编辑器里原地改。单元测试加窗口实测。

第二条（从 Kotlin 一侧改名）另开 [kotlin-property-rename-java](kotlin-property-rename-java.md)。
