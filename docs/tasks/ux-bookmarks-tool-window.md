---
id: ux-bookmarks-tool-window
title: Bookmarks 工具窗口（Alt+2）
features: [书签]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-bookmarks-tool-window
pr:
claimed: 2026-12-08
files: [src/ui/bookmarks_view.rs, src/bookmarks.rs, src/ui/tool_windows.rs, src/ui/workspace/panels.rs, src/ui/workspace/mod.rs, src/ui/workspace/events.rs, src/ui/workspace/navigation.rs, src/ui/workspace/search.rs, src/ui/keymap.rs]
---

## 要做什么

AS 左侧工具窗口条上有 Bookmarks 工具窗口（Alt+2 / macOS ⌘2），树形列出书签：书签列表（默认以项目名命名）› 文件（文件名 + 灰色目录）› 行书签（灰色 “行号: ”，IntelliJ `LineNode`，默认按文件分组 `BookmarksViewState.groupLineBookmarks = true`），双击 / Enter 跳过去，Delete 删除；没有书签时显示 “No bookmarks added.” 和添加提示。现在只有 Shift+F11 的弹窗，没有这个工具窗口。

## 进度
