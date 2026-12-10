---
id: fix-gutter-clicks-under-popups
title: 修复：弹出菜单盖在编辑器行号上时，点菜单会同时开关断点
features: 断点（行号上点击）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-gutter-clicks-under-popups
pr: 465
claimed: 2026-12-10
files: src/ui/file_editor/breakpoints.rs, src/ui/spell_overlay.rs
---

## 要做什么

编辑器的断点栏（`file_editor/breakpoints.rs` 的 `breakpoint_strip`）在 Capture 阶段收鼠标按下，只判断坐标在不在行号列里，没判断那里是不是被别的东西（弹出菜单、下拉、对话框）挡住了。实测（Structure 工具窗口的 ⋮ 菜单展开后盖在第 1 行行号上）点菜单项，菜单没反应，那一行却开关了断点。拼写检查的右键（`spell_overlay.rs`）同样会穿过上面的弹窗。

- 两处都在 prepaint 里插一个 hitbox，鼠标处理前先 `is_hovered`，被挡住就不处理。

## 进度
