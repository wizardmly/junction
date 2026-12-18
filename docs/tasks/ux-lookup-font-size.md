---
id: ux-lookup-font-size
title: 补全弹窗跟随编辑器字号
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-lookup-font-size
pr:
claimed: 2026-12-18
files: [vendor/gpui-component/src/input/popovers/completion_menu.rs, vendor/gpui-base/src/input/base/layout.rs, vendor/gpui-base/src/input/base/element.rs, vendor/gpui-base/src/input/base/state.rs]
---

## 要做什么

IntelliJ 的补全弹窗（`LookupCellRenderer`）用编辑器的字体和字号画条目，编辑器字号调大（Alt+Shift+. 或设置页）后补全列表一起变大。
Junction 的补全弹窗一直是固定的小字号（`text_xs`），编辑器字号调大后两者对不上。

## 进度
