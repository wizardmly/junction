---
id: sync-twice-new-module
title: 新增构建文件后 Gradle 只同步一次
features: [项目组件]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/sync-twice-new-module
pr: 921
claimed: 2027-01-01
files: src/ui/sync_service.rs, src/usecase/sync_project.rs, src/infra/gradle_sync.rs, src/domain/sync.rs
---

## 要做什么

新建模块（或 git pull 拉来一个模块）后会连着自动同步两次：第一次 `SyncService::files_changed` 拿到的是还没列出新文件的旧清单，新清单到了算出另一个 stamp，又排队跑一遍。大项目一次同步要几分钟，白跑一遍。

## 进度

- 2027-01-01 做完。原因：索引分多次发 `IndexEvent::Changed`，settings 改动后的第一次清单里还没有新模块的构建文件，同步按旧清单记了 stamp；新清单到了 stamp 又变，再排一次。
- 修法：`SyncService` 记下每次同步开始的时间和当时的构建文件（`sync_project::Started`）；自动同步前 `sync_project::covered`：最新的构建文件写入时间（Unix 取 mtime / ctime 较晚者）早于那次开始、且当时的文件都还在，就不再同步。手动同步和换 Build Variant 不受影响。
- Linux 实测：新建模块只弹一次同步结果；之后在外部改 settings 仍会自动同步。
