---
id: kotlin-completion-java-super-generics
title: Kotlin 补全里 Java 父接口的成员带上类型参数，去掉重复项
features: FEATURES.md 第 7 节（代码补全）
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/kotlin-completion-java-super-generics
claimed: 2026-12-26
pr: 803
files: src/index/extensions.rs, src/infra/index_code_model.rs
---

## 要做什么

JDK 21 下 `mutableListOf("a").addF` 列出两条 `addFirst`：一条 `(e: String!)`，一条
`(e: E!)`。后者来自 `java.util.SequencedCollection`，它没带上类型参数。应该只有一条。

## 进度

2026-12-26：原因在 `extensions::value_types_of`：`java.util.List` 的父接口
`SequencedCollection` 在接收者列表里，但以不带类型参数的类名加入，`instantiate`
没东西可代入。现在先从已有类型的声明里找这个父类型（`super_of`，用
`super_types::of` 代入实参）。测试
`a_java_supertype_of_a_mapped_class_has_its_type_arguments`。窗口里实测
`MutableList<String>` 只列一条 `addFirst`。
