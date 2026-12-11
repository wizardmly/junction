---
id: ux-quick-definition-more-menu
title: Quick Definition 弹窗的 ⋮ 菜单（Edit Source、Open in Find Tool Window）和 F4
features: Quick Definition（Ctrl+Shift+I，macOS ⌘Y）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-definition-more-menu
pr: 494
claimed: 2026-12-11
files: src/ui/file_editor/quick_definition.rs, src/ui/file_editor.rs（一个事件）, src/ui/workspace/files.rs（几行）
---

## 要做什么

IntelliJ 的 Quick Definition 弹窗（`ImplementationViewComponent`）标题栏右边有个 ⋮（`createGearActionButton`），里面是 Edit Source（F4 和 Enter）和 Open in Find Tool Window（`couldPinPopup` 为真时，把各个声明放进 Find 工具窗口，标签页叫 “Definition of 名字”）。Junction 的弹窗只有 Enter。

## 进度

- 2026-12-11：
  - `quick_definition::more`：标题栏右边的 ⋮（`MORE_VERTICAL`），菜单里 Edit Source（铅笔图标，打开当前这页的声明）和 Open in Find Tool Window（Find 图标）；⋮ 和对话框的关闭按钮之间留了空。
  - 弹窗里按 F4 和 Enter 一样打开源码（IntelliJ 的 `CommonShortcuts.getEditSource()`）。
  - Open in Find Tool Window：关掉弹窗，发 `FileEditorEvent::ShowItems`，工作区用 `FindView::show_items` 开一个 “Definition of greet” 标签页，每个声明一行（声明所在的那行代码和 “文件:行”），点了跳过去。
  - Linux Xvfb 实测（两个 `greet` 重载）：⋮ 菜单两项；Open in Find Tool Window 后 Find 窗口 “Definition of greet — 2 results”；F4 跳到第 1 行。
