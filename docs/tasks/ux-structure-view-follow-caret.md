---
id: ux-structure-view-follow-caret
title: 体验：Structure 工具窗口的 ⋮ 菜单（Always Select Opened Element 跟随光标、Navigate with Single Click 开关）
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-view-follow-caret
pr: 464
claimed: 2026-12-10
files: src/ui/structure_view.rs, src/index/service.rs, src/settings.rs, src/ui/workspace/mod.rs
---

## 要做什么

IntelliJ 新 UI 的 Structure 工具窗口标题栏是 View Options、⋮、隐藏；⋮ 里是 `StructureViewComponent.getDotsActions`：Expand All、Collapse All，分隔线，Navigate with Single Click（`AUTOSCROLL_MODE`，默认开）、Always Select Opened Element（`AUTOSCROLL_FROM_SOURCE`，默认关；开着时编辑器光标移动或切换标签就选中光标所在的声明）。Junction 现在 Expand All / Collapse All 是标题栏按钮，单击跳转不能关，也不会跟随光标。

- 标题栏改成 View Options、⋮、Hide，Expand All / Collapse All 移进 ⋮；
- Navigate with Single Click 开关（关掉后单击 / 方向键只选中，Enter、双击才跳）；
- Always Select Opened Element：跟随当前编辑器的光标，选中最里层包含光标的声明（被折叠就展开，被过滤掉就选它外层的），不反过来跳编辑器；
- 选择记在设置里。

## 进度
