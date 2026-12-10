---
id: ux-selection-inactive-window
title: 窗口不激活时编辑器里的选区照样显示（同 IntelliJ）
features: 编辑器（多光标与选区）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-selection-inactive-window
pr:
claimed: 2026-12-10
files: vendor/gpui-base/src/input/base/element.rs（几行）
---

## 要做什么

切到别的应用（或者窗口失去激活）时，编辑器里的选区、Find 的匹配高亮整个消失，回来才重新出现。原因是 vendor 输入框的 `paint` 只在 `window.is_window_active()` 时画选区。IntelliJ 的编辑器在窗口不激活时选区照样显示（只是光标不闪），比如开着选区去别的应用里对照代码。

## 进度
