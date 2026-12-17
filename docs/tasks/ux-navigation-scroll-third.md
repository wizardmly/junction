---
id: ux-navigation-scroll-third
title: 跳转滚到视图三分之一处，照 IntelliJ 的 ScrollType.CENTER
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-navigation-scroll-third
pr:
claimed: 2026-12-17
files: [src/ui/file_editor.rs]
---

## 要做什么

Go to Line（Ctrl+G）、Go to Declaration（Ctrl+B）、Find Usages、打开文件到某行等跳转（`FileEditor::go_to` → `center_line`）在目标不在视图里时把它滚到视图正中。IntelliJ 这些跳转用 `OpenFileDescriptor` / `EditorGotoLineNumberDialog` 的 `ScrollType.CENTER`（F2 用 `CENTER_UP` / `CENTER_DOWN`），滚动位置都是 `ScrollPositionCalculatorImpl` 的 `centerPosition`：目标行在视图从上往下三分之一处（视图太矮时才放正中）。

这次只改滚到的位置：和 Scroll to Center（#637）共用 `scroll_caret_to_center`。目标已经在视图里时仍不滚（IntelliJ 的 `CENTER` 即使可见也会滚，但 F2、会话恢复等调用方对应的是 `CENTER_UP/DOWN` 或保留原滚动位置，统一改成总是滚会出错，留到以后按调用方区分）。

## 进度
