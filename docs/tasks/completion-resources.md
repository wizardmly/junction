---
id: completion-resources
title: Kotlin / Java 里 `R.`、`R.string.`、`android.R.` 的资源补全
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-resources
pr:
claimed: 2026-12-30
files: [src/domain/resource_completion.rs, src/ui/completion.rs]
---

## 要做什么

Android Studio 里 `R.` 列资源类，`R.string.` 等列资源名（类型 `Int`）。Junction 现在什么都不列。
包括 `import a.b.R as fooR` 的别名、按模块命名空间取资源、没导入时补上 import、`android.R.`。

## 进度
