---
id: file-cache-conflict
title: 文件在内存和磁盘上都改了时弹 File Cache Conflict，不再静默覆盖
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/file-cache-conflict
pr:
claimed: 2026-12-30
files: [src/ui/file_editor.rs, src/ui/file_editor/disk_conflict.rs]
---

## 要做什么

编辑器里有未保存的改动，这时磁盘上的文件被别的程序改了（终端、git、AI agent）：同步时跳过这个编辑器，下次保存直接把外部改动盖掉，没有任何提示。IntelliJ 的 `MemoryDiskConflictResolver` 会弹 “File Cache Conflict”（Load File System Changes / Keep Memory Changes）。

## 进度
