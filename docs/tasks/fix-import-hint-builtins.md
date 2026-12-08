---
id: fix-import-hint-builtins
title: Kotlin 内置类型和 java.lang 类不提示 Import class
features: [自动导入提示]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-import-hint-builtins
pr:
claimed: 2026-12-08
files: [src/domain/imports.rs, src/usecase/import_class.rs]
---

## 要做什么

nowinandroid 的 NavigationState.kt 里 `topLevelKeys: Set<NavKey>` 的 `Set` 上弹出 “Import class... javaslang.collection.Set?”。Kotlin 的 `Set`、`List`、`Map`、`Int`、`String` 等是编译器内置类型，默认就能用，不在任何库的 class 文件里，所以索引里找不到它们，只找到某个库里同名的类，就当成没导入。AS 不会对它们提示导入。

## 进度
