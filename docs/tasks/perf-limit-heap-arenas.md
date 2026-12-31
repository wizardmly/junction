---
id: perf-limit-heap-arenas
title: 限制 glibc 内存分区数，降低大项目索引的内存占用
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-limit-heap-arenas
pr: 902
claimed: 2026-12-31
files: src/main.rs
---

## 要做什么

Linux 上冷索引 Junction 自己（786 个库）峰值 1.9 GB，索引完仍占 990 MB，热启动只要 600 MB。glibc 默认给每个线程开自己的分区（最多 8 × 核数），并行索引后释放的内存碎在三十多个分区里，`malloc_trim` 也还不掉。

## 进度

- 2026-12-31：`main.rs` 的 `limit_heap_arenas()` 在建线程前 `mallopt(M_ARENA_MAX, 核数限到 4..8)`。4 核机器冷索引 Junction 自己：峰值 1805 → 944 MB，索引完 1022 → 795 MB，墙钟时间基本不变，CPU 时间约 +6%（2:03 → 2:10）；热启动约 600 MB 不变。只影响 Linux（glibc）。多于 8 核的机器没测。
