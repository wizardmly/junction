---
id: fix-tooltip-over-context-menu
title: 右键菜单打开后不再冒出悬停提示，挡住第一项
features: [对话框与弹窗]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-tooltip-over-context-menu
pr:
claimed: 2026-12-08
files: [vendor/gpui-component/src/menu/context_menu.rs, vendor/gpui-component/src/menu/mod.rs, vendor/gpui-component/src/tooltip.rs]
---

## 要做什么

鼠标移到编辑器标签上马上右键，约半秒后标签的悬停提示（文件完整路径）弹出来，正好盖住右键菜单的第一项 “Close  Ctrl+F4”，提示会一直留着。IntelliJ 里弹出菜单时提示不会出现（`IdeTooltipManager` 在有弹窗时隐藏提示）。

原因：GPUI 的按下鼠标只清掉已经显示的提示（`clear_active_tooltip_if_not_hoverable`），不取消正在等延时的提示（`ActiveTooltip::WaitingForShow`），所以移过去后半秒内右键，菜单打开后提示照样出现。所有带提示又有右键菜单的地方都一样。

## 进度
