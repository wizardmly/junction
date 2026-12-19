---
id: saved-patch-file-menu
title: Shelf / Stash 文件树的右键菜单（Show Diff、Show Diff in a New Tab、Compare with Local、Unshelve、Unshelve and Remove）
features: "Shelf / Stash 工具窗口（2.5 节）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/saved-patch-file-menu
pr: 677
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
- `ShelfView::file_menu` / `StashView::file_menu`：文件树行的 `context_menu`（文件夹行作用于下面的文件，Show Diff 用第一个文件）。Show Diff 发 `ShowDiff`（焦点进 diff），Show Diff in a New Tab 发新加的 `OpenDiffInNewTab`（workspace 调 `open_diff_in_new_tab`），Compare with Local 是 `DiffSource::Between { old: <shelf 提交 / stash 哈希>, new: None }`，工作区没有这个文件时置灰。
- Shelf 的 Unshelve / Unshelve and Remove：`ShelfView::unshelve_files` 用已有的 `patch::unshelve(.., Some(paths), keep = true)`；Remove 再调新加的 `patch::remove_from_shelf`：临时 index 读 shelf 提交，`git reset <base> -- <paths 和它们重命名前的路径>`，写出新 tree / 提交，重写 `shelved.patch`、`added`、info 里的 commit 和 `refs/junction/shelf/<id>`；tree 和 base 一样（全取空）就移到 Recently Deleted。应用有冲突时不去掉。
- `owner_repository` / `owner` 改成只要 `&App`（菜单里要用）。
- 测试 `unshelve_and_remove_takes_files_out_of_the_shelf`。
- Linux Xvfb 实测：Shelf（Big.kt + 新文件 Shelf2.txt）右键 Big.kt 出现 5 项；Compare with Local 显示 shelf 版本和当前文件；Unshelve and Remove 后 Big.kt 改好、shelf 只剩 Shelf2.txt；Stash 右键 3 项，Show Diff in a New Tab 打开新的 diff 标签。
- 没做：文件树多选（现在按右键的那一行）；导入补丁的部分 Unshelve。
