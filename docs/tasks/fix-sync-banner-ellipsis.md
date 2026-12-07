---
id: fix-sync-banner-ellipsis
title: 编辑器窄时 Gradle 横幅文字加省略号
features: [Sync Project with Gradle Files]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-sync-banner-ellipsis
pr: 406
claimed: 2026-12-07
files: [src/ui/sync_service.rs]
---

## 要做什么

ux-sync-editor-banner 加的 “Gradle files have changed…” 横幅，编辑器变窄（比如右边开着 Device Manager）时文字被直接截断成 “may be necessa”，没有省略号。

## 进度

- 2026-12-07：`SyncService::editor_banner` 的文字加 `text_ellipsis()`，Sync Now / Ignore these changes 两个链接 `flex_none` + 不换行，永远完整显示。Linux 实测：开着 Device Manager 时显示 “…A project sync may be neces…  Sync Now  Ignore these changes”。
