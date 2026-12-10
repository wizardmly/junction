---
id: ux-structure-view-options
title: 体验：Structure 工具窗口标题栏的 View Options（排序、过滤，选择记住）
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）
status: done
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

- 2026-12-10：做完。`src/ui/structure_view.rs`：标题栏的 Sort Alphabetically 按钮换成 View Options（`icons::SHOW`，IntelliJ 的 `actions/groupBy` 在新 UI 映射到 `show.svg`），下拉由 `StructureView::view_options` 画：Sort 节 Alphabetically、By Visibility，Show 节（IntelliJ 叫 `structureview.subgroup.filter`=Show）按名字排的过滤器。`Node` 加了 `key`（折叠和选中按它认，继承成员是 `类.名字`）、`access`（`structure_order::access_level`，从 `CodeIndex::file_text` 读出的那一行算）、`property`、`from`；`shows` 做过滤（过滤掉的节点连子节点一起不显示），`sorted` 做排序。继承成员复用 `CodeIndex::inherited_members`，接在类自己的成员后面。设置 `DiffSettings::view_alphabetically / view_by_visibility / view_inherited / view_non_public / view_properties`（键 `diff_structure_view_*`）。Kotlin 的 Non-public 照 `KaSymbolVisibility.PUBLIC`：internal、protected、private 都算非 public；Java 包内可见也算。
- 剩下：IntelliJ 里 Kotlin 和 Java 的 Non-public / Properties（Fields）是不同名字的开关、各记各的，这里两种语言共用一个；Group 节（Java 的 Properties、Methods by Defining Type 分组）没做。
