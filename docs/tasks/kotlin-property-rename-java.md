---
id: kotlin-property-rename-java
title: 在 Kotlin 的属性写法上改名时改 Java 的 getter 和 setter
features: 重构 / Rename
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/kotlin-property-rename-java
pr: 806
claimed: 2026-12-26
files: src/index/service.rs, src/index/java_properties.rs, src/ui/workspace/files.rs
---

## 要做什么

在 Kotlin 的 `label.text`（背后是 Java 的 `getText` / `setText`）上按 Shift+F6，照
IntelliJ 的 `RenameJavaSyntheticPropertyHandler`：输入新属性名，getter、setter 分别改成
对应的名字，Kotlin 和 Java 的用处一起改。现在这里按单词 `text` 查用处，不对。

## 进度

2026-12-26：`java_properties::property_occurrences` 在 Rename 里认出属性写法，收集
getter、setter 和属性的用处（种类 “property”，走对话框）；定了新名字后
`property_edits` 按位置算出各自的新名字（`files.rs` 的 `accessor_renames`）。以前这里按
单词查，只改 Kotlin 里的词，Java 不变。单元测试加窗口实测。
