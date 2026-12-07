---
id: fix-duplicate-sync-offer
title: 打开项目时 “Gradle files have changed” 通知弹两个
features: [Sync Project with Gradle Files]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-duplicate-sync-offer
pr: 403
claimed: 2026-12-07
files: [src/ui/sync_service.rs]
---

## 要做什么

打开没同步过（或 build 文件变了）的项目（比如 nowinandroid），右下角有两个一模一样的 “Gradle Sync: Gradle files have changed since last project sync…” 通知。AS 只提示一次。

## 进度

- 2026-12-07：原因是打开项目时 `IndexEvent::Changed` 连着来两次，`SyncService::files_changed` 两次都在后台算 stamp，第一次的结果回来前 `seen` 还是空的，两次都按 `Trigger::Opened` 决定 Offer。修法：结果回来时 `seen.insert` 返回的旧值和这次的 stamp 一样，说明同一个 stamp 已经有一次决定过了，跳过。正常情况（stamp 不变时本来就是 Nothing、stamp 变了照常决定）不受影响。Linux 实测 nowinandroid：现在只有一个通知。
- 没做：AS 里这个提示是编辑器顶部的横幅（EditorNotificationPanel），我们还是右下角通知。
