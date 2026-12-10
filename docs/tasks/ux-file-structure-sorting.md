---
id: ux-file-structure-sorting
title: 体验：File Structure 弹窗的齿轮菜单（按可见性、按字母排序，Narrow down on typing）
features: File Structure（Ctrl+F12）
status: done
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

- 2026-12-10：做完。
  - 新 `domain::structure_order`：`order(nodes, by_visibility, alphabetically)` 按容器建树，同层稳定排序后先序展开；`access_level(kotlin, line, name)` 从声明行名字前的修饰词给可见性等级。测试 `sorters_order_siblings_only`、`visibility_comes_from_the_modifiers`。
  - `ui/navigate.rs`：`ListPicker` 加 `order`（不过滤时的顺序）和 `structure`；`filter` 在 Narrow down 关掉时保留整张列表，只把选中移到得分最高的一项；`reorder` 按设置重排并保持选中项；新的 `pick_structure` 和 `structure_gear`（齿轮下拉菜单，点完把焦点还给过滤框）。原来只给 File Structure 用的 `pick_from_list_at` 删掉了。
  - `ui/workspace/navigation.rs` 的 `file_structure`：按 `container` 找父节点、读声明行算可见性。
  - `settings.rs`：`structure_by_visibility`、`structure_alphabetically`（默认关）、`structure_narrow_down`（默认开），键 `diff_structure_*`。
  - 剩下：Inherited members 复选框（Ctrl+F12 再按一次显示继承的成员），要按超类型找成员，另开任务。
