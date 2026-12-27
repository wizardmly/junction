---
id: log-parent-child-keys
title: Git Log 的 ←/→ 到子/父提交和 Shelf 的 Unshelve Silently
features: Git 工具窗口 › Log、Commit 工具窗口
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/log-parent-child-keys
pr: 811
claimed: 2026-12-27
files: [src/ui/log_view/mod.rs, src/ui/log_view/table.rs, src/ui/shelf_view.rs, src/ui/keymap.rs, src/domain/keymap.rs]
---

## 要做什么

AS 的两个快捷键 Junction 还没有：Git Log 表格里 → 跳到父提交、← 跳到子提交（多个时弹出列表选），Shelf 里 Ctrl+Alt+U 静默取消搁置。

## 进度

- 2026-12-27：完成。`git::log::linked_rows`（单测）、`log_view/linked.rs`（跳转和选择对话框）、`shelf_view::UnshelveSilently`（`Shelf` 按键上下文，点列表行时拿焦点）；两个快捷键都进了 Keymap（`domain/keymap.rs` 里补了插件声明的默认键）。剩下的：Unshelve Silently 只处理整个搁置，不处理选中的部分文件。

