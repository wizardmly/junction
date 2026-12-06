---
id: ux-empty-editor
title: 空编辑区提示和首次打开的布局对齐 Android Studio
features: [空编辑区和首次打开的布局]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-empty-editor
pr: 387
claimed: 2026-12-06
files: [src/ui/workspace/empty_editor.rs, src/ui/workspace/chrome.rs, src/ui/workspace/mod.rs, src/ui/tool_windows.rs]
---

## 要做什么

Megan 要求检查复刻体验。走查第一项：全新配置打开 nowinandroid，左边是 Commit 工具窗口、底部是 Git Log，编辑区显示 Diff 视图的 “Select a file to view changes / Double-click a file in the Log or the Commit tool window”——这是早期 Git 客户端的样子。Android Studio 打开项目时左边是 Project 视图，编辑区是 `EditorEmptyTextPainter` 的提示。

## 进度

- 2026-12-06：新模块 `ui/workspace/empty_editor.rs`：`hints(project_visible)` 照 `DefaultEditorEmptyTextProvider` 列 Search Everywhere / Project View（只在 Project 工具窗口不可见时，同 `appendToolWindow`）/ Go to File / Recent Files，最后一行 “Drop files here to open them”；`render_empty_editor` 按 `createTextPainter` 画：16px、行距 1.8、文字 Editor.foreground 的后备色（暗 #A0A0A0 / 亮 #505050），快捷键 Editor.shortcutForeground 的后备色（暗 #589DF6 / 亮 #52639B），块的顶部在高度 0.375 处、水平居中、各行左对齐；`on_drop` 接 `ExternalPaths`，仓库里的文件按相对路径、外面的按绝对路径 `open_file`。`chrome.rs` 里 Diff 视图没有内容（`title()` 为 None）时改画这个。单元测试 `project_view_only_while_hidden`。
- 2026-12-06：`ToolWindows::load` 的默认从 `open(Commit)` + `open(Git)` 改成只 `open(Project)`；已有会话的项目仍由 `EditorSession.tool_windows` 恢复。
- 实测：新配置目录打开 nowinandroid，左边 Android 视图、编辑区四行提示；Alt+1 收起 Project 后多出 “Project View Alt+1”。
- 没做：Navigation Bar（Alt+Home）一行——Junction 没有 Navigation Bar 动作。
