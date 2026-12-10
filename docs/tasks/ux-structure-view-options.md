---
id: ux-structure-view-options
title: 体验：Structure 工具窗口标题栏的 View Options（排序、过滤，选择记住）
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-view-options
pr: 463
claimed: 2026-12-10
files: src/ui/structure_view.rs, src/settings.rs
---

## 要做什么

IntelliJ 新 UI 的 Structure 工具窗口标题栏只有一个 “View Options”（眼睛图标，`StructureViewWrapperImpl.updateHeaderActions` → `StructureViewComponent.getViewActions`），下拉里分 Sort（Alphabetically、By Visibility）和 Show（Kotlin：Inherited、Non-public、Properties；Java：Fields、Inherited、Non-public）两节，选择记在 `StructureViewFactoryImpl` 的 ACTIVE_ACTIONS 里。Junction 现在只有一个不记住的 Sort Alphabetically 开关。

- 把 Sort Alphabetically 按钮换成 View Options 下拉；
- Sort：Alphabetically、By Visibility（复用 `domain::structure_order`）；
- Show：Inherited（复用 `CodeIndex::inherited_members`）、Non-public、Properties / Fields；
- 选择记在设置里，和 File Structure 弹窗的分开。

## 进度
