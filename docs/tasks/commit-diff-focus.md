---
id: commit-diff-focus
title: 提交窗口 Show Diff（Ctrl+D / Enter / 双击）把焦点移到 diff，Esc 关闭预览回到变更树
features: "提交 / Changes：Diff 预览"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/commit-diff-focus
pr:
claimed: 2026-12-18
files:
  - src/ui/commit_view.rs
  - src/ui/commit_view/menu.rs
  - src/ui/diff_view.rs
  - src/ui/workspace/mod.rs
  - src/ui/workspace/files.rs
---

## 要做什么

Xvfb 实测：Commit 窗口里选中文件按 Ctrl+D，diff 打开了，但焦点还留在变更树上，F7 / Shift+F7 没反应，要先点一下 diff。

IntelliJ（`EditorTabDiffPreview.performDiffAction` → `requestOpenPreview(true)`）：
- 选中变化时预览 diff，不抢焦点（Junction 已经是这样）；
- Show Diff（Ctrl+D、工具栏按钮、右键菜单）、Enter、双击文件（`CommitChangesViewWithToolbarPanel.handleEnterOrDoubleClick`）打开预览并把焦点移进去；
- 预览里按 Esc（`DiffEditorPreviewEscapeAction` → `handleEscapeKey`）关闭预览，焦点回到变更树。

## 进度

### 2026-12-18

- 认领。
