---
id: kotlin-introduce-property
title: Kotlin 的 Introduce Property（Ctrl+Alt+F）
features: 重构
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-introduce-property
pr:
claimed: 2026-12-27
files: src/index/introduce_property.rs, src/domain/introduce_variable.rs, src/ui/file_editor.rs, src/ui/file_editor/in_place.rs
---

## 要做什么

Kotlin 文件里 Ctrl+Alt+F 现在只提示 “Introduce Field works in Java files”。照 IntelliJ 的 `KotlinIntroducePropertyHandler`：把表达式抽成类里（或文件顶层）的 `private val`，可选带初始值、带 getter、`by lazy` 三种写法，就地改名。

## 进度
