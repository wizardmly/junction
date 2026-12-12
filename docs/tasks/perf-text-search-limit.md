---
id: perf-text-search-limit
title: 性能：全文搜索按返回上限生成命中行预览
features: 第 12 节
status: done
owner: Codex / Jake
branch: task/perf-text-search-limit
pr: 552
claimed: 2026-12-13
files: src/index/text_search.rs
---

## 要做什么

Search Everywhere 的 All 标签只需 7 行即可判断是否显示更多，Find in Files 弹窗最多显示 1000 行。目前每个工作线程仍为单个文件的所有行分配预览。让每个文件只构造所需的行，保留计数、文件顺序、截断判断和无限制查询；用高密度命中文件和边界用例核实。

## 进度

- 2026-12-13：`occurrences` 按需迭代，`line_matches` 每文件仅生成上限加一行，剩余命中继续计数。线程完成顺序不定，不可用其他线程已占用的名额削减靠前文件的上限。多取一行区分正好填满和截断，`usize::MAX` 用饱和加法。正则命中 CRLF 的 LF 时也能前进，列号落在显示行尾。
- Windows GNU / release，本机临时文件 `"    foo(foo) // foo\n"` 重复 10 万次，搜 `foo` 共 30 万处。交替执行新旧 `search` 各 9 次，含读文件、工作线程和回收，中位数（毫秒）：取 7 行 36.34 → 11.54，1000 行 36.92 → 13.33，2 万行 39.87 → 18.04，全量 43.08 → 38.03。稀疏匹配、UTF-8 / CRLF、上限 0 / 1 / 499 / 500 / 501 对照内容、偏移、范围及统计一致。
- 模块 9 项测试通过。新增 `bench_dense_text_search` 可单测生成预览和计数的时间，不含读盘和线程。保留完整文件的命中统计，仍需扫描文件；上下文过滤仍建立注释和字符串区间。
