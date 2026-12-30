---
id: file-cache-conflict
title: 文件在内存和磁盘上都改了时弹 File Cache Conflict，不再静默覆盖
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/file-cache-conflict
pr: 893
claimed: 2026-12-30
files: [src/ui/file_editor.rs, src/ui/file_editor/disk_conflict.rs]
---

## 要做什么

编辑器里有未保存的改动，这时磁盘上的文件被别的程序改了（终端、git、AI agent）：同步时跳过这个编辑器，下次保存直接把外部改动盖掉，没有任何提示。IntelliJ 的 `MemoryDiskConflictResolver` 会弹 “File Cache Conflict”（Load File System Changes / Keep Memory Changes）。

## 进度

- 2026-12-30：新模块 `file_editor/disk_conflict.rs`（`disk_conflict` 判断、`ask_about_disk` 弹框，按文件路径去重）。`save_now` 写盘前和 `sync_with_disk` 遇到未保存时都走它；弹框期间不写盘。
- 剩下：Show Difference 按钮、IntelliJ 的自动合并；退出应用时的最后一次保存遇到冲突会保留磁盘版本（对话框来不及回答）。
- Linux Xvfb 实测：空闲同步弹框、Keep、Ctrl+S 弹框、Load 后撤销。Windows 未实测。
