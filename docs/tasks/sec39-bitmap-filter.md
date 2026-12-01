---
id: sec39-bitmap-filter
title: Drawable 预览：<bitmap> 的 android:filter
features: 第 39 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-bitmap-filter
pr:
claimed: 2026-12-01
files: src/domain/drawable.rs
---

## 要做什么

FEATURES.md 第 39 节 ⬜ 行 “`<bitmap>` 的 `mipMap`、`antialias`”：照 `BitmapDrawable`，`android:filter="false"` 时放大缩小不做双线性过滤（像素块）；`antialias`、`mipMap` 看预览里有没有可见差别再定。

## 进度
