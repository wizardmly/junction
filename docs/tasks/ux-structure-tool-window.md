---
id: ux-structure-tool-window
title: Structure 工具窗口（Alt+7）
features: [File Structure（Ctrl+F12）]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-tool-window
pr: 424
claimed: 2026-12-08
files: [src/ui/structure_view.rs, src/ui/tool_windows.rs, src/ui/workspace/panels.rs, src/ui/workspace/mod.rs, src/ui/workspace/events.rs, src/ui/workspace/search.rs, src/ui/keymap.rs]
---

## 要做什么

AS 左侧工具窗口条下半部分有 Structure 工具窗口（Alt+7 / macOS ⌘7），以树显示当前编辑器文件的声明，单击跳到源码（IntelliJ 默认开 “Navigate with Single Click”，`StructureViewFactoryImpl.State.AUTOSCROLL_MODE = true`），跟着切换的编辑器刷新，没有可显示的内容时显示 “No structure”（LangBundle `panel.empty.text.no.structure`）。现在按 Alt+7 什么也不发生，侧边栏也没有这个按钮。

## 进度
