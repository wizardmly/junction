---
id: shelf-stash-diff-focus
title: Shelf / Stash 的文件树：Show Diff（Ctrl+D / Enter / 双击）把焦点放进 Diff，Esc 回到树
features: "Shelf / Stash 工具窗口（2.5 节）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/shelf-stash-diff-focus
pr: 676
claimed: 2026-12-19
files:
  - src/ui/shelf_view.rs
  - src/ui/stash_view.rs
  - src/ui/workspace/mod.rs
  - src/ui/workspace/files.rs
---

## 要做什么

#669–#671 给 Commit、Changes、Git Log 的文件树做了 IntelliJ `TreeHandlerEditorDiffPreview` 的行为：Ctrl+D / Enter / 双击打开 Diff 并把键盘焦点放进去，Esc 关掉预览回到树。Shelf 和 Stash 的文件树还没有：选中文件只是在编辑区预览，双击、Enter、Ctrl+D 都没反应，Esc 也回不来。IntelliJ 的 Shelf（`ShelfToolWindowPanel` 的 `ShelveEditorDiffPreview`）和 Stash（`GitStashUi`）用的是同一套。

## 进度

### 2026-12-19

- 认领。
- `ShelfView` / `StashView`：新加 `file_diff`（选中文件的 `DiffSource`，顺带把它所在的根设为活动根）、`show_diff`、`focus_tree`，事件多一个 `ShowDiff`。文件树外包一层 `changes_view::TREE_CONTEXT`（`ChangesTree`，现在是 pub），复用 `changes_view::ShowDiff`（跟着 keymap 的 Diff.ShowDiff）和 `ShowDiffOnEnter`（Enter）；文件行双击也走 `show_diff`。
- Workspace：`diff_preview_of` 从 `Option<ToolWindow>` 改成 `Option<PreviewOwner>`（Commit / Changes / Shelf / Stash）。Shelf、Stash 的 `OpenDiff` 也记下预览的来源，`ShowDiff` 再把焦点放进 diff；Esc 时 Shelf / Stash 标签页正在显示（非模态提交时是 Commit 工具窗口的标签，关掉时是 Git 工具窗口的标签）才把焦点还给它的文件树。
- Linux Xvfb 实测：Stash 里单击 Big.kt 预览，Ctrl+D 后 Ctrl+End 光标到 diff 末尾；Esc 关掉预览；Enter 重新打开，Ctrl+Home 回到第 1 行。Shelf 里双击 Big.kt 后 Ctrl+End 同样在 diff 里生效，Esc 后 Ctrl+D 再打开。
- 没做：Shelf 文件行的右键菜单（IntelliJ 有 Show Diff、Unshelve…、Delete 等）。
