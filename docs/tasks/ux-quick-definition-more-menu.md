---
id: ux-quick-definition-more-menu
title: Quick Definition 弹窗的 ⋮ 菜单（Edit Source、Open in Find Tool Window）和 F4
features: Quick Definition（Ctrl+Shift+I，macOS ⌘Y）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-definition-more-menu
pr:
claimed: 2026-12-11
files: src/ui/file_editor/quick_definition.rs, src/ui/file_editor.rs（一个事件）, src/ui/workspace/files.rs（几行）
---

## 要做什么

IntelliJ 的 Quick Definition 弹窗（`ImplementationViewComponent`）标题栏右边有个 ⋮（`createGearActionButton`），里面是 Edit Source（F4 和 Enter）和 Open in Find Tool Window（`couldPinPopup` 为真时，把各个声明放进 Find 工具窗口，标签页叫 “Definition of 名字”）。Junction 的弹窗只有 Enter。

## 进度
