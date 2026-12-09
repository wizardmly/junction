---
id: ux-inspection-widget-arrows
title: 体验：编辑器右上角问题小部件加上一个 / 下一个问题箭头（照 IntelliJ）
features: "编辑器 error stripe"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-inspection-widget-arrows
pr: 447
claimed: 2026-12-09
files:
  - src/ui/file_editor/error_stripe.rs
---

## 要做什么

IntelliJ 编辑器右上角的 inspection 小部件（`EditorMarkupModelImpl` 的 status toolbar）在错误 / 警告数后面有两个按钮：Previous Highlighted Error（`GotoPreviousError`，新 UI 图标 chevronUp）和 Next Highlighted Error（`GotoNextError`，chevronDown）。`TrafficLightRenderer` 有问题时 `withNavigation(true)`，所以有错误或警告时一直显示，没有问题时隐藏。Junction 的小部件只有计数。

## 进度
