---
id: ux-file-structure-sorting
title: 体验：File Structure 弹窗的齿轮菜单（按可见性、按字母排序，Narrow down on typing）
features: File Structure（Ctrl+F12）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-file-structure-sorting
pr: 461
claimed: 2026-12-10
files: src/ui/navigate.rs, src/ui/workspace/navigation.rs, src/domain/structure_order.rs, src/settings.rs
---

## 要做什么

IntelliJ 的 File Structure 弹窗（`FileStructurePopup`）右上角有齿轮（`createSettingsButton`），菜单是结构视图模型的排序器加
“Narrow down on typing”：

- By Visibility（`VisibilitySorter`；Kotlin 的 `KotlinVisibilitySorter`：public 1、internal 2、protected 3、private 4，局部的排最后）
- Alphabetically（`Sorter.ALPHA_SORTER`）
- 分隔线
- Narrow down on typing（`FileStructurePopup.narrowDown`，默认开：输入时只留匹配的；关掉时列表不变，只选中最匹配的一项）

两个排序都只在同一层（同一个容器）里排，两者都开时先按可见性再按名字；选择记住。

没做（另开任务）：Inherited members 复选框（Ctrl+F12 再按一次）。

## 进度
