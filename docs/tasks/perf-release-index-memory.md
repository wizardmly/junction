---
id: perf-release-index-memory
title: 性能：建完索引后把空闲的堆内存还给系统
features: "性能"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-release-index-memory
pr: 360
claimed: 2026-12-04
files:
  - src/index/service.rs
---

## 要做什么

第一次打开 Signal-Android 建完索引后，进程常驻 553 MB，其中约 150 MB 是建索引时用过、已经释放但 glibc 没还给系统的堆（用 gdb 调一次 `malloc_trim(0)` 就降到 400 MB）。

## 进度

- 2026-12-04：`CodeIndex::refresh` 的后台任务在做了重活（载入 / 重建整个索引，或重建库索引）之后调用 `release_freed_memory()`（只在 Linux glibc 下调 `malloc_trim(0)`，其他平台什么都不做）。Signal-Android 实测：首次建索引后 553 MB → 387 MB，读缓存的热启动 364 MB → 353 MB。增量刷新（保存文件等）不调用。Windows / macOS 的分配器本来就会归还大块内存，没有改。
