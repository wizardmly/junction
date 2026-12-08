---
id: ux-bookmarks-tool-window
title: Bookmarks 工具窗口（Alt+2）
features: [书签]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-bookmarks-tool-window
pr: 426
claimed: 2026-12-08
files: [src/ui/bookmarks_view.rs, src/bookmarks.rs, src/ui/tool_windows.rs, src/ui/workspace/panels.rs, src/ui/workspace/mod.rs, src/ui/workspace/events.rs, src/ui/workspace/navigation.rs, src/ui/workspace/search.rs, src/ui/keymap.rs]
---

## 要做什么

AS 左侧工具窗口条上有 Bookmarks 工具窗口（Alt+2 / macOS ⌘2），树形列出书签：书签列表（默认以项目名命名）› 文件（文件名 + 灰色目录）› 行书签（灰色 “行号: ”，IntelliJ `LineNode`，默认按文件分组 `BookmarksViewState.groupLineBookmarks = true`），双击 / Enter 跳过去，Delete 删除；没有书签时显示 “No bookmarks added.” 和添加提示。现在只有 Shift+F11 的弹窗，没有这个工具窗口。

## 进度

- 2026-12-08：新加 `src/ui/bookmarks_view.rs` 的 `BookmarksView`：`by_file` 按文件把本项目的书签分组（文件按第一个书签加入的顺序，行按添加顺序，有单元测试），行是 `Row::List`（项目名，IntelliJ 默认列表就叫项目名）、`Row::File`、`Row::Line`；`observe_global::<Bookmarks>` 在加删书签时刷新，按 (文件, 行) 保留选中。Enter / 双击发 `BookmarksEvent::Open(Bookmark)`，工作区用 `bookmark_target`（改成 `pub(super)`）+ `go_to_target` 跳；Delete / Backspace 删除，删完马上 `refresh` 并选中顶上来的那一行。判断书签属于哪个项目的逻辑从 `Workspace::in_project` 挪到 `Bookmark::in_project`，弹窗和工具窗口共用。`ToolWindow::Bookmarks`（key `bookmarks`，默认在左边、Build Variants 上面），`ToggleBookmarksWindow` 绑 Alt+2 / ⌘2。Linux 实测（nowinandroid）：没有书签时 Alt+2 显示三行提示；F11 加 82 行、Ctrl+F11 选 3 加 42 行，窗口里即时出现 “nowinandroid › NiaAppState.kt app/src/main/kotlin/… › 82: / [3] 42:”；双击 82 跳到 82 行；选中 82 按 Delete 后剩 42 并选中它；选中文件节点按 Delete 删掉剩下的书签，回到空状态。
- 没做：多个书签列表、书签描述（IntelliJ 行节点 “行号: ” 后面显示描述）、拖动排序、视图选项（不按文件分组、Autoscroll）、预览面板。
