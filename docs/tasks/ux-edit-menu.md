---
id: ux-edit-menu
title: 主菜单加 Edit 菜单（照 AS 的 EditMenu）
features: 主菜单
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-edit-menu
pr: 473
claimed: 2026-12-10
files: src/ui/workspace/menu.rs（Edit、Navigate、Help 子菜单）, src/ui/file_editor.rs（editing 模块改 pub(crate) 一行）, src/ui/keymap.rs（init 跳过控件自己的绑定）
---

## 要做什么

照 IntelliJ 的 EditMenu（PlatformActions.xml）和 LangActions.xml 加的 Find Usages 组，在主菜单 File 和 View 之间加 Edit：

- Undo / Redo；Cut / Copy / Copy Path/Reference… / Paste / Delete；
- Find ▸（Find… / Replace… / Find Next / Previous Occurrence / Select All Occurrences / Add Selection for Next Occurrence / Unselect Occurrence / Find in Files… / Replace in Files…）；Find Usages ▸（Find Usages / Show Usages / Highlight Usages in File）；
- Select All / Extend Selection / Shrink Selection；Toggle Case / Join Lines / Duplicate Line or Selection；Unindent Line or Selection。
- 都在打开的编辑器里执行，显示当前 keymap 的快捷键。
- Find in Files… / Replace in Files… 从 Navigate 挪到 Edit › Find，Find Action… 挪到 Help（和 AS 一样）。

## 进度

- 2026-12-10：做完。`src/ui/workspace/menu.rs` 在 File 和 View 之间加 Edit 子菜单，每一项用 #472 的 `editor_command`（聚焦打开的编辑器再派发动作，显示当前 keymap 的第一个快捷键，没有编辑器时灰掉）；Navigate 去掉 Find Action… 和 Find / Replace in Files…，Find Action… 放到 Help 第一项。`file_editor.rs` 把 `editing` 模块改成 `pub(crate)`，菜单才能引用 `editing::ToggleCase` 等动作。
- 坑：Delete 原来显示 Backspace，因为 vendor 里的 TimeField / DatePicker 把 Backspace 也绑到 `input::Delete`，`keymap::init` 收集快捷键时排在前面。现在 `init` 跳过 `WIDGET_CONTEXTS`（DatePicker、TimeField）里的绑定，这些控件的键也不会被改 keymap 影响。
- Linux（Xvfb）实测：菜单显示正确、快捷键对得上；Edit › Find › Find… 打开查找栏。
- 没做：Paste Special、Column Selection Mode、Fill Paragraph、Sort Lines、Macros，以及 Code 菜单（另开任务）。
