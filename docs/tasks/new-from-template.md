---
id: new-from-template
title: Project 窗口 New 菜单：Kotlin 类、Java 类、资源文件模板
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/new-from-template
pr:
claimed: 2026-12-30
files: [src/domain/new_file.rs, src/ui/new_file_dialog.rs, src/ui/file_menus.rs, src/ui/project_view.rs]
---

## 要做什么

Project 窗口的 New 现在只有 File / Directory。Android Studio 里常用的是：

- 源码目录：New › Kotlin Class/File（名字 + Class / File / Interface / … 列表，名字带 `.` 时建子包）、New › Java Class；
- `res` 下：Layout / Values / Drawable Resource File；
- Android 视图里 `res` 的类型节点（layout、values…）现在没有右键菜单。

模板照 IntelliJ 的 `fileTemplates/internal`。

## 进度
