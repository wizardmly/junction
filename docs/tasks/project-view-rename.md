---
id: project-view-rename
title: 项目视图里重命名资源文件和类文件时，资源名、类名和引用一起改
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/project-view-rename
pr:
claimed: 2026-12-29
files: [src/index/resource_rename.rs, src/index/service.rs, src/domain/rename.rs, src/usecase/rename_symbol.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs, src/ui/rename_dialog.rs]
---

## 要做什么

现在项目视图里重命名 `res/drawable/ic_x.xml`、`res/layout/a.xml` 这类文件只改文件名，`R.drawable.ic_x`、`@layout/a`、ViewBinding 类名都不跟着改，项目直接编译不过；代码里 Shift+F6 改这类资源提示不支持。重命名和类同名的 `.java` / `.kt` 文件也不改类名（Java 会编译不过）。照 Android Studio：这些重命名走 Rename 重构，文件和引用一起改。

## 进度
