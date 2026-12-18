---
id: commit-diff-focus
title: 提交窗口 Show Diff（Ctrl+D / Enter / 双击）把焦点移到 diff，Esc 关闭预览回到变更树
features: "提交 / Changes：Diff 预览"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/commit-diff-focus
pr: 669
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
- `CommitEvent::ShowDiff`：Show Diff（Ctrl+D、工具栏按钮、右键菜单）、变更树里 Enter（`enter` 绑到 `ShowDiff`）和双击文件行发出；选中变化仍发 `OpenDiff`（只预览）。都走 `CommitView::show_diff`。
- 工作区收到 `ShowDiff` 后调 `DiffView::focus`（焦点进 `panes.focus`）；模态 Commit Changes 对话框开着时不抢焦点。
- `DiffEvent::Escape`：diff 面板的 Esc 没有选区可取消时发出（`on_key_down` 挂在 `pane_area` 之后，面板自己的 Esc 先处理）。工作区只在预览来自提交窗口（`diff_from_commit`，`open_diff` 时清掉）时关闭预览，提交窗口开着就 `CommitView::focus_tree`。
- Xvfb 实测：Ctrl+D 后 F7 跳到第二处变化；Esc 关预览，接着 ↓ ↑ Enter 在树里生效并重新打开 diff；双击文件后 F7 F7 跳到第三处。
- 没做：Local Changes 视图（Changes 工具窗口）的预览也该一样，另开任务再做。
