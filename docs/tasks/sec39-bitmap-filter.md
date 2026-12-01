---
id: sec39-bitmap-filter
title: Drawable 预览：<bitmap> 的 android:filter
features: 第 39 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-bitmap-filter
pr: https://github.com/wizardmly/junction/pull/350
claimed: 2026-12-01
files: src/domain/drawable.rs
---

## 要做什么

FEATURES.md 第 39 节 ⬜ 行 “`<bitmap>` 的 `mipMap`、`antialias`”：照 `BitmapDrawable`，`android:filter="false"` 时放大缩小不做双线性过滤（像素块）；`antialias`、`mipMap` 看预览里有没有可见差别再定。

## 进度

- 2026-12-01：
  - `BitmapDrawable` 里 `android:filter` 对应 `Paint.setFilterBitmap`（默认 true），`antialias` 对应 `Paint.setAntiAlias`，`mipMap` 对应 `Bitmap.setHasMipMap`。
  - `drawable.rs` 的 `"bitmap" | "nine-patch"` 分支：`filter="false"` 时把图片包进 `<g image-rendering="optimizeSpeed">`，预览的 SVG 渲染按最近邻缩放。测试在 `draws_bitmaps`。
  - `antialias`、`mipMap` 在预览里没有可见差别，不处理，写在 FEATURES 第 39 节。
