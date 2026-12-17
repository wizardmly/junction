---
id: perf-inline-token-relayout
title: 输入时不再把全文件的内联标记重新排版
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-inline-token-relayout
pr:
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/element.rs]
---

## 要做什么

编辑器的内联标记（字符串资源折叠把 `@string/title` 显示成 `"Title"` 等）在 vendor `TextElement::measure_tokens` 里排版量宽。文档每改一次（`document_revision` 变了）就把全文件所有标记重新 `layout_as_root` 一遍。17500 行、2500 处 `@string/title` 的布局 XML 里，平时每帧 0.2ms，每次按键要 2.9ms。

标记的宽度只和标记本身、字体、行高、宽度有关，编辑只是挪了位置：改成按键时只排看得见的和还没量过的，位置和每行宽度照旧每次重算。

## 进度
