---
id: fix-import-hint-builtins
title: Kotlin 内置类型和 java.lang 类不提示 Import class
features: [自动导入提示]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-import-hint-builtins
pr: 432
claimed: 2026-12-08
files: [src/domain/imports.rs, src/usecase/import_class.rs]
---

## 要做什么

nowinandroid 的 NavigationState.kt 里 `topLevelKeys: Set<NavKey>` 的 `Set` 上弹出 “Import class... javaslang.collection.Set?”。Kotlin 的 `Set`、`List`、`Map`、`Int`、`String` 等是编译器内置类型，默认就能用，不在任何库的 class 文件里，所以索引里找不到它们，只找到某个库里同名的类，就当成没导入。AS 不会对它们提示导入。

## 进度

- 2026-12-08：`domain::imports` 新增 `is_implicit_type(style, name)`，两张表：`KOTLIN_BUILTINS`（编译器内置类型、数组、集合接口，`kotlin` / `kotlin.collections` / `kotlin.text` / `kotlin.jvm` 里常用的类型别名和注解）和 `JAVA_LANG`（Kotlin 文件也默认导入）。`usecase::import_class::candidates` 在查索引前先看它（按 `implicit_packages` 里有没有 `kotlin` 判断语言），所以自动导入提示和 Alt+Enter 的 Import class 都不再给它们。实测（Xvfb、nowinandroid）：NavigationState.kt 第 45 行光标停在 `Set` 上不再弹提示。
- 没做：表是手写的常用名，不是从 kotlin-stdlib 的 builtins 读出来的；少见的内置名字（比如 `KProperty`）不在表里时仍可能误提示。
