---
id: ux-sync-editor-banner
title: “Gradle files have changed” 改成编辑器顶部的横幅
features: [Sync Project with Gradle Files]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-sync-editor-banner
pr: 404
claimed: 2026-12-07
files: [src/ui/sync_service.rs, src/ui/file_editor.rs, src/ui/workspace/events.rs]
---

## 要做什么

AS 里 build 文件在上次同步后变了时，提示 “Gradle files have changed since last project sync. A project sync may be necessary for the IDE to work properly.” 是编辑器顶部的黄色横幅（EditorNotificationPanel，Sync Now / Ignore these changes），不是右下角的通知气泡。

## 进度

- 2026-12-07：
  - `SyncService` 加了 `offered`（待同步的 build）：决定 Offer 时记下，开始同步那个 build 时去掉，`ignore_offers` 清空，换项目时清空；都会 `cx.notify()`。
  - `SyncService::editor_banner(cx)` 画横幅：颜色用 IntelliJ 新 UI 的 Banner.warningBackground / warningBorder（暗 #3D3223 / #5E4D33，亮 #FFF5DB / #FED277），Sync Now 同步那个 build，Ignore these changes 关掉横幅（build 文件再变时照旧自动同步）。
  - `FileEditor` 观察 `SyncService`，不是历史版本时在 strings 横幅上面显示它（file_editor.rs 只加了几行）。
  - `Workspace::on_sync_event` 的 `SyncEvent::Offer` 不再弹通知；`Offer` 变成不带字段的变体。
  - Linux 实测 nowinandroid：打开后每个编辑器顶部是黄色横幅、右下角没有气泡；点 Ignore these changes 后横幅消失。亮色主题没实测。
- 没做：AS 同步中的 “Gradle project sync in progress…” 横幅和同步失败的横幅。
