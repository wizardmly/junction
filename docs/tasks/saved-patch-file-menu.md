---
id: saved-patch-file-menu
title: Shelf / Stash 文件树的右键菜单（Show Diff、Show Diff in a New Tab、Compare with Local、Unshelve、Unshelve and Remove）
features: "Shelf / Stash 工具窗口（2.5 节）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/saved-patch-file-menu
pr:
claimed: 2026-12-19
files:
  - src/ui/shelf_view.rs
  - src/ui/stash_view.rs
  - src/git/patch.rs
  - src/ui/workspace/mod.rs
---

## 要做什么

Shelf 和 Stash 下半部分的文件树右键没有菜单。IntelliJ 的 `SavedPatchesChangesBrowser` 给文件树的右键菜单是 `ChangesBrowserBase` 的 Show Diff、Show Diff in a New Tab（`Diff.ShowStandaloneDiff`），加上 `Vcs.SavedPatches.ChangesBrowser.ContextMenu`：Compare with Local（`Vcs.ShowDiffWithLocal`），Shelf 还有 Unshelve / Unshelve and Remove（`UnshelveChangesAction` / `UnshelveChangesAndRemoveAction`，只处理选中的文件）。

## 进度

### 2026-12-19

- 认领。
