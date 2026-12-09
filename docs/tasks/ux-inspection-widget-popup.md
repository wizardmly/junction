---
id: ux-inspection-widget-popup
title: 体验：编辑器右上角问题小部件的悬停弹窗和高亮级别（Highlight: None / Syntax / All Problems）
features: "编辑器 error stripe"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-inspection-widget-popup
pr: 450
claimed: 2026-12-09
files:
  - src/ui/file_editor/error_stripe.rs
  - src/ui/file_editor/inspection_popup.rs
  - src/ui/file_editor/problems.rs
---

## 要做什么

IntelliJ 鼠标停在编辑器右上角的 inspection 小部件上时弹出 `TrafficLightPopup`（可以把鼠标移进去）：上面是 “1 error, 2 warnings” 或 “No problems found”，下面一条是 “Highlight: All Problems ▾”，点开选 None（No highlighting）/ Syntax（Syntax errors only, no inspections）/ All Problems（`TrafficLightRenderer.getAvailableLevels`），按文件生效。None 时小部件换成 `inspectionsTrafficOff` 图标，弹窗写 “No analysis has been performed / Highlighting disabled”。Junction 现在只有一个文字提示，也不能调级别。

## 进度

- 2026-12-09：做完。新模块 `ui/file_editor/inspection_popup.rs`：`InspectionPopup`（GPUI 视图，用 `hoverable_tooltip` 挂在小部件的计数上，鼠标能移进去点），`LEVELS` / `description`（IntelliJ 的 `iw.level.*` 文案），按绝对路径存的级别表（`level_of` / `set_level_of`，进程内，不落盘），`shown_at`（None 全不显示、Syntax 只留 tree-sitter 的语法错误、All Problems 全部），`FileEditor::highlight_level` / `set_highlight_level` / `problem_counts`。`problems.rs` 的 `problems()` 最后按级别过滤，所以波浪线、error stripe、F2 / Shift+F2、Problems 工具窗口一起生效；`show_problems` 改成 `pub(super)` 让换级别后立刻重画。`error_stripe.rs` 的小部件：原来的文字提示换成弹窗，None 时显示新图标 `INSPECTIONS_TRAFFIC_OFF`（IntelliJ expui `general/inspections/inspectionsTrafficOff`）。级别选项是弹窗里就地展开的列表（IntelliJ 是 DropDownLink 弹出的列表，GPUI 的 tooltip 里再开浮层，鼠标一移过去 tooltip 就关了）。测试：`levels_filter_what_is_shown`、`levels_are_per_file`。Linux 实测（Xvfb）：NiaAppState.kt 写一处语法错误后悬停显示 “1 error”，选 None 后波浪线和标记都没了，小部件变成 off 图标。
  - 剩下：⋮ 菜单（Configure Inspections…、Navigate 分组、Show Auto-Import Tooltip、Compact View）；级别没持久化；Syntax 级别下有语言服务器时只用 tree-sitter 的语法错误，不取服务器报的语法类错误。
