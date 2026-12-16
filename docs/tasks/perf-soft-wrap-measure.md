---
id: perf-soft-wrap-measure
title: 打开 Soft-Wrap 时大文件打开、改窗口宽度很慢：放得下的行只量一次宽度
features: 49. 编辑器基础操作
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-soft-wrap-measure
pr:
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
