---
id: perf-list-files-parallel-git
title: 列项目文件时两个 git ls-files 并行
features: 索引
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-list-files-parallel-git
pr: 820
claimed: 2026-12-27
files: src/index/store.rs
---

## 要做什么

`index::store::list_files`（索引、Find in Files、模块列表都用它）对每个仓库先后跑两次 `git ls-files`：一次列已跟踪和未跟踪的文件，一次列已删除的。在 nowinandroid（715 个文件）上两次各约 45 ms，合计约 100 ms。让两次并行。

## 进度

- 2026-12-27：`git_files` 里两次 `git ls-files` 用 `std::thread::scope` 并行。nowinandroid 上（Linux 实测，Windows 只过 CI）`list files` 100 → 50 ms，索引无变化更新 102 → 49 ms，首次建索引 154 → 100 ms。新测试 `leaves_out_files_deleted_from_disk`。
- 同一轮还看过：打字时内存涨到约 500 MB 后持平（不是泄漏），空闲 CPU 只来自光标闪烁，打字的主线程采样里没有明显热点（Xvfb 软件渲染，渲染线程占大头）。
