---
id: ux-completion-type-icons
title: 体验：补全里的类型用 Kotlin / 抽象类 / object / 注解等各自的图标
features: "代码补全"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-type-icons
pr: 441
claimed: 2026-12-09
files:
  - vendor/gpui-component/src/input/popovers/completion_menu.rs
  - src/ui/completion.rs
  - src/ui/project_view.rs
---

## 要做什么

Android Studio 补全列表里的类型图标和 Project 窗口一样分得很细：Kotlin 的类带 Kotlin 角标，抽象类、`object`、注解类、枚举、接口各有图标（IntelliJ 的 `KotlinIconProvider`，Java 类用 Java 的图标）。Junction 的补全里所有类都是同一个普通类图标，`object` 也画成类。

## 进度

