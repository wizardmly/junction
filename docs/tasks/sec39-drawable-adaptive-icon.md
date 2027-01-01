---
id: sec39-drawable-adaptive-icon
title: Drawable 预览：自适应图标（`<adaptive-icon>`）
features: 第 39 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sec39-drawable-adaptive-icon
pr: 919
claimed: 2027-01-01
files: src/domain/drawable.rs
---

## 要做什么

AS 打开 `mipmap-anydpi-v26/ic_launcher.xml` 有图标预览，清单里 `@mipmap/ic_launcher` 一行也有缩略图。这里 `<adaptive-icon>` 不认识，没有预览。New Project 生成的项目自带这个文件。

## 进度

- 2027-01-01：做完。`domain::drawable` 的 `ROOTS` 加 `adaptive-icon`，固有尺寸 72 × 72，`Writer::adaptive_icon` 画两层（各向外扩四分之一，用现成的 `draw_item`）并用 `<clipPath>` 裁成圆角 8% 的方形。测试 `draws_adaptive_icons`；Linux 实测见 FEATURES.md 第 39 节。
- 没做：遮罩形状切换、monochrome（主题图标）预览。
