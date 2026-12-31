---
id: android-view-nested-packages
title: Android 视图里子包嵌在父包下面
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/android-view-nested-packages
pr:
claimed: 2026-12-31
files: [src/domain/android_view.rs, src/ui/project_view.rs]
---

## 要做什么

Android 视图的 kotlin+java 下每个包都平铺成一行全名。Android Studio（Compact Middle Packages 默认开）是嵌套的：`com.example.app` 下面是 `ui.theme`，只有没有文件又只含一个子包的中间包才并进子包的名字。

## 进度
