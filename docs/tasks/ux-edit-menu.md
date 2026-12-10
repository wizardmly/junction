---
id: ux-edit-menu
title: 主菜单加 Edit 菜单（照 AS 的 EditMenu）
features: 主菜单
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-edit-menu
pr: 473
claimed: 2026-12-10
files: src/ui/workspace/menu.rs（Edit、Navigate、Help 子菜单）, src/ui/file_editor.rs（editing 模块改 pub(crate) 一行）
---

## 要做什么

照 IntelliJ 的 EditMenu（PlatformActions.xml）和 LangActions.xml 加的 Find Usages 组，在主菜单 File 和 View 之间加 Edit：

- Undo / Redo；Cut / Copy / Copy Path/Reference… / Paste / Delete；
- Find ▸（Find… / Replace… / Find Next / Previous Occurrence / Select All Occurrences / Add Selection for Next Occurrence / Unselect Occurrence / Find in Files… / Replace in Files…）；Find Usages ▸（Find Usages / Show Usages / Highlight Usages in File）；
- Select All / Extend Selection / Shrink Selection；Toggle Case / Join Lines / Duplicate Line or Selection；Unindent Line or Selection。
- 都在打开的编辑器里执行，显示当前 keymap 的快捷键。
- Find in Files… / Replace in Files… 从 Navigate 挪到 Edit › Find，Find Action… 挪到 Help（和 AS 一样）。

## 进度
