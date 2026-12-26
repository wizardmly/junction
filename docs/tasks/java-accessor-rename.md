---
id: java-accessor-rename
title: Java getter / setter 改名时一起改 Kotlin 里的属性写法
features: 重构 / Rename
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/java-accessor-rename
pr:
claimed: 2026-12-26
files: src/index/java_properties.rs, src/index/service.rs
---

## 要做什么

- 把 Java 的 `getText()` 改成 `getTitle()` 时，Kotlin 里的 `label.text` 改成 `label.title`；改 setter 时同样改赋值的地方。新名字不再是 getter（`readText`）时，Kotlin 里改成调用 `label.readText()`。
- 照 IntelliJ 的 `RenameJavaSyntheticPropertyHandler` / `RenameSyntheticDeclarationByReferenceHandler`：在 Kotlin 的 `label.text` 上改名时，改的是 Java 的 getter 和 setter。

## 进度

`index/java_properties.rs` 的 `usages` 已经能找出这些用法（Find Usages 在用）。
