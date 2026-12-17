---
id: perf-inline-token-relayout
title: 输入时不再把全文件的内联标记重新排版
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-inline-token-relayout
pr: 628
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/element.rs]
---

## 要做什么

编辑器的内联标记（字符串资源折叠把 `@string/title` 显示成 `"Title"` 等）在 vendor `TextElement::measure_tokens` 里排版量宽。文档每改一次（`document_revision` 变了）就把全文件所有标记重新 `layout_as_root` 一遍。17500 行、2500 处 `@string/title` 的布局 XML 里，平时每帧 0.2ms，每次按键要 2.9ms。

标记的宽度只和标记本身、字体、行高、宽度有关，编辑只是挪了位置：改成按键时只排看得见的和还没量过的，位置和每行宽度照旧每次重算。

## 进度

- 2026-12-17：`measure_tokens` 判断要不要全部重排时去掉了 `cache.revision != revision` 一项。文档改动后只给看得见的标记和缓存里没有的标记重新 `layout_as_root`，其余沿用缓存里的宽度；标记位置（`offset_to_point`）和每行宽度仍每次重算。缓存键（字体、行高、换行宽度、标记集合等）变了时照旧全部重排。
  - 实测（Xvfb，`big.xml` 17506 行、2500 处 `@string/title`）：每次按键 `measure_tokens` 2.9ms → 2.0ms。剩下的是每个标记的 `offset_to_point`（约 0.44ms）和不换行时逐行量宽（约 1.0ms）。
  - 试过按行文本缓存不换行的行宽，rope 取行本身就占大头，几乎没省，已撤回。
  - Xvfb 实测：在 9000 行输入后滚回第 1282 行、跳到第 300 行，折叠的 `"Title"` 显示和位置都正确。vendor 单测与 master 相同（8 个已有失败，和本改动无关）。
  - 没做：缓存键变化时（比如跳转后偶发）的 50–68ms 全量重排。
