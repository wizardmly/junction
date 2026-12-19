---
id: log-diff-focus
title: Git Log 里 Show Diff（Ctrl+D / Enter / 双击 / 右键）把焦点移到 diff
features: "Git Log：提交详情的变更树、文件历史"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/log-diff-focus
pr: 671
claimed: 2026-12-19
files:
  - src/ui/log_view/mod.rs
  - src/ui/log_view/details.rs
  - src/ui/log_view/history.rs
  - src/ui/workspace/mod.rs
---

## 要做什么

接着 commit-diff-focus（#669）、changes-diff-focus（#670）：Git Log 提交详情的变更树里，双击文件、右键 Show Diff / Compare with Local 打开 diff，但焦点留在 Log 里；Ctrl+D 和 Enter 在变更树里没有反应。文件历史里 Ctrl+D / 双击也一样不给焦点。

IntelliJ：`ChangesBrowserBase` 的 `setDoubleClickAndEnterKeyHandler(onDoubleClick)` → `showDiff()`，走预览的 `performDiffAction` 或独立 diff，都会把焦点移进 diff；Ctrl+D 是同一个 Show Diff。选中文件只预览，不抢焦点。

## 进度

### 2026-12-19

- 认领。
- `LogEvent::ShowDiff`：工作区收到后 `open_diff` 再 `DiffView::focus`；`OpenDiff` 仍用于选中即预览。
- 提交详情的变更树：新上下文 `GitLogChanges`，绑 Ctrl+D → `git_log::ShowDiff`（键位表按动作的所有绑定上下文重绑，跟着 Show Diff 走）、Enter → 单独的 `git_log::ShowDiffOnEnter`；都走 `LogView::show_change_diff`。双击、右键 Show Diff（菜单显示快捷键）、Compare with Local、Compare Before with Local 发 `ShowDiff`。
- 文件历史：`history_show_diff(false)`（Ctrl+D、双击、右键 Show Diff）和 Compare with Local 发 `ShowDiff`。“Paths Affected by Commit”对话框里的双击不动（对话框开着时不抢焦点）。
- Xvfb 实测：详情里单击文件只预览；Ctrl+D、Enter、双击之后 Ctrl+End / Ctrl+Home 在 diff 里生效；再单击树后 Ctrl+End 不动 diff（焦点回到树）。
- Log 打开的 diff 不是 IntelliJ 的预览标签，Esc 不关闭它（同 IntelliJ 的独立 diff）。
