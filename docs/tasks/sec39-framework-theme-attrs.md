---
id: sec39-framework-theme-attrs
title: Drawable 预览：框架主题（android:Theme.*）里的属性值
features: 第 39 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-framework-theme-attrs
pr:
claimed: 2026-12-02
files: src/domain/android_theme.rs, src/ui/file_editor/vector_preview.rs
---

## 要做什么

FEATURES.md 第 39 节 ⬜ 行：主题的 parent 链走到框架主题（`@android:style/Theme.Material.Light`，或库主题最后的 `android:Theme.Light`）时，接着在 SDK 平台的 `data/res` 里找，`?android:attr/colorAccent` 等能画出框架主题给的颜色。

## 进度
