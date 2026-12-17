---
id: perf-follow-lines-trim
title: 大文件里每次输入不再对整个文件做行 diff
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-follow-lines-trim
pr:
claimed: 2026-12-17
files: [src/domain/debugger.rs]
---

## 要做什么

在 17500 行的布局 XML 里输入时用 gdb 采样，约 7% 的主线程样本在 `debugger::follow_lines` 里：Recent Locations（`RecentPlaces::follow`）和断点（`DebugService::follow_edit`）在每次编辑后都拿编辑前后的整个文件做一遍 `similar` 的行 diff，文件越长越慢。

改成先跳过两边相同的开头和结尾（按整行），只对中间改动的几行做 diff，结果不变。

## 进度
