---
id: fix-tooltip-over-context-menu
title: 右键菜单打开后不再冒出悬停提示，挡住第一项
features: [对话框与弹窗]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-tooltip-over-context-menu
pr: 422
claimed: 2026-12-08
files: [vendor/gpui-component/src/menu/context_menu.rs, vendor/gpui-component/src/menu/mod.rs, vendor/gpui-component/src/tooltip.rs]
---

## 要做什么

鼠标移到编辑器标签上马上右键，约半秒后标签的悬停提示（文件完整路径）弹出来，正好盖住右键菜单的第一项 “Close  Ctrl+F4”，提示会一直留着。IntelliJ 里弹出菜单时提示不会出现（`IdeTooltipManager` 在有弹窗时隐藏提示）。

原因：GPUI 的按下鼠标只清掉已经显示的提示（`clear_active_tooltip_if_not_hoverable`），不取消正在等延时的提示（`ActiveTooltip::WaitingForShow`），所以移过去后半秒内右键，菜单打开后提示照样出现。所有带提示又有右键菜单的地方都一样。

## 进度

- 2026-12-08：vendored gpui-component 里 `ContextMenu` 打开时把共享状态记到线程局部的 `LAST_OPENED`（弱引用），`is_context_menu_open()` 看它的 `open`；`Tooltip::build` 在有右键菜单开着时返回 `EmptyView`，所以等延时的提示到点后什么也不画，菜单关掉后重新悬停照常显示。所有 `Tooltip::new(...).build` 和按钮的 `.tooltip()` 都经过这里。Linux 实测：移到编辑器标签上立刻右键，等 2.5 秒菜单第一项 “Close  Ctrl+F4” 仍然可见；关掉菜单再悬停，路径提示照常出现。
- 没做：左键打开的下拉菜单（`dropdown_menu`）没算进去，按钮提示理论上也可能在下拉菜单出现后冒出来，没实测到再说。GPUI 本身（`register_tooltip_mouse_handlers` 按下鼠标不取消 `WaitingForShow`）没 vendor，没改。
