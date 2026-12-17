---
id: ux-scroll-to-center
title: Scroll to Center（Ctrl+M，macOS ⌃L）照 IntelliJ
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-scroll-to-center
pr:
claimed: 2026-12-17
files: [src/ui/file_editor/scrolling.rs, src/ui/file_editor.rs, src/ui/keymap.rs, vendor/gpui-base/src/input/base/movement.rs]
---

## 要做什么

IntelliJ / Android Studio 的 Scroll to Center（`EditorScrollToCenter`，默认 keymap Ctrl+M，macOS ⌃L）把视图滚到光标所在行，光标不动。Junction 没有这个动作：Ctrl+M 在编辑器里什么也不做，Keymap 页和 Find Action 里也找不到。

照 IntelliJ 的 `ScrollToCenterAction` 和 `ScrollPositionCalculatorImpl.getVerticalOffset` 的 `ScrollType.CENTER`：光标行放到视图从上往下三分之一处（IntelliJ 历史上的“中心”）；视图太矮、放不下滚动边距那几行时放到正中；不超过文本的滚动范围。

## 进度
