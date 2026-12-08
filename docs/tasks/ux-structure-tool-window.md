---
id: ux-structure-tool-window
title: Structure 工具窗口（Alt+7）
features: [File Structure（Ctrl+F12）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-tool-window
pr: 424
claimed: 2026-12-08
files: [src/ui/structure_view.rs, src/ui/tool_windows.rs, src/ui/workspace/panels.rs, src/ui/workspace/mod.rs, src/ui/workspace/events.rs, src/ui/workspace/search.rs, src/ui/keymap.rs]
---

## 要做什么

AS 左侧工具窗口条下半部分有 Structure 工具窗口（Alt+7 / macOS ⌘7），以树显示当前编辑器文件的声明，单击跳到源码（IntelliJ 默认开 “Navigate with Single Click”，`StructureViewFactoryImpl.State.AUTOSCROLL_MODE = true`），跟着切换的编辑器刷新，没有可显示的内容时显示 “No structure”（LangBundle `panel.empty.text.no.structure`）。现在按 Alt+7 什么也不发生，侧边栏也没有这个按钮。

## 进度

- 2026-12-08：新加 `src/ui/structure_view.rs` 的 `StructureView`：用 `CodeIndex::file_symbols` 取声明，`nest` 按 container 深度把每个声明挂到它前面最近的上一层声明下面（有单元测试），根行是文件；折叠状态按 “container.name” 记，刷新后保留。单击 / 方向键选中发 `StructureEvent::Navigate { focus: false }`，工作区 `on_structure_event` 跳过去后把焦点放回 Structure；Enter / 双击 `focus: true`。`ToolWindow::Structure`（key `structure`，默认在左边、Build Variants 下面，图标 `TW_STRUCTURE`），`ToggleStructureWindow` 绑 Alt+7 / ⌘7，Find Action 和键位表各加一行，`focus_tool` 打开时把焦点给列表。只在窗口显示时读声明（`set_shown`），换文件时 `set_file`。Linux 实测（nowinandroid 的 NiaAppState.kt）：Alt+7 打开，树里 rememberNiaAppState、NiaAppState（navigationState、isOffline…）、NavigationTrackingSideEffect；单击 isOffline 编辑器跳到 82 行、焦点留在列表，↓ 跟着跳；Enter 后焦点到编辑器；Sort Alphabetically 后各层按名字排。
- 没做（以后可以单独开任务）：成员的参数和返回类型（和 File Structure 一样缺）、可见性图标、Sort by Visibility / Show Fields 等过滤器、Always Select Opened Element（光标移动时选中所在声明）、记住排序开关。
