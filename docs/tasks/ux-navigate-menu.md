---
id: ux-navigate-menu
title: 主菜单 Navigate 按 AS 排，补上编辑器的 Go To 项
features: 主菜单
status: done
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

- 2026-12-10：做完。
  - `src/ui/workspace/menu.rs`：Navigate 子菜单重排；新函数 `editor_command(entity, label, action_name, action, cx)`：显示 `keymap::first_shortcut` 的快捷键（跟当前 keymap），没有打开的编辑器时 disabled，点了先 `FileEditor::focus` 再 `window.dispatch_action`，所以编辑器里的动作（Ctrl+B 那些、GotoNextError、三个 Hierarchy）都能从主菜单执行；Super Method 的文字用 `CodeIndex::super_of` 跟着光标变。
  - View 菜单末尾加 Recent Files / Recent Locations / Recent Changes（AS 的 View 里有）；Find Action 列表里 Recent Locations 的分组改成 View。
  - `src/ui/file_editor.rs`：`goto_error` 模块改 `pub(crate)`，主菜单要用 GotoNextError / GotoPreviousError。
  - Xvfb 实测（nowinandroid）：Navigate 菜单项和快捷键都对；在 OfflineFirstNewsRepository.kt 第 58 行点 Navigate › Type Declaration 跳到 NewsResourceDao；在 NewsResourceDao.kt 点 Type Hierarchy 打开 Hierarchy 工具窗口；View 菜单里有 Recent Files（Ctrl+E）/ Recent Locations（Ctrl+Shift+E）/ Recent Changes。
  - 剩下：Next Edit Location、Navigate in File（Method Up / Down）、Related Symbol、File Path 没有；Find / Replace in Files… 和 Find Action… 等 Edit 菜单做出来后再挪过去。
