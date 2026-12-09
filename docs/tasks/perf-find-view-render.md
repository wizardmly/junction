---
id: perf-find-view-render
title: 性能：Find 工具窗口结果多时每帧不再整份复制、反复数数
features: "Find Usages / Find in Files"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-find-view-render
pr: 437
claimed: 2026-12-09
files:
  - src/ui/find_view.rs
---

## 要做什么

Find 工具窗口每画一帧都把整份结果复制一遍（Find Usages 的 `Vec<Usage>`、Find in Files 的 `Vec<TextMatch>`，最多各 5000 条，每条带一行文字），`rows()` 还对每个分组、每个文件把全部结果再数一遍，每数一条都复制一次路径字符串。结果多时（几千条、几百个文件）滚动、悬停、选中都要重算这些。

## 进度

