---
id: android-view-test-manifest
title: Android 视图里测试源集的清单和资源标上源集名
features: [M2]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/android-view-test-manifest
pr:
claimed: 2026-12-31
files: src/domain/android_view.rs
---

## 要做什么

有 `src/androidTest/AndroidManifest.xml` 时，Android 视图的 manifests 里是两个一样的 `AndroidManifest.xml`。Android Studio 对 main 以外源集的清单和资源都在名字后灰字标源集名（`AndroidManifestFileNode` / `AndroidResFileNode`），测试源集也要标。

## 进度
