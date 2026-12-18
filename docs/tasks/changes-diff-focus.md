---
id: changes-diff-focus
title: Changes 工具窗口的 diff 预览：Ctrl+D / Enter / 双击把焦点移到 diff，Esc 关预览回到树；修提交树 Enter
features: "Changes 工具窗口（Compare with Local 等）；提交 / Changes：Diff 预览"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/changes-diff-focus
pr: 670
claimed: 2026-12-18
files:
  - src/ui/changes_view.rs
  - src/ui/commit_view.rs
  - src/ui/workspace/mod.rs
  - src/ui/workspace/files.rs
---

## 要做什么

接着 commit-diff-focus（#669）：

- Changes 工具窗口（“Changes Between X and local”）：右键菜单写着 Show Diff Ctrl+D，但 Ctrl+D 没绑定；双击文件重新打开 diff 但焦点不进去；Esc 没反应。IntelliJ 的 `ChangesBrowserToolWindowTreeEditorDiffPreview`（`TreeHandlerEditorDiffPreview`）：Show Diff / Enter / 双击打开预览并把焦点移进去，Esc 关预览并 `returnFocusToTree`。
- 提交树里的 Enter：#669 把 `enter` 绑到 `commit_view::ShowDiff`，但这个动作在快捷键表里对应 `Diff.ShowDiff`，启动时按 IntelliJ 键位表重新绑定会把 Enter 解绑。Enter 在 IntelliJ 里是树自己的回车处理，不是 Show Diff 的快捷键，改成单独的动作。

## 进度

### 2026-12-18

- 认领。
- Changes 工具窗口：新加 `changes_view::{ShowDiff, ShowDiffOnEnter}`，在 `ChangesTree` 上下文绑 Ctrl+D / Enter（`changes_view::init`）；`ChangesView::show_diff` 发 `ChangesEvent::ShowDiff`，右键菜单和双击也用它；菜单的快捷键标签改用 `action_entry`，跟随键位表。
- 键位表：`binding_entries` 让 `Diff.ShowDiff` 同时驱动 `git_log::ShowDiff` 和 `changes_view::ShowDiff`，测试也覆盖。
- 提交树：Enter 改绑单独的 `commit_view::ShowDiffOnEnter`（#669 绑在 `ShowDiff` 上，键位表重绑 Show Diff 时会把 Enter 一起解绑；上次 Xvfb 里 Enter 看似生效其实是 ↓↑ 换选中触发的预览）。
- 工作区：`diff_from_commit` 改成 `diff_preview_of: Option<ToolWindow>`（Commit / Changes），Esc 关预览后回到对应的树（`ChangesView::focus_tree`）。
- Xvfb 实测：提交树只按 Enter 打开 diff，F7 到第二处；Changes 窗口 Ctrl+D、Enter、双击后 F7 都到第二处，Esc 关预览后 Enter 在树里生效。
