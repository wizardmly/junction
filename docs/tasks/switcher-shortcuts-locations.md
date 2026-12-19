---
id: switcher-shortcuts-locations
title: Recent Files 弹窗补上工具窗口快捷键、Recent Locations 行和 Ctrl+E 提示
features: [Recent Files（Ctrl+E）, Recent Locations（Ctrl+Shift+E）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/switcher-shortcuts-locations
pr: 694
claimed: 2026-12-19
files: [src/ui/switcher.rs, src/ui/workspace/navigation.rs, src/ui/recent_locations.rs]
---

## 要做什么

在 nowinandroid 里对照 IntelliJ 的 Switcher（platform/recentFiles/frontend/Switcher.kt、SwitcherRendering.kt、frontendSwitcherItemsCollector.kt），Ctrl+E 弹窗少了三样：

- 工具窗口行右边的快捷键（Ctrl+E 打开的 Switcher 是 pinned，`SwitcherToolWindow.shortcut = pinned`），没选中时灰色；
- 工具窗口列表末尾的 “Recent Locations” 行（`SwitcherRecentLocations`，上面一条分隔线，右边 Ctrl+Shift+E；勾 Show edited only 时变成 “Recently Edited Locations”、不显示快捷键，打开只看改过的位置），底部状态行 “Open recent locations” / “Open recently edited locations”；
- 标题栏 “Show edited only” 右边灰色的 Ctrl+E（`SwitcherRecentEditedChangedToggleCheckBox` 的快捷键）。

顺带：Recent Locations 弹窗的复选框照 IntelliJ 叫 “Show edited only”，后面跟灰色 Ctrl+Shift+E，勾上时标题是 “Recently Edited Locations”（`recent.locations.title.text` / `recent.locations.changed.locations`）。

## 进度

### 2026-12-19

- 认领。
- 做完。`SwitcherTool.shortcut`（来自 `tool_window_info`）、`switcher::Shortcuts`（Recent Locations / Recent Files 的快捷键文字）、`Actions::recent_locations(edited_only)`；Recent Locations 行不在 `tools` 里，用 `shown_locations` 记它显示与否，选中下标等于 `shown_tools.len()` 时就是它，`tool_rows()` 算左栏行数。speed search 也过滤这一行（IntelliJ 的 speedSearch 包着整个 twModel）。
- `recent_locations_popup(changed_only)` / `RecentLocations::open(.., changed_only, ..)`：Switcher 里点 Recently Edited Locations 直接打开只看改过的位置。
- 两栏高度：IntelliJ `visibleRowCount = itemsCount`，全部显示；这里按窗口高度减 160px 封顶，以前固定 440px，nowinandroid 里 21 个工具窗口末尾几行被挡住。左栏宽度改成至少 210px、随内容变宽，“Recent Locations  Ctrl+Shift+E” 不被截断。
- Home / End 到首尾（JList 的默认键）。
- Linux Xvfb 实测（nowinandroid：Ctrl+E → ← → End 选中 Recent Locations，再按 Ctrl+E 变 Recently Edited Locations，Enter 打开只列 ForYouViewModel.kt 改过位置的弹窗）。
