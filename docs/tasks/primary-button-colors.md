---
id: primary-button-colors
title: 对话框默认按钮蓝底黑字、悬停变白
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/primary-button-colors
pr: 892
claimed: 2026-12-30
files: [src/theme.rs]
---

## 要做什么

`theme::apply` 只设了 `primary` / `button_primary`，前景色和悬停、按下色还是组件库默认值：Settings 等对话框的 OK 按钮文字发黑，鼠标移上去整个变白。勾选框的勾同样发黑。照 AS New UI：蓝底白字，悬停不变白。

## 进度

- 2026-12-30：`theme::apply` 补设 `primary_hover` / `primary_active` / `primary_foreground` 和四个 `button_primary*`。Linux Xvfb 实测深色、浅色的 Settings 对话框。Windows 未实测。
