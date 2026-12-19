---
id: switcher-shortcuts-locations
title: Recent Files 弹窗补上工具窗口快捷键、Recent Locations 行和 Ctrl+E 提示
features: [Recent Files（Ctrl+E）, Recent Locations（Ctrl+Shift+E）]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/switcher-shortcuts-locations
pr:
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
