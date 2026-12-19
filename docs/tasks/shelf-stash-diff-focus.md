---
id: shelf-stash-diff-focus
title: Shelf / Stash 的文件树：Show Diff（Ctrl+D / Enter / 双击）把焦点放进 Diff，Esc 回到树
features: "Shelf / Stash 工具窗口（2.5 节）"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/shelf-stash-diff-focus
pr:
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
