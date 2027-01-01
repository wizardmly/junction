---
id: vector-asset-svg
title: New › Vector Asset：导入 SVG 生成 vector drawable
features: [项目组件]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/vector-asset-svg
pr:
claimed: 2027-01-01
files: src/domain/svg_import.rs, src/domain/svg_import/, src/ui/vector_asset_dialog.rs
---

## 要做什么

Android Studio 的 New › Vector Asset 能把本地 SVG 转成 `res/drawable` 里的 vector drawable，Junction 没有。

- 项目树 res / 模块文件夹的 New 菜单、Find Action；
- 表单：SVG 文件、Name、大小（dp）、Opacity、Auto mirroring，带预览；
- 转换：path / rect / circle / ellipse / line / polyline / polygon / g / use，transform 和 viewBox 偏移烘进 pathData，样式（属性、style、`<style>` 的简单选择器）继承；不支持的元素列出来。

Clip Art（Material 图标库）不做：要打包图标集。

## 进度
