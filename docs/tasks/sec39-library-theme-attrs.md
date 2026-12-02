---
id: sec39-library-theme-attrs
title: Drawable 预览：主题属性读库（AAR）里的主题和值
features: 第 39 节、第 32 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-library-theme-attrs
pr:
claimed: 2026-12-02
files: src/domain/android_theme.rs, src/ui/file_editor/vector_preview.rs, src/index/libraries.rs
---

## 要做什么

FEATURES.md 第 39 节 ⬜ 行 “库和框架主题（MaterialComponents 等）里的属性值”：应用主题的 parent 是库里的主题（`Theme.MaterialComponents.DayNight` 等）时，`?attr/colorPrimary` 沿 parent 进到库的 values.xml 里找，值引用的 `@color/…`、`@dimen/…` 也从库里解析。框架主题（`android:Theme.*`）不在这次范围。

## 进度
