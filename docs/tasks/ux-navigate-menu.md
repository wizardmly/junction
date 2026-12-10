---
id: ux-navigate-menu
title: 主菜单 Navigate 按 AS 排，补上编辑器的 Go To 项
features: 主菜单
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-navigate-menu
pr: 472
claimed: 2026-12-10
files: src/ui/workspace/menu.rs（Navigate、View 两个子菜单）, src/ui/file_editor.rs（goto_error 模块改 pub(crate) 一行）
---

## 要做什么

照 IntelliJ 的 GoToMenu（PlatformActions.xml）和 LangActions.xml 的 GoToCodeGroup 重排主菜单 Navigate：

- Back / Forward；Search Everywhere；Class… / File… / Symbol… / Line/Column…；Next / Previous Highlighted Error、Last Edit Location；Previous / Next Occurrence；Select In；
- 编辑器的 Declaration or Usages、Implementation(s)、Type Declaration、Super Method（文字跟着光标变）、Test；
- File Structure、Type / Method / Call Hierarchy。
- 编辑器命令显示当前 keymap 的快捷键，没有打开的编辑器时灰掉，点了在编辑器里执行。
- Recent Files / Recent Locations 照 AS 挪到 View 菜单（再加 Recent Changes）。

## 进度
