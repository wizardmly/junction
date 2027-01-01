---
id: sec39-drawable-adaptive-icon
title: Drawable 预览：自适应图标（`<adaptive-icon>`）
features: 第 39 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-drawable-adaptive-icon
pr:
claimed: 2027-01-01
files: src/domain/drawable.rs
---

## 要做什么

AS 打开 `mipmap-anydpi-v26/ic_launcher.xml` 有图标预览，清单里 `@mipmap/ic_launcher` 一行也有缩略图。这里 `<adaptive-icon>` 不认识，没有预览。New Project 生成的项目自带这个文件。

## 进度
