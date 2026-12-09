---
id: ux-inspection-widget-arrows
title: 体验：编辑器右上角问题小部件加上一个 / 下一个问题箭头（照 IntelliJ）
features: "编辑器 error stripe"
status: done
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

- 2026-12-09：做完。`ui/file_editor/error_stripe.rs` 的 `render_traffic_light`：外层改成不可点的容器，里面是原来的计数（点击开 Problems）和两个箭头按钮（`CHEVRON_UP` / `CHEVRON_DOWN`，点击调用 `goto_error(false / true)`，和 F2 / Shift+F2 同一条路）；只在有错误或警告时显示，和 IntelliJ `TrafficLightRenderer` 的 `withNavigation(true)` 一致。Linux 实测见 FEATURES.md。剩下：lens 代码预览、高亮级别菜单。
