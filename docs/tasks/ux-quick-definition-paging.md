---
id: ux-quick-definition-paging
title: 体验：Quick Definition 有多个声明时翻页（← 1/3 →、文件下拉）
features: Quick Definition（Ctrl+Shift+I，macOS ⌘Y）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-definition-paging
pr: 468
claimed: 2026-12-10
files: src/ui/file_editor/quick_definition.rs
---

## 要做什么

IntelliJ 的 Quick Definition（`ImplementationViewComponent` + `DefinitionSwitcher`）在光标处的符号有多个声明（重载、同名声明）时，弹窗顶上是一个列出各声明位置的下拉框，右边是 Back（◀，←）、“1/3”、Forward（▶，→），循环切换；只有一个时顶上只显示文件名。Junction 现在只显示第一个（FEATURES 记着“没做：多个声明时翻页”）。

- 多个声明时：标题栏换成位置下拉 + ◀ 1/N ▶，←→ 切换（循环），Enter 打开当前这个；
- 一个时保持现在的样子。

## 进度
