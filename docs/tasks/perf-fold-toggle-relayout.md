---
id: perf-fold-toggle-relayout
title: 光标进出折叠行时不再把全文件的折叠重新排版
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-fold-toggle-relayout
pr:
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/inline_tokens.rs]
---

## 要做什么

字符串引用折叠在光标所在行展开，离开再折上。每次折叠集合变了，vendor 的 `set_display_folds` 把内联标记的排版缓存整个丢掉（`token_layout_cache = None`），下一帧 `measure_tokens` 把全文件的折叠重新排版。17500 行、2500 处 `@string/title` 的布局 XML 里，跳转或上下移动光标进出折叠行时会卡一帧 55–62ms。

折叠的宽度和位置无关：保留已量的宽度，只让位置和行宽重算。

## 进度
