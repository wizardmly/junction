---
id: perf-soft-wrap-measure
title: 打开 Soft-Wrap 时大文件打开、改窗口宽度很慢：放得下的行只量一次宽度
features: 49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-soft-wrap-measure
pr: 598
claimed: 2026-12-16
files: vendor/gpui-base/src/input/editor/display_map/text_wrapper.rs
---

## 要做什么

探针（release）：Kotlin 文件 `set_value`，Soft-Wrap 关时 2.8 万行 11 ms，开时 177 ms（11 万行 809 ms）。
callgrind：几乎全在 `TextWrapper::update` 的 `measured_wrap_boundaries`，每一行都先做字素切分、找断行点，
再按 1、2、4… 个字素指数探测、每次排版一遍前缀，哪怕整行一眼就放得下。打开文件、切换 Soft-Wrap、改窗口宽度
（`set_wrap_width` 走 `update_all`）都要把整份文件这样过一遍。

改成先量整行，放得下就直接返回，不再切分和探测。

## 进度

- 2026-12-16：完成。都在 `vendor/gpui-base/src/input/editor/display_map/text_wrapper.rs`。
  - `measured_wrap_boundaries`：先量整行，放得下（或空行）直接返回空。新单测 `measured_wrap_measures_a_fitting_line_once`。
  - `TextWrapper::max_ascii_advance`：字体里 `' '..='~'` 最宽的 advance，按字体缓存（`set_font` 时清掉），有字形缺失或宽度是 0 时不用。
    `update` 的闭包里，一行全是可打印 ASCII 且 `长度 × 最宽 advance <= 折行宽度` 时不排版，直接不折。
    等宽字体下这个上限就是实际宽度，比例字体下偏大，只会让本来放得下的行回到正常路径，不会漏折。
  - `_update`：用 `lines_at` 顺序走改动的行，行首偏移累加，不再每行 `slice_line(row)` + `line_start_offset(row)` 各从根查一次。
  - 数据：gpui-base 探针（release，Noop 文本系统）2.8 万行 `set_value` 177 → 63 ms（加 ASCII 上限前）。
    真实程序用临时 eprintln 量 `update_all`（2.4 万行、520 KB 的 Kotlin，开 Soft-Wrap 打开文件、改 4 次窗口宽度）：240 ms → 145 ms（前两项）→ 2.6 ms（加 ASCII 上限后）。不开 Soft-Wrap 5.8 → 2.4 ms。
  - Xvfb 截图：长 ASCII 字符串行和长中文行都照常折行。
  - 坑：机器上 `perf` 用不了（内核版本没有对应的 linux-tools），用 `valgrind --tool=callgrind` 跑 release 测试二进制看热点。
