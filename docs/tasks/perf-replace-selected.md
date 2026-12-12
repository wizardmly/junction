---
id: perf-replace-selected
title: 性能：只替换选中行时一次扫描匹配和行号
features: 第 12 节
status: claimed
owner: Codex / Jake
branch: task/perf-replace-selected
pr:
claimed: 2026-12-13
files: src/index/text_search.rs（replace 部分）、src/ui/find_popup.rs、src/ui/find_view.rs
---

## 要做什么

弹窗和 Find 工具窗口替换选中行时，每次命中从文件开头重算行号，再搜索全文并线性检查匹配偏移。验证用有序匹配增量计算行号，只替换用户指定行。保留上下文筛选、正则分组、跨行匹配、未选中内容及替换全部行为。

## 进度
