---
id: sec39-theme-color-lists
title: Drawable 预览：颜色状态列表里的主题属性和框架的颜色状态列表
features: "§39"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-theme-color-lists
pr:
claimed: 2026-12-02
files:
  - src/domain/android_theme.rs
  - src/ui/file_editor/vector_preview.rs
---

## 要做什么

Drawable 预览里，颜色是颜色状态列表（`res/color/x.xml`）时取它的默认颜色，并且：

- 默认项的颜色是 `?attr/…` 时按应用主题解析；
- 框架自己的 `res/color/` 状态列表（`?android:attr/textColorSecondary` → `@android:color/secondary_text_material_light`）也能解析，这样最常见的 `?attr/colorControlNormal` 着色能画对；
- 项目自己的 `res/color/` 状态列表也一样。

## 进度
