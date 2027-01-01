---
id: sync-twice-new-module
title: 新增构建文件后 Gradle 只同步一次
features: [项目组件]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sync-twice-new-module
pr:
claimed: 2027-01-01
files: src/index/service.rs, src/ui/workspace/mod.rs
---

## 要做什么

新建模块（或 git pull 拉来一个模块）后会连着自动同步两次：第一次 `SyncService::files_changed` 拿到的是还没列出新文件的旧清单，新清单到了算出另一个 stamp，又排队跑一遍。大项目一次同步要几分钟，白跑一遍。

## 进度
