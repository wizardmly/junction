---
id: perf-limit-heap-arenas
title: 限制 glibc 内存分区数，降低大项目索引的内存占用
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-limit-heap-arenas
pr:
claimed: 2026-12-31
files: src/main.rs
---

## 要做什么

Linux 上冷索引 Junction 自己（786 个库）峰值 1.9 GB，索引完仍占 990 MB，热启动只要 600 MB。glibc 默认给每个线程开自己的分区（最多 8 × 核数），并行索引后释放的内存碎在三十多个分区里，`malloc_trim` 也还不掉。

## 进度
