---
id: sec39-library-color-lists
title: Drawable 预览：库里 res/color 的颜色状态列表
features: 第 39 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-library-color-lists
pr:
claimed: 2026-12-02
files: src/domain/android_theme.rs, src/ui/file_editor/vector_preview.rs, src/index/libraries.rs
---

## 要做什么

#353 的后续：主题属性解析到库里 `res/color/` 下的颜色状态列表（如 Material 3 的 `android:textColorSecondary` → `@color/m3_default_color_secondary_text`）时，照 `ColorStateList.getDefaultColor` 取默认项的颜色，带上 `android:alpha`。

## 进度
