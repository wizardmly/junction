---
id: settings-combo-width
title: "Settings 里下拉框的弹层和按钮同宽"
features: [Settings 对话框结构]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/settings-combo-width
pr: 912
claimed: 2026-12-31
files: [src/ui/settings_dialog.rs, src/ui/keymap_page.rs]
---

## 要做什么

Keymap 页和主题下拉框的弹层比按钮窄很多；IntelliJ 的组合框弹层至少和组合框一样宽。

## 进度

- 2026-12-31：做完。两个下拉菜单加 `min_w`（按钮宽度）。Linux Xvfb 实测。其他用 `dropdown_menu` 做组合框的地方（多是按文字定宽的按钮）没改：要做成通用的得让 vendor 的 `DropdownMenu` 把按钮宽度传给弹层。
