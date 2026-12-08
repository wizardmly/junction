---
id: ux-terminal-sync
title: 内置 Terminal：切进去时保存文件，离开时同步外部修改
features: [System Settings › Sync external changes]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-terminal-sync
pr: 407
claimed: 2026-12-07
files: [src/ui/workspace/mod.rs]
---

## 要做什么

ux-sync-on-activation 让切回窗口时同步外部修改，但内置 Terminal 在窗口里面：在 Terminal 里 `echo hi > x.txt` 或跑 git 后回到编辑器，Commit 窗口还是旧的。另外 IntelliJ 默认 “Save files when switching to a different application or a built-in terminal”，切进 Terminal 时会先保存编辑器，我们不保存（Terminal 里跑 gradle / git 看到的是磁盘上的旧内容）。

## 进度

- 2026-12-07：`Workspace::new` 对 Terminal 工具窗口的 focus handle（`tool_focus[Terminal]`）加了两个监听：`on_focus_in` 时 `save_all_documents_now`；`on_focus_out` 时（开关 `sync_on_activation` 开着、仓库没在加载）`RepoModel::reload`。Linux 实测：Terminal 里 `echo hi > zz_new.txt`，点回编辑器后 Commit 窗口出现 Unversioned Files 1 file；编辑器里改一个字符再点进 Terminal，`git status` 立刻显示这个文件已修改。
- 没做：IntelliJ 新终端按每条命令结束刷新（需要 shell integration）；我们是离开 Terminal 时刷新。
