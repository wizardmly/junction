---
id: perf-file-search
title: 性能：文件搜索只复制和排序需显示的匹配路径
features: 第 12 节
status: done
owner: Codex / Jake
branch: task/perf-file-search
pr: 551
claimed: 2026-12-13
files: src/index/nav.rs, src/bench.rs
---

## 要做什么

减少 Search Everywhere 的 Files 搜索在大项目、短查询下的路径复制和排序开销。保留原有分数、同分顺序、路径匹配和外部库回退规则，验证前 200 条结果与原实现一致。

## 进度

- 2026-12-13：`nav::search_files` 原来对全部命中路径分配字符串并稳定排序，调用方只取前 200 条。改为用有界 `BinaryHeap` 保留借用的路径，按分数降序、路径字节数升序、原始顺序升序选取，最后才复制。项目无命中时仍查库。额外存储从随命中数增长降到随返回上限增长。
- Windows GNU 上用 `rustc -O` 对同一批 10 万条合成路径交替跑修改前后函数各 9 次，取中位数（毫秒）。`*` 17.05 → 2.69，`a` 34.88 → 21.64，`kt` 33.90 → 19.27，`ma` 52.03 → 38.68，`app` 25.40 → 23.39，`main/k` 62.87 → 51.29，无命中 `xyz` 17.78 → 17.83。每次校验返回的路径、次序和得分，另外 300 组混合字符、库路径和不同上限的对照也一致。该测量只覆盖索引查询，未计入界面时间。
- 新增 `file_search_keeps_stable_ties_and_library_fallback` 回归测试和 `cargo test --release bench_file_search -- --ignored --nocapture` 基准。未改模糊匹配算法和 UI 中单独搜索的被忽略文件。
- Windows 全量验证时，旧 `bench_android` 无条件引用 glibc 的 `malloc_trim` 导致整个测试程序链接失败。按 `index::service` 现有条件限定到 Linux glibc；本机 MinGW GCC 16 另用临时 specs 排除重复的默认清单，测试进程设 `core.autocrlf=false`。本分支 1016 项通过，基线 `89cad453` 仅加同样的链接修复后 1015 项通过，两边同样只有 JDK 发现、解压两个用例失败。
