---
id: ux-column-mode-shift-click
title: 列选择模式里 Shift+点击扩展块（同 IntelliJ）
features: 自定义标题栏（Edit 菜单）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-column-mode-shift-click
pr:
claimed: 2026-12-10
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Edit › Column Selection Mode（任务 ux-column-selection-mode）打开后，拖动和 Shift+方向键选出矩形块，但 Shift+点击还是按普通方式从光标连续选到点击处。IntelliJ 在列选择模式里 Shift+点击（和 Shift+拖动）是把块从锚点扩到点击处；拖出来的块也能接着用 Shift+方向键伸缩。

## 进度
