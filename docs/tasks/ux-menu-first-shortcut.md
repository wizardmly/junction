---
id: ux-menu-first-shortcut
title: 菜单里显示 keymap 的第一个快捷键
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-menu-first-shortcut
pr:
claimed: 2026-12-18
files: [vendor/gpui-component/src/kbd.rs, vendor/gpui-component/src/menu/popup_menu.rs, src/ui/keymap.rs]
---

## 要做什么

编辑器右键菜单的 Paste 显示 Shift+Insert，IntelliJ 显示 Ctrl+V：IntelliJ 的菜单显示动作在 keymap 里的第一个快捷键，
GPUI 的弹出菜单显示最后注册（优先级最高）的那个。让弹出菜单按 keymap 的顺序取第一个当前可用的快捷键。

## 进度
