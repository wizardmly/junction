---
id: ux-folding-recursive-levels
title: Folding 补 Expand / Collapse Recursively、Expand to Level、Expand All to Level
features: 代码折叠
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-folding-recursive-levels
pr: 478
claimed: 2026-12-10
files: src/domain/fold_levels.rs（新）, vendor/gpui-base/src/input/base/state.rs（加 fold_regions / set_folds 两个方法）, src/ui/file_editor/editing.rs（动作和快捷键）, src/ui/file_editor.rs（右键 Folding 子菜单几行）, src/ui/workspace/menu.rs（Code › Folding）, src/ui/keymap.rs
---

## 要做什么

照 IntelliJ 的 ExpandRegionRecursivelyAction / CollapseRegionRecursivelyAction（BaseFoldingHandler.getFoldRegionsForCaret）和 BaseExpandToLevelAction：

- Expand Recursively（Ctrl+Alt+=，macOS ⌘⌥=）/ Collapse Recursively（Ctrl+Alt+-，macOS ⌘⌥-）：光标所在行开头的折叠区（没有时取包住光标、状态相反的最里层那个）和它里面所有的折叠区一起展开 / 折叠。
- Expand to Level ▸ 1–5：光标处的折叠区展开到第 N 层（第 N 层折叠，更浅的展开）；Expand All to Level ▸ 1–5：整个文件。
- 放进 Code › Folding 和编辑器右键 Folding 子菜单，keymap 里能改键。

## 进度
