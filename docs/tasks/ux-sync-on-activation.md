---
id: ux-sync-on-activation
title: 切回窗口时同步外部修改（IntelliJ 的 Sync external changes）
features: [System Settings › Sync external changes]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-sync-on-activation
pr: 402
claimed: 2026-12-07
files: [src/settings.rs, src/ui/settings_dialog.rs, src/ui/workspace/mod.rs]
---

## 要做什么

在别的程序里改了文件、或在外部终端里跑了 git，切回 Junction 后 Commit 窗口、Git 窗口和编辑器都不变，要手动 Refresh。AS（IntelliJ）默认 “Sync external changes: When switching to the IDE window or opening an editor tab” 是开的，切回窗口就刷新。

## 进度

- 2026-12-07：
  - `Settings::sync_on_activation`（默认 true，存为 `sync_on_activation=`）。
  - `Workspace::new` 里原来就有的 `observe_window_activation`（失去焦点时保存文件）加了另一半：窗口变成活动且开关开着、仓库没在加载时调用 `RepoModel::reload`。`reload` 本来就只在 refs 变了时重读日志，`RepoEvent::Reloaded` 会让没改过的编辑器从磁盘重读、记 Local History 的外部修改、刷新索引。
  - Settings › System Settings 加了 “Sync external changes:” 行和勾选框，文字照 IntelliJ 的 IdeBundle。
  - Linux 实测（Xvfb 里用 xterm 抢焦点再切回）：外部给 README.md 追加一行，切回后 Commit 窗口出现 Changes 1 file；外部还原后再切回，变回 0 files。
  - 没做：打开编辑器标签时单独同步那个文件；文件系统监听（窗口在前台时外部修改不会自动出现）；IntelliJ 的 “Periodically when the IDE is inactive”。
