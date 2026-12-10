---
id: ux-structure-view-follow-caret
title: 体验：Structure 工具窗口的 ⋮ 菜单（Always Select Opened Element 跟随光标、Navigate with Single Click 开关）
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）
status: done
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

- 2026-12-10：做完。`src/ui/structure_view.rs`：标题栏的 Expand All / Collapse All 按钮收进 ⋮（`icons::MORE_VERTICAL`，`StructureView::dots_menu`）；`Options` 加 `single_click`、`follow_caret`（设置 `DiffSettings::view_single_click` 默认 true、`view_autoscroll_from_source` 默认 false，键 `diff_structure_view_*`）。跟随光标：`set_editor`（工作区在切换编辑器时调用）观察编辑器的 `EditorState`，`follow_caret` 只在光标换行（或打开文件、打开工具窗口、改选项时强制）时调用 `reveal`；`reveal` 用 `innermost` 找起止行包含光标的最晚开始的声明（`Node::span`，止行来自新加的 `CodeIndex::declaration_ends`，即 `Symbol::end_line`），被过滤掉就沿 `Node::parent` 往上，展开祖先后选中并滚到中间，不发 Navigate。测试 `the_caret_selects_the_innermost_declaration_around_it`。
- 坑：实测时发现编辑器断点栏（`file_editor/breakpoints.rs` 的 `breakpoint_strip`）在 Capture 阶段收鼠标按下、没判断有没有被弹出菜单挡住，菜单项正好盖在行号上时点菜单会同时开关断点。不在这个任务范围，另开任务修。
