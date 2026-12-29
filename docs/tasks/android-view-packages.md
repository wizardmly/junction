---
id: android-view-packages
title: Android 视图的包节点可以右键操作，重命名包时引用一起改
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/android-view-packages
pr:
claimed: 2026-12-29
files: [src/ui/project_view.rs, src/ui/file_menus.rs, src/ui/workspace/files.rs, src/index/package_rename.rs, src/index/service.rs, src/infra/project_files.rs]
---

## 要做什么

Android 视图里的包节点（以及资源的多份分组节点）现在没有右键菜单，也按不了 Delete、New。重命名源码目录只改目录名，package 声明和 import 不跟着改。照 Android Studio：这些节点按对应目录 / 文件操作；重命名包时 package 声明、import、全限定名、清单里的类名一起改，各 source set 的目录一起移。

## 进度
